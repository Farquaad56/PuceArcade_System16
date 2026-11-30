//! Les deux matériels derrière une interface commune : l'ordonnanceur ne les distingue pas.
//! spec: docs/ARCHITECTURE.md §Ordonnanceur

use s16_bus::cipher::Cipher;
use s16_bus::fd1094::Fd1094;
use s16_bus::mainbus::{BusEffect, MainBus};
use s16_bus::map16a::Bus16A;
use s16_bus::sound16a::Sound16A;
use s16_bus::soundboard::SoundBoard;
use s16_bus::special_io::{ExtraInputs, SpecialIo};
use s16_bus::upd7751::Upd7751;
use s16_cart::game::Game;
use s16_cart::romset::{McuSim, Protection};
use s16_common::clock::{Board, ClockSpec, CLOCK_16A, CLOCK_16B, CLOCK_18};
use s16_common::input::{Dips, InputState};
use s16_common::Tick;
use s16_gfx::mem::{Latch16B, VideoCtl, VideoMem};

use crate::board16b::Hw16B;
use crate::board18::Hw18;
use crate::mcu::Mcu;
use crate::mcu16a::McuLines;

/// Carte son 16A : Z80, YM2151 et uPD7751.
pub type SoundBoard16A = SoundBoard<Sound16A<Upd7751>>;

/// Table de banques de sprites 16A : identité (sega_16bit_sprite_device::device_start).
const IDENTITY_BANKS: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Matériel propre au System 16A.
pub struct Hw16A {
    pub bus: Bus16A,
    pub sound: SoundBoard16A,
    /// i8751 simulé, sur le jeu qui en a un.
    pub sim: Option<McuSim>,
    /// Microcontrôleur i8751 et les lignes qu'il commande.
    pub mcu: Option<Box<Mcu>>,
    pub lines: McuLines,
}

impl Hw16A {
    fn new(game: &mut Game) -> Self {
        let mut bus = Bus16A::new(0x40000);
        bus.load_rom(&game.maincpu);
        bus.cipher = Cipher::for_game(game);
        bus.special = SpecialIo::new(game.set.controls);
        bus.dips = game.dips;
        // muet si le jeu n'a pas de uPD7751
        let samples = Upd7751::new(&game.upd7751, std::mem::take(&mut game.upd7751data));
        let sound = Sound16A::new(std::mem::take(&mut game.soundcpu), samples);
        Self {
            bus,
            sound: SoundBoard::new(sound, CLOCK_16A.z80),
            sim: mcu_sim_of(game),
            mcu: (!game.mcu.is_empty()).then(|| Box::new(Mcu::new(std::mem::take(&mut game.mcu)))),
            lines: McuLines::default(),
        }
    }

    fn reset(&mut self) {
        // I/O chip and video controls (RAM contents are kept).
        self.bus.ppi = s16_bus::i8255::Ppi::new();
        let layer_mask = self.bus.ctl.layer_mask;
        self.bus.ctl = Default::default();
        self.bus.ctl.layer_mask = layer_mask;
        self.sound.reset();
        self.sound.io.reset();
        if let Some(mcu) = &mut self.mcu {
            mcu.reset();
        }
        self.lines = McuLines::default();
    }

    /// La NMI du Z80 suit le bit 7 du port C du PPI (active à 0).
    fn update_nmi(&mut self) {
        self.sound.io.nmi = self.bus.ppi.port_c_out_public() & 0x80 == 0;
    }

    pub(crate) fn write(&mut self, addr: u32, uds: bool, lds: bool, data: u16) {
        if let BusEffect::PpiWrite { .. } = self.bus.write16(addr, uds, lds, data) {
            // Le port A est le latch son (un changement de mode le remet à 0).
            self.sound.io.latch = self.bus.ppi.port_a();
            self.update_nmi();
        }
    }

    fn sound_tick(&mut self, z80: &mut puce_z80::Cpu) {
        self.sound.io.advance(self.sound.time);
        self.sound.tick(z80);
        if self.sound.io.ack {
            // Le Z80 a lu le latch : acquittement du PPI.
            self.sound.io.ack = false;
            self.bus.ppi.pc6_w(false);
            self.update_nmi();
        }
    }
}

/// Le i8751 que le jeu demande de simuler.
pub(crate) fn mcu_sim_of(game: &Game) -> Option<McuSim> {
    match game.set.protection {
        Protection::I8751Sim(kind) => Some(kind),
        _ => None,
    }
}

/// Le matériel de la machine.
pub enum Hw {
    A(Box<Hw16A>),
    B(Box<Hw16B>),
    /// System 18.
    S(Box<Hw18>),
}

/// Exécute la même expression sur le matériel présent (champs de même nom).
macro_rules! every {
    ($hw:expr, $h:ident => $e:expr) => {
        match $hw {
            Hw::A($h) => $e,
            Hw::B($h) => $e,
            Hw::S($h) => $e,
        }
    };
}

impl Hw {
    pub fn new(game: &mut Game) -> Self {
        match game.set.board {
            Board::System16A => Hw::A(Box::new(Hw16A::new(game))),
            Board::System16B => Hw::B(Box::new(Hw16B::new(game))),
            Board::System18 => Hw::S(Box::new(Hw18::new(game))),
        }
    }

    pub fn board(&self) -> Board {
        match self {
            Hw::A(_) => Board::System16A,
            Hw::B(_) => Board::System16B,
            Hw::S(_) => Board::System18,
        }
    }

    pub fn clock(&self) -> ClockSpec {
        match self {
            Hw::A(_) => CLOCK_16A,
            Hw::B(_) => CLOCK_16B,
            Hw::S(_) => CLOCK_18,
        }
    }

    pub fn reset(&mut self) {
        every!(self, h => h.reset())
    }

    pub fn video(&self) -> &VideoMem {
        every!(self, h => &h.bus.video)
    }

    pub fn video_mut(&mut self) -> &mut VideoMem {
        every!(self, h => &mut h.bus.video)
    }

    pub fn ctl(&self) -> &VideoCtl {
        every!(self, h => &h.bus.ctl)
    }

    pub fn ctl_mut(&mut self) -> &mut VideoCtl {
        every!(self, h => &mut h.bus.ctl)
    }

    pub fn workram(&self) -> &[u16] {
        every!(self, h => &h.bus.workram)
    }

    pub fn inputs(&self) -> InputState {
        every!(self, h => h.bus.inputs)
    }

    pub fn set_inputs(&mut self, inputs: InputState) {
        every!(self, h => h.bus.inputs = inputs)
    }

    pub fn set_extra_inputs(&mut self, extra: ExtraInputs) {
        match self {
            Hw::A(h) => h.bus.special.inputs = extra,
            Hw::B(h) => h.bus.special.inputs = extra,
            Hw::S(_) => {}
        }
    }

    pub fn dips(&self) -> Dips {
        every!(self, h => h.bus.dips)
    }

    pub fn set_dips(&mut self, dips: Dips) {
        every!(self, h => h.bus.dips = dips)
    }

    /// Verrouillage de défilement (nul en 16A).
    pub fn latch(&self) -> Latch16B {
        match self {
            Hw::A(_) => Latch16B::new(),
            Hw::B(h) => h.latch,
            Hw::S(h) => h.latch,
        }
    }

    pub fn sprite_banks(&self) -> [u8; 16] {
        match self {
            Hw::A(_) => IDENTITY_BANKS,
            Hw::B(h) => h.sprite_banks(),
            Hw::S(_) => IDENTITY_BANKS,
        }
    }

    pub fn read16(&mut self, addr: u32) -> u16 {
        every!(self, h => h.bus.read16(addr))
    }

    pub fn cipher(&self) -> Option<&Cipher> {
        match self {
            Hw::A(h) => h.bus.cipher.as_ref(),
            Hw::B(h) => h.bus.cipher.as_ref(),
            Hw::S(_) => None,
        }
    }

    /// La puce FD1094 du jeu : elle suit les instructions, les interruptions et le reset.
    pub fn fd1094(&mut self) -> Option<&mut Fd1094> {
        match self {
            Hw::A(h) => h.bus.cipher.as_mut().and_then(Cipher::fd1094_mut),
            Hw::B(h) => h.bus.cipher.as_mut().and_then(Cipher::fd1094_mut),
            Hw::S(_) => None,
        }
    }

    /// Lecture d'une instruction (différente d'une donnée sur un 68000 chiffré).
    pub fn fetch16(&mut self, addr: u32) -> u16 {
        match self {
            Hw::A(h) => h.bus.fetch16(addr),
            Hw::B(h) => h.bus.fetch16(addr),
            Hw::S(h) => h.bus.read16(addr),
        }
    }

    pub fn write16(&mut self, addr: u32, uds: bool, lds: bool, data: u16) {
        every!(self, h => h.write(addr, uds, lds, data))
    }

    /// Mot des mémoires du 68000, sans effet de bord.
    pub fn peek_word(&self, addr: u32) -> Option<u16> {
        every!(self, h => h.bus.peek_word(addr))
    }

    /// Octet de l'espace Z80, sans effet de bord.
    pub fn peek_z80(&self, addr: u16) -> u8 {
        every!(self, h => h.sound.io.peek(addr))
    }

    pub fn sound_time(&self) -> Tick {
        every!(self, h => h.sound.time)
    }

    /// État du serveur de broches du Z80 (savestates).
    pub fn sound_port(&self) -> (u64, Option<u8>, bool) {
        every!(self, h => h.sound.port_state())
    }

    pub fn set_sound_port(&mut self, port: (u64, Option<u8>, bool), time: Tick) {
        every!(self, h => {
            h.sound.set_port_state(port);
            h.sound.time = time;
        })
    }

    pub fn set_workram(&mut self, workram: Vec<u16>) {
        every!(self, h => h.bus.workram = workram)
    }

    pub fn sound_tick(&mut self, z80: &mut puce_z80::Cpu) {
        every!(self, h => h.sound_tick(z80))
    }

    /// Échantillons mono mixés par la carte son.
    pub fn take_audio(&mut self) -> Vec<f32> {
        every!(self, h => h.sound.io.take_audio())
    }

    /// Le 68000 est-il tenu en reset par le mapper ?
    pub fn cpu_held(&self) -> bool {
        match self {
            Hw::A(h) => h.lines.cpu_held,
            Hw::B(h) => h.cpu_held,
            Hw::S(h) => h.cpu_held,
        }
    }

    /// Le microcontrôleur ou un DMA arrête-t-il le 68000 (entre deux instructions) ?
    pub fn cpu_stalled(&self) -> bool {
        match self {
            Hw::A(_) => false,
            Hw::B(h) => h.mcu.as_ref().is_some_and(|m| m.stall > 0),
            Hw::S(h) => h.stall > 0,
        }
    }

    /// Le 68000 vient de passer une horloge arrêté : le DMA en cours avance d'autant.
    pub fn stalled_clock(&mut self) {
        if let Hw::S(h) = self {
            h.stall = h.stall.saturating_sub(CLOCK_18.m68k);
        }
    }

    /// La carte porte-t-elle un microcontrôleur ?
    pub fn has_mcu(&self) -> bool {
        match self {
            Hw::A(h) => h.mcu.is_some(),
            Hw::B(h) => h.mcu.is_some(),
            Hw::S(_) => false,
        }
    }

    /// Fait avancer le microcontrôleur jusqu'à `now`.
    pub fn run_mcu(&mut self, now: Tick, vblank: bool) {
        match self {
            Hw::A(h) => h.run_mcu(now, vblank),
            Hw::B(h) => h.run_mcu(now, vblank),
            Hw::S(_) => {}
        }
    }

    /// Consomme le front de relâche du reset.
    pub fn take_cpu_release(&mut self) -> bool {
        match self {
            Hw::A(h) => std::mem::take(&mut h.lines.cpu_release),
            Hw::B(h) => std::mem::take(&mut h.cpu_release),
            Hw::S(h) => std::mem::take(&mut h.cpu_release),
        }
    }

    /// Niveau d'IRQ demandé par le mapper (16B) ou par le microcontrôleur (16A) ; 0 : aucun.
    pub fn mapper_irq(&self) -> u8 {
        match self {
            Hw::A(h) => h.lines.irq,
            Hw::B(h) => h.mapper_irq,
            Hw::S(h) => h.mapper_irq,
        }
    }

    pub fn ack_mapper_irq(&mut self, level: u8) {
        let pending = match self {
            Hw::A(_) => return,
            Hw::B(h) => &mut h.mapper_irq,
            Hw::S(h) => &mut h.mapper_irq,
        };
        if *pending == level {
            *pending = 0;
        }
    }

    /// Début d'une trame.
    pub fn new_frame(&mut self) {
        match self {
            Hw::A(_) => {}
            Hw::B(h) => h.latch_done = false,
            Hw::S(h) => h.latch_done = false,
        }
    }

    pub fn latch_event(&mut self, now: Tick, frame_start: Tick) {
        match self {
            Hw::A(_) => {}
            Hw::B(h) => h.latch_event(now, frame_start),
            Hw::S(h) => {
                h.line_events(now);
                h.latch_event(now, frame_start);
            }
        }
    }
}
