//! Moitié System 18 de la machine (T917) : bus à mapper et VDP, carte son, effets du mapper
//! et état sauvegardé. Le rythme vidéo est dans `video18`.
//! spec: docs/spec/06-system18.md

use s16_bus::io5296::Io5296;
use s16_bus::mainbus::{BusEffect, MainBus};
use s16_bus::map18::Bus18;
use s16_bus::mapper5195::Mapper;
use s16_bus::sound18::{Sound18, Sound18State, SOUND_ROM_LEN};
use s16_bus::soundboard::SoundBoard;
use s16_cart::game::Game;
use s16_common::clock::CLOCK_18;
use s16_common::video::{HEIGHT, WIDTH};
use s16_common::Tick;
use s16_gfx::mem::Latch16B;
use s16_vdp315::Vdp;
use serde::{Deserialize, Serialize};

/// Carte son System 18 : Z80, deux YM3438 et RF5C68.
pub type SoundBoard18 = SoundBoard<Sound18>;

/// Matériel propre à la System 18.
pub struct Hw18 {
    pub bus: Bus18,
    pub sound: SoundBoard18,
    /// Pages et défilements verrouillés à la ligne 261.
    pub latch: Latch16B,
    pub latch_done: bool,
    /// Le mapper tient le 68000 en reset.
    pub cpu_held: bool,
    pub cpu_release: bool,
    /// Niveau d'IRQ demandé par le registre 4 (0 : aucun).
    pub mapper_irq: u8,
    /// Image du VDP, 320 x 224, un octet par pixel (0 : transparent).
    pub vdp_lines: Vec<u8>,
    /// Numéro absolu de la prochaine ligne à commencer.
    pub next_line: u64,
    /// Durée pendant laquelle un DMA arrête encore le 68000.
    pub stall: Tick,
}

/// État sauvegardé de la carte.
#[derive(Serialize, Deserialize)]
pub struct Hw18State {
    pub sound: Sound18State,
    mapper: Mapper,
    vdp: Vdp,
    io: Io5296,
    latch: Latch16B,
    /// latch_done, cpu_held, cpu_release
    flags: [bool; 3],
    mapper_irq: u8,
    tile_bank: [u8; 8],
    vdp_mixing: u8,
    vdp_lines: Vec<u8>,
    next_line: u64,
    stall: Tick,
}

impl Hw18State {
    /// Longueurs et horloges plausibles : rien ne doit pouvoir faire paniquer ou boucler.
    pub fn validate(&self, now: Tick) -> Result<(), String> {
        let line = now / CLOCK_18.line;
        if !self.sound.is_coherent(now) {
            Err("savestate : carte son System 18 incohérente".to_string())
        } else if !self.vdp.is_valid() || self.vdp_lines.len() != WIDTH * HEIGHT {
            Err("savestate : VDP de taille incorrecte".to_string())
        } else if self.next_line.abs_diff(line) > 262 || self.stall > CLOCK_18.frame() {
            Err("savestate : horloge vidéo incohérente".to_string())
        } else {
            Ok(())
        }
    }
}

impl Hw18 {
    /// Construit le matériel ; rend aussi les ROM graphiques restantes dans `game`.
    pub fn new(game: &mut Game) -> Self {
        let mut bus = Bus18::new(std::mem::take(&mut game.maincpu));
        bus.dips = game.dips;
        let mut rom = std::mem::take(&mut game.soundcpu);
        rom.resize(SOUND_ROM_LEN, 0xFF);
        Self {
            bus,
            sound: SoundBoard::new(Sound18::new(rom), CLOCK_18.z80),
            latch: Latch16B::new(),
            latch_done: false,
            cpu_held: false,
            cpu_release: false,
            mapper_irq: 0,
            vdp_lines: vec![0; WIDTH * HEIGHT],
            next_line: 0,
            stall: 0,
        }
    }

    /// RESET : mapper, VDP, E/S, contrôles vidéo et carte son (les RAM sont conservées).
    pub fn reset(&mut self) {
        self.bus.mapper = Mapper::new();
        self.bus.vdp.reset();
        self.bus.io.reset();
        let layer_mask = self.bus.ctl.layer_mask;
        self.bus.ctl = Default::default();
        self.bus.ctl.layer_mask = layer_mask;
        self.bus.apply_outputs();
        self.bus.vdp_mixing = 0;
        self.bus.vdp_hpos = 0;
        self.bus.dma_stall_ns = 0;
        self.sound.reset();
        self.sound.io.reset();
        self.latch = Latch16B::new();
        self.latch_done = false;
        self.cpu_held = false;
        self.cpu_release = false;
        self.mapper_irq = 0;
        self.vdp_lines.fill(0);
        self.next_line = 0;
        self.stall = 0;
    }

    /// Écriture du 68000, exécution de son effet et arrêt demandé par un DMA.
    pub fn write(&mut self, addr: u32, uds: bool, lds: bool, data: u16) {
        let effect = self.bus.write16(addr, uds, lds, data);
        self.apply(effect);
        let ns = std::mem::take(&mut self.bus.dma_stall_ns);
        if ns != 0 {
            let ticks = u128::from(ns) * u128::from(CLOCK_18.tick_hz) / 1_000_000_000;
            self.stall += ticks as Tick;
        }
    }

    fn apply(&mut self, effect: BusEffect) {
        match effect {
            BusEffect::SoundCmd(value) => {
                self.sound.io.latch = value;
                self.sound.io.irq = true;
            }
            BusEffect::CpuReset(held) => {
                self.cpu_release |= self.cpu_held && !held;
                self.cpu_held = held;
            }
            BusEffect::IrqRequest(level) => self.mapper_irq = level,
            BusEffect::None | BusEffect::PpiWrite { .. } => {}
        }
    }

    /// Un T-state du Z80 et de sa carte.
    pub fn sound_tick(&mut self, z80: &mut puce_z80::Cpu) {
        self.sound.io.advance(self.sound.time);
        self.sound.tick(z80);
        if self.sound.io.ack {
            self.sound.io.ack = false;
            self.bus.mapper.sound_irq = false;
        }
        if let Some(value) = self.sound.io.reply.take() {
            self.bus.mapper.pwrite(value);
        }
    }

    pub fn save_state(&self) -> Hw18State {
        Hw18State {
            sound: self.sound.io.save_state(),
            mapper: self.bus.mapper.clone(),
            vdp: self.bus.vdp.clone(),
            io: self.bus.io,
            latch: self.latch,
            flags: [self.latch_done, self.cpu_held, self.cpu_release],
            mapper_irq: self.mapper_irq,
            tile_bank: self.bus.tile_bank,
            vdp_mixing: self.bus.vdp_mixing,
            vdp_lines: self.vdp_lines.clone(),
            next_line: self.next_line,
            stall: self.stall,
        }
    }

    /// Applique un état vérifié par `Hw18State::validate`.
    pub fn load_state(&mut self, s: Hw18State) {
        self.sound.io.load_state(s.sound);
        self.bus.mapper = s.mapper;
        self.bus.vdp = s.vdp;
        self.bus.io = s.io;
        self.latch = s.latch;
        [self.latch_done, self.cpu_held, self.cpu_release] = s.flags;
        self.mapper_irq = s.mapper_irq;
        self.bus.tile_bank = s.tile_bank;
        self.bus.vdp_mixing = s.vdp_mixing;
        self.bus.dma_stall_ns = 0;
        self.vdp_lines = s.vdp_lines;
        self.next_line = s.next_line;
        self.stall = s.stall;
    }
}

#[cfg(test)]
#[path = "board18_tests.rs"]
mod tests;
