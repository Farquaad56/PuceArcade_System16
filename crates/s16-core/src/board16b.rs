//! Moitié System 16B de la machine (T711) : bus à mapper, carte son, latch de la ligne 261,
//! reset tenu et IRQ demandées par le 315-5195.
//! spec: docs/spec/04-system16b.md, docs/spec/00-clock-timing.md

use s16_bus::cipher::Cipher;
use s16_bus::mainbus::{BusEffect, MainBus};
use s16_bus::map16b::{Bus16B, RomBoard16B};
use s16_bus::sound16b::Sound16B;
use s16_bus::soundboard::SoundBoard;
use s16_bus::special_io::SpecialIo;
use s16_cart::game::Game;
use s16_cart::romset::McuSim;
use s16_cart::romset::Protection;
use s16_cart::romset::RomBoard;
use s16_common::clock::{CLOCK_16B, LATCH_LINE_16B};
use s16_common::Tick;
use s16_gfx::mem::Latch16B;
use s16_gfx::sprites16b::{SPRITE_BANKS_5358, SPRITE_BANKS_ID};
use s16_gfx::tilemap16b::latch_16b;

use crate::hw::mcu_sim_of;
use crate::mcu::Mcu;

/// Carte son 16B : Z80, YM2151 et uPD7759.
pub type SoundBoard16B = SoundBoard<Sound16B>;

/// Matériel propre au System 16B.
pub struct Hw16B {
    pub bus: Bus16B,
    pub sound: SoundBoard16B,
    /// Pages et défilements verrouillés à la ligne 261.
    pub latch: Latch16B,
    /// Le verrouillage de la trame en cours est fait.
    pub latch_done: bool,
    /// Le mapper tient le 68000 en reset.
    pub cpu_held: bool,
    /// Front de relâche : le 68000 doit repartir de son vecteur de reset.
    pub cpu_release: bool,
    /// Niveau d'IRQ demandé par le registre 4 (0 : aucun), tenu jusqu'à l'acquittement.
    pub mapper_irq: u8,
    /// Microcontrôleur i8751, sur les jeux qui en ont un.
    pub mcu: Option<Box<Mcu>>,
    /// i8751 simulé, sur les jeux qui en ont un.
    pub sim: Option<McuSim>,
}

impl Hw16B {
    /// Construit le matériel ; rend aussi les ROM graphiques restantes dans `game`.
    pub fn new(game: &mut Game) -> Self {
        let rom_board = match game.set.rom_board {
            // la 171-5704 est câblée comme la 5521 (mapper, banques de tuiles, son, sprites)
            RomBoard::B5521 | RomBoard::B5704 => RomBoard16B::B5521,
            RomBoard::B5358Small => RomBoard16B::B5358Small,
            RomBoard::B5797 => RomBoard16B::B5797,
            // T901 : Shadow Dancer (System 18) utilise le même câblage que la B5358.
            RomBoard::B5358 | RomBoard::None | RomBoard::S18Shadow => RomBoard16B::B5358,
        };
        let mut bus = Bus16B::new(std::mem::take(&mut game.maincpu), rom_board);
        bus.dips = game.dips;
        bus.cipher = Cipher::for_game(game);
        bus.special = SpecialIo::new(game.set.controls);
        let mut sound = Sound16B::new(std::mem::take(&mut game.soundcpu), rom_board);
        if game.set.protection == Protection::Mc8123 {
            sound.use_mc8123(&std::mem::take(&mut game.key));
        }
        Self {
            sim: mcu_sim_of(game),
            bus,
            sound: SoundBoard::new(sound, CLOCK_16B.z80),
            latch: Latch16B::new(),
            latch_done: false,
            cpu_held: false,
            cpu_release: false,
            mapper_irq: 0,
            mcu: (!game.mcu.is_empty()).then(|| Box::new(Mcu::new(std::mem::take(&mut game.mcu)))),
        }
    }

    pub fn sprite_banks(&self) -> [u8; 16] {
        match self.bus.rom_board {
            RomBoard16B::B5358 | RomBoard16B::B5358Small => SPRITE_BANKS_5358,
            RomBoard16B::B5521 | RomBoard16B::B5797 => SPRITE_BANKS_ID,
        }
    }

    /// RESET : mapper, contrôles vidéo et carte son (les RAM sont conservées).
    pub fn reset(&mut self) {
        self.bus.mapper = Default::default();
        self.bus.math = Default::default();
        let layer_mask = self.bus.ctl.layer_mask;
        self.bus.ctl = Default::default();
        self.bus.ctl.layer_mask = layer_mask;
        self.sound.reset();
        self.sound.io.reset();
        self.latch = Latch16B::new();
        self.latch_done = false;
        self.cpu_held = false;
        self.cpu_release = false;
        self.mapper_irq = 0;
        if let Some(mcu) = &mut self.mcu {
            mcu.reset();
        }
    }

    /// Écriture du 68000 et exécution de son effet.
    pub fn write(&mut self, addr: u32, uds: bool, lds: bool, data: u16) {
        let effect = self.bus.write16(addr, uds, lds, data);
        self.apply(effect);
    }

    /// Effet sur la carte d'une écriture du 68000 ou du microcontrôleur.
    pub(crate) fn apply(&mut self, effect: BusEffect) {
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
            // le Z80 a lu le latch : la demande INT du mapper tombe
            self.sound.io.ack = false;
            self.bus.mapper.sound_irq = false;
        }
    }

    /// Ligne 261 : verrouille les registres de défilement, une fois par trame.
    pub fn latch_event(&mut self, now: Tick, frame_start: Tick) {
        if !self.latch_done && now >= frame_start + CLOCK_16B.line * LATCH_LINE_16B {
            self.latch = latch_16b(&self.bus.video.textram);
            self.latch_done = true;
        }
    }
}
