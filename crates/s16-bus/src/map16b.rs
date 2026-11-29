// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Bus 68000 System 16B (T701) : toutes les régions sont placées par le 315-5195.
//! Port de segas16b.cpp `memory_mapper` et des `map_as_*` de 315_5195.cpp.
//! spec: docs/spec/04-system16b.md
//!
//! Résolution : la région d'indice le plus petit qui correspond ET sait servir l'accès gagne ;
//! sinon l'accès va aux registres du mapper (octet bas).

use s16_common::{Dips, InputState};
use s16_gfx::mem::{VideoCtl, VideoMem};

use crate::mainbus::{BusEffect, MainBus};
use crate::mapper5195::Mapper;
use crate::math5797::Math5797;

/// Cartes ROM prises en charge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RomBoard16B {
    /// 171-5358 « small » : trois fenêtres de 128 Ko aux bases 0, 0x10000 et 0x20000.
    B5358Small,
    /// 171-5358 : trois fenêtres ROM de 128 Ko, banques de tuiles fixes.
    B5358,
    /// 171-5521 : deux fenêtres ROM de 256 Ko, région 2 = banques de tuiles.
    B5521,
    /// 171-5797 : ROM de 512 Ko, région 1 = calcul et banques de tuiles, région 2 = comparateur.
    B5797,
}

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
    /// Décalage en mots dans la région d'E/S ou de banques.
    Io(u32),
    TileBank(u32),
    /// Décalage en mots dans la région de calcul de la 5797.
    Math(u32),
    /// Décalage en mots dans la région 2 de la 5797 (second comparateur).
    Compare(u32),
    /// Écriture dans une fenêtre ROM : elle n'atteint pas les registres.
    Ignored,
}

pub struct Bus16B {
    pub rom: Vec<u8>,
    pub rom_board: RomBoard16B,
    pub workram: Vec<u16>,
    pub video: VideoMem,
    pub ctl: VideoCtl,
    pub mapper: Mapper,
    /// Puces de calcul de la carte 5797.
    pub math: Math5797,
    pub inputs: InputState,
    pub dips: Dips,
}

impl Bus16B {
    pub fn new(rom: Vec<u8>, rom_board: RomBoard16B) -> Self {
        Self {
            rom,
            rom_board,
            workram: vec![0; 0x2000],
            video: VideoMem::new(),
            ctl: VideoCtl::new(),
            mapper: Mapper::new(),
            math: Math5797::default(),
            inputs: InputState::default(),
            dips: Dips {
                dsw1: 0xFF,
                dsw2: 0xFF,
            },
        }
    }

    /// Fenêtre ROM de la région `index`, qui commence à `base` dans la ROM.
    fn rom_target(&self, index: usize, addr: u32, base: usize, write: bool) -> Option<Target> {
        let (len, mirror) = match self.rom_board {
            RomBoard16B::B5358 | RomBoard16B::B5358Small => (0x2_0000, 0xFE_0000),
            RomBoard16B::B5521 => (0x4_0000, 0xFC_0000),
            RomBoard16B::B5797 => (0x8_0000, 0xF8_0000),
        };
        let offset = self.mapper.compute(index, 0, len, mirror).matches(addr)? as usize;
        if write {
            Some(Target::Ignored)
        } else {
            // la lecture au-delà de la fin de la ROM passe à la suite
            (base + offset < self.rom.len()).then_some(Target::Rom(base + offset))
        }
    }

    /// Décalage en octets dans l'entrée (offset, longueur, miroir) de la région `index`.
    fn window(&self, index: usize, addr: u32, entry: (u32, u32, u32)) -> Option<u32> {
        let (offset, len, mirror) = entry;
        self.mapper
            .compute(index, offset, len, mirror)
            .matches(addr)
    }

    fn region_target(&self, index: usize, addr: u32, write: bool) -> Option<Target> {
        let word = |offset: u32, words: usize| (offset as usize >> 1) % words;
        match (index, self.rom_board) {
            (0, _) => self.rom_target(0, addr, 0, write),
            (1, RomBoard16B::B5358Small) => self.rom_target(1, addr, 0x1_0000, write),
            (2, RomBoard16B::B5358Small) => self.rom_target(2, addr, 0x2_0000, write),
            (1, RomBoard16B::B5358) => self.rom_target(1, addr, 0x2_0000, write),
            (1, RomBoard16B::B5521) => self.rom_target(1, addr, 0x4_0000, write),
            (2, RomBoard16B::B5358) => self.rom_target(2, addr, 0x4_0000, write),
            // 5521 : écriture seule ; la lecture passe à la région suivante
            (2, RomBoard16B::B5521) => self
                .window(2, addr, (0, 0x1_0000, 0xFF_0000))
                .filter(|_| write)
                .map(|o| Target::TileBank(o >> 1)),
            (1, RomBoard16B::B5797) => self
                .window(1, addr, (0, 0x4000, 0xFF_C000))
                .map(|o| Target::Math(o >> 1)),
            (2, RomBoard16B::B5797) => self
                .window(2, addr, (0, 0x1_0000, 0xFF_0000))
                .map(|o| Target::Compare(o >> 1)),
            (3, _) => self
                .window(3, addr, (0, 0x4000, !0x3FFF))
                .map(|o| Target::Work(word(o, 0x2000))),
            (4, _) => self
                .window(4, addr, (0, 0x800, 0xFF_F800))
                .map(|o| Target::Sprite(word(o, 0x400))),
            // la RAM texte, installée après la RAM de tuiles, passe devant elle
            (5, _) => self
                .window(5, addr, (0x1_0000, 0x1000, 0xFE_F000))
                .map(|o| Target::Text(word(o, 0x800)))
                .or_else(|| {
                    self.window(5, addr, (0, 0x1_0000, 0xFE_0000))
                        .map(|o| Target::Tile(word(o, 0x8000)))
                }),
            (6, _) => self
                .window(6, addr, (0, 0x1000, 0xFF_F000))
                .map(|o| Target::Palette(word(o, 0x800))),
            (7, _) => self
                .window(7, addr, (0, 0x4000, 0xFF_C000))
                .map(|o| Target::Io(o >> 1)),
            _ => None,
        }
    }

    fn resolve(&self, addr: u32, write: bool) -> Option<Target> {
        (0..8).find_map(|i| self.region_target(i, addr, write))
    }

    fn memory(&self, target: Target) -> Option<u16> {
        Some(match target {
            Target::Rom(o) => {
                u16::from_be_bytes([self.rom[o], self.rom.get(o + 1).copied().unwrap_or(0xFF)])
            }
            Target::Work(i) => self.workram[i],
            Target::Sprite(i) => self.video.spriteram[i],
            Target::Tile(i) => self.video.tileram[i],
            Target::Text(i) => self.video.textram[i],
            Target::Palette(i) => self.video.paletteram[i],
            Target::Io(_)
            | Target::TileBank(_)
            | Target::Math(_)
            | Target::Compare(_)
            | Target::Ignored => return None,
        })
    }

    /// Mot des mémoires (ROM et RAM), sans effet de bord ; `None` ailleurs.
    pub fn peek_word(&self, addr: u32) -> Option<u16> {
        self.resolve(addr & !1, false).and_then(|t| self.memory(t))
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

    /// L'écriture à cette adresse irait-elle au registre 5 (transfert) du mapper ?
    pub(crate) fn is_transfer_register(&self, addr: u32) -> bool {
        self.resolve(addr, true).is_none() && (addr >> 1) & 0x1F == 5
    }

    fn set_tile_bank(&mut self, offset: u32, lds: bool, data: u16) {
        if lds {
            self.ctl.tile_bank[(offset & 1) as usize] = (data & 7) as u8;
        }
    }

    /// 5797, région 1 : multiplicateur, comparateur puis banques de tuiles (tranches de 4 Ko).
    fn math_write(&mut self, offset: u32, uds: bool, lds: bool, data: u16) {
        match offset & 0x1800 {
            0x0000 => self.math.multiplier_write(offset, uds, lds, data),
            0x0800 => self.math.compare[0].write(offset, uds, lds, data),
            0x1000 => self.set_tile_bank(offset, lds, data),
            _ => {}
        }
    }

    fn math_read(&self, offset: u32) -> u16 {
        match offset & 0x1800 {
            0x0000 => self.math.multiplier_read(offset),
            0x0800 => self.math.compare[0].read(offset),
            _ => 0xFFFF,
        }
    }

    /// Écriture résolue ; sans région : registre du mapper.
    fn write_target(&mut self, addr: u32, uds: bool, lds: bool, data: u16) -> BusEffect {
        match self.resolve(addr, true) {
            Some(Target::Io(o)) => self.io_write(o, lds, data),
            Some(Target::TileBank(o)) => {
                self.set_tile_bank(o, lds, data);
                BusEffect::None
            }
            Some(Target::Math(o)) => {
                self.math_write(o, uds, lds, data);
                BusEffect::None
            }
            Some(Target::Compare(o)) => {
                self.math.compare[1].write(o, uds, lds, data);
                BusEffect::None
            }
            Some(target) => {
                if let Some(word) = self.ram_word(target) {
                    let mask = if uds { 0xFF00 } else { 0 } | if lds { 0x00FF } else { 0 };
                    *word = (*word & !mask) | (data & mask);
                }
                BusEffect::None
            }
            None if lds => self.mapper_write((addr >> 1) as u8, data as u8),
            None => BusEffect::None,
        }
    }
}

impl MainBus for Bus16B {
    fn read16(&mut self, addr: u32) -> u16 {
        match self.resolve(addr, false) {
            Some(Target::Io(o)) => self.io_read(o),
            Some(Target::Math(o)) => self.math_read(o),
            Some(Target::Compare(o)) => self.math.compare[1].read(o),
            Some(target) => self.memory(target).unwrap_or(0xFFFF),
            // registres du mapper : octet haut en « open bus » (Q-OPENBUS)
            None => 0xFF00 | u16::from(self.mapper.reg_read((addr >> 1) as u8)),
        }
    }

    fn write16(&mut self, addr: u32, uds: bool, lds: bool, data: u16) -> BusEffect {
        self.write_target(addr, uds, lds, data)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// ROM dont chaque mot contient son indice (modulo 65536).
    fn numbered_rom(len: usize) -> Vec<u8> {
        (0..len / 2)
            .flat_map(|i| (i as u16).to_be_bytes())
            .collect()
    }

    pub(crate) fn bus(board: RomBoard16B) -> Bus16B {
        Bus16B::new(numbered_rom(0x8_0000), board)
    }

    /// Place la région `index` par les registres, vus à 0xFE0000 au reset.
    pub(crate) fn place(b: &mut Bus16B, index: u32, size: u8, base: u8) {
        let reg = 0xFE_0021 + 4 * index;
        b.write16(reg, false, true, u16::from(size));
        b.write16(reg + 2, false, true, u16::from(base));
    }

    #[test]
    fn at_reset_rom_is_at_zero_and_writes_do_not_reach_registers() {
        let mut b = bus(RomBoard16B::B5358);
        assert_eq!(b.read16(0), 0);
        assert_eq!(b.read16(0x1234), 0x091A);
        b.write16(0x00_0020, false, true, 0x55);
        assert_eq!(b.mapper.regs, [0; 32]);
        assert_eq!(b.read16(0xFE_0005), 0xFF0F, "registre 2");
    }

    #[test]
    fn palette_placed_by_the_registers() {
        let mut b = bus(RomBoard16B::B5358);
        place(&mut b, 6, 0, 0x84);
        b.write16(0x84_0002, true, true, 0xBEEF);
        assert_eq!(b.video.paletteram[1], 0xBEEF);
        assert_eq!(b.read16(0x84_0002), 0xBEEF);
        // miroir dans la fenêtre de 64 Ko, et écriture d'un seul octet
        b.write16(0x84_F002, true, false, 0x1200);
        assert_eq!(b.read16(0x84_0002), 0x12EF);
        assert_eq!(b.peek_word(0x84_0002), Some(0x12EF));
    }

    #[test]
    fn all_ram_regions() {
        let mut b = bus(RomBoard16B::B5358);
        // régions 1 et 2 hors du passage : 0x200000 et 0x280000
        place(&mut b, 1, 0, 0x20);
        place(&mut b, 2, 0, 0x28);
        place(&mut b, 3, 0, 0xFF);
        place(&mut b, 4, 0, 0x44);
        place(&mut b, 5, 1, 0x40);
        for (addr, value) in [
            (0xFF_0000, 1),
            (0x44_0000, 2),
            (0x40_0000, 3),
            (0x41_0000, 4),
        ] {
            b.write16(addr, true, true, value);
        }
        assert_eq!((b.workram[0], b.video.spriteram[0]), (1, 2));
        assert_eq!((b.video.tileram[0], b.video.textram[0]), (3, 4));
        // miroir interne de la RAM de travail (16 Ko)
        assert_eq!(b.read16(0xFF_C000), 1);
    }

    #[test]
    fn second_rom_window() {
        let mut b = bus(RomBoard16B::B5358);
        place(&mut b, 1, 1, 0x20);
        assert_eq!(b.read16(0x20_0002), 0x0001, "rom+0x20000, mot 0x10001");
        assert_eq!(b.peek_word(0x20_0004), Some(2));
        let mut b = bus(RomBoard16B::B5521);
        place(&mut b, 1, 2, 0x20);
        assert_eq!(b.read16(0x20_0002), 0x0001, "rom+0x40000, mot 0x20001");
    }

    #[test]
    fn lowest_region_index_wins() {
        let mut b = bus(RomBoard16B::B5358);
        place(&mut b, 4, 0, 0x44);
        place(&mut b, 6, 0, 0x44);
        b.write16(0x44_0000, true, true, 7);
        assert_eq!((b.video.spriteram[0], b.video.paletteram[0]), (7, 0));
    }

    #[test]
    fn windows_of_the_5797() {
        let mut b = bus(RomBoard16B::B5797);
        place(&mut b, 1, 0, 0x3E);
        place(&mut b, 2, 0, 0x3C);
        b.write16(0x3E_0000, true, true, 300);
        b.write16(0x3E_0002, true, true, 500);
        // 300 x 500 = 150000 = 0x0002_49F0
        assert_eq!((b.read16(0x3E_0004), b.read16(0x3E_0006)), (2, 0x49F0));
        b.write16(0x3E_2002, false, true, 6);
        assert_eq!(b.ctl.tile_bank, [0, 6]);
        // la séquence d'ESWAT : bornes, valeur, puis lecture de la valeur bornée
        for (addr, value) in [
            (0x3E_1000, 0x4E75),
            (0x3E_1002, 0x41F9),
            (0x3E_100C, 0x4E71),
        ] {
            b.write16(addr, true, true, value);
        }
        assert_eq!(b.read16(0x3E_100E), 0x4E71);
        // le second comparateur est indépendant
        assert_eq!(b.read16(0x3C_000E), 0);
        b.write16(0x3C_0002, true, true, 9);
        b.write16(0x3C_000C, true, true, 20);
        assert_eq!((b.read16(0x3C_000E), b.read16(0x3E_100E)), (9, 0x4E71));
    }

    #[test]
    fn tile_banks_of_the_5521() {
        let mut b = bus(RomBoard16B::B5521);
        place(&mut b, 2, 0, 0x3E);
        assert_eq!(b.ctl.tile_bank, [0, 1]);
        b.write16(0x3E_0002, false, true, 5);
        assert_eq!(b.ctl.tile_bank, [0, 5]);
        b.write16(0x3E_0000, false, true, 0x0A);
        assert_eq!(b.ctl.tile_bank, [2, 5]);
        b.write16(0x3E_0000, true, false, 0x0700);
        assert_eq!(b.ctl.tile_bank, [2, 5], "octet haut seul : ignoré");
    }
}
