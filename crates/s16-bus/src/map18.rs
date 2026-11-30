// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Bus 68000 System 18 (T911) : régions placées par le 315-5195, même règle de priorité
//! qu'en 16B. Port de segas18.cpp `memory_mapper`.
//! spec: docs/spec/06-system18.md §Mapper

use s16_common::{Dips, InputState};
use s16_gfx::mem::{VideoCtl, VideoMem};
use s16_vdp315::Vdp;

use crate::io5296::Io5296;
use crate::mainbus::{BusEffect, MainBus};
use crate::mapper5195::{Mapper, MapperEffect};

/// Ce qui sert un accès.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// Décalage en octets dans la ROM programme.
    Rom(usize),
    /// Indices de mots dans les RAM.
    Work(usize),
    Sprite(usize),
    Tile(usize),
    Text(usize),
    Palette(usize),
    /// Décalage en octets dans la fenêtre du VDP.
    Vdp(u32),
    /// Décalage en mots dans la région d'E/S.
    Io(u32),
    /// Écriture dans la fenêtre ROM : elle n'atteint pas les registres.
    Ignored,
}

pub struct Bus18 {
    pub rom: Vec<u8>,
    pub workram: Vec<u16>,
    pub video: VideoMem,
    pub ctl: VideoCtl,
    pub mapper: Mapper,
    pub vdp: Vdp,
    pub io: Io5296,
    pub inputs: InputState,
    pub dips: Dips,
    /// 8 banques de 0x400 tuiles (port H du 315-5296).
    pub tile_bank: [u8; 8],
    pub vdp_mixing: u8,
    /// Position horizontale (0..480), tenue à jour par l'hôte pour les lectures du VDP.
    pub vdp_hpos: u16,
    /// Temps d'arrêt du 68000 demandé par les DMA, à consommer par l'hôte.
    pub dma_stall_ns: u64,
}

impl Bus18 {
    pub fn new(rom: Vec<u8>) -> Self {
        Self {
            rom,
            workram: vec![0; 0x2000],
            video: VideoMem::new(),
            ctl: VideoCtl::new(),
            mapper: Mapper::new(),
            vdp: Vdp::new(),
            io: Io5296::default(),
            inputs: InputState::default(),
            dips: Dips {
                dsw1: 0xFF,
                dsw2: 0xFD,
            },
            tile_bank: [0; 8],
            vdp_mixing: 0,
            vdp_hpos: 0,
            dma_stall_ns: 0,
        }
    }

    /// Décalage en octets dans l'entrée (offset, longueur, miroir) de la région `index`.
    fn window(&self, index: usize, addr: u32, offset: u32, len: u32, mirror: u32) -> Option<u32> {
        self.mapper
            .compute(index, offset, len, mirror)
            .matches(addr)
    }

    fn region_target(&self, index: usize, addr: u32, write: bool) -> Option<Target> {
        let at = |len, mirror| self.window(index, addr, 0, len, mirror);
        let word = |offset: u32, words: usize| (offset as usize >> 1) % words;
        match index {
            0 => {
                let offset = at(0x8_0000, 0xF8_0000)? as usize;
                if write {
                    Some(Target::Ignored)
                } else {
                    (offset < self.rom.len()).then_some(Target::Rom(offset))
                }
            }
            1 => at(0x10, 0xFF_FFF0).map(Target::Vdp),
            3 => at(0x4000, 0xFF_C000).map(|o| Target::Work(word(o, 0x2000))),
            4 => at(0x800, 0xFF_F800).map(|o| Target::Sprite(word(o, 0x400))),
            // la RAM texte, installée après la RAM de tuiles, passe devant elle
            5 => self
                .window(5, addr, 0x1_0000, 0x1000, 0xFE_F000)
                .map(|o| Target::Text(word(o, 0x800)))
                .or_else(|| at(0x1_0000, 0xFE_0000).map(|o| Target::Tile(word(o, 0x8000)))),
            6 => at(0x1000, 0xFF_F000).map(|o| Target::Palette(word(o, 0x800))),
            7 => at(0x4000, 0xFF_C000).map(|o| Target::Io(o >> 1)),
            _ => None,
        }
    }

    fn resolve(&self, addr: u32, write: bool) -> Option<Target> {
        (0..8).find_map(|i| self.region_target(i, addr, write))
    }

    fn memory(&self, target: Target) -> Option<u16> {
        Some(match target {
            Target::Rom(o) => {
                let low = self.rom.get(o + 1).copied().unwrap_or(0xFF);
                u16::from_be_bytes([self.rom[o], low])
            }
            Target::Work(i) => self.workram[i],
            Target::Sprite(i) => self.video.spriteram[i],
            Target::Tile(i) => self.video.tileram[i],
            Target::Text(i) => self.video.textram[i],
            Target::Palette(i) => self.video.paletteram[i],
            Target::Vdp(_) | Target::Io(_) | Target::Ignored => return None,
        })
    }

    fn ram_word(&mut self, target: Target) -> Option<&mut u16> {
        match target {
            Target::Work(i) => self.workram.get_mut(i),
            Target::Sprite(i) => self.video.spriteram.get_mut(i),
            Target::Tile(i) => self.video.tileram.get_mut(i),
            Target::Text(i) => self.video.textram.get_mut(i),
            Target::Palette(i) => self.video.paletteram.get_mut(i),
            _ => None,
        }
    }

    /// Mot des mémoires (ROM et RAM), sans effet de bord ; `None` ailleurs.
    pub fn peek_word(&self, addr: u32) -> Option<u16> {
        self.resolve(addr & !1, false).and_then(|t| self.memory(t))
    }

    /// Écrit un registre du mapper et exécute les transferts de mots qu'il demande.
    pub fn mapper_write(&mut self, reg: u8, data: u8) -> BusEffect {
        match self.mapper.reg_write(reg, data) {
            MapperEffect::None => BusEffect::None,
            MapperEffect::CpuReset(held) => BusEffect::CpuReset(held),
            MapperEffect::ToSound(v) => BusEffect::SoundCmd(v),
            MapperEffect::Irq(level) => BusEffect::IrqRequest(level),
            // un transfert qui viserait de nouveau le registre 5 est ignoré
            MapperEffect::WriteWord { addr, data } => {
                if self.resolve(addr, true).is_none() && (addr >> 1) & 0x1F == 5 {
                    BusEffect::None
                } else {
                    self.write16(addr, true, true, data)
                }
            }
            MapperEffect::ReadWord { addr } => {
                let word = self.read16(addr);
                self.mapper.latch_read_result(word);
                BusEffect::None
            }
        }
    }
}

impl MainBus for Bus18 {
    fn read16(&mut self, addr: u32) -> u16 {
        match self.resolve(addr, false) {
            Some(Target::Vdp(o)) => self.vdp_read(o),
            Some(Target::Io(o)) => self.io_read(o),
            Some(target) => self.memory(target).unwrap_or(0xFFFF),
            // registres du mapper : octet haut en « open bus » (Q-OPENBUS)
            None => 0xFF00 | u16::from(self.mapper.reg_read((addr >> 1) as u8)),
        }
    }

    fn write16(&mut self, addr: u32, uds: bool, lds: bool, data: u16) -> BusEffect {
        match self.resolve(addr, true) {
            Some(Target::Vdp(o)) => self.vdp_write(o, uds, lds, data),
            Some(Target::Io(o)) => self.io_write(o, lds, data),
            Some(target) => {
                if let Some(word) = self.ram_word(target) {
                    let mask = if uds { 0xFF00 } else { 0 } | if lds { 0x00FF } else { 0 };
                    *word = (*word & !mask) | (data & mask);
                }
            }
            None if lds => return self.mapper_write((addr >> 1) as u8, data as u8),
            None => {}
        }
        BusEffect::None
    }
}

#[cfg(test)]
#[path = "map18_tests.rs"]
mod tests;
