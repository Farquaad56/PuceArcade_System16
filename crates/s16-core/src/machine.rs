//! Machine System 16 (16A ou 16B) et System 18 : construction, reset, accesseurs.
//! spec: docs/spec/00-clock-timing.md, docs/ARCHITECTURE.md §Ordonnanceur

use puce_m68k::cpu::Cpu as Cpu68k;
use puce_z80::Cpu as CpuZ80;
use s16_bus::special_io::ExtraInputs;
use s16_common::clock::{Board, ClockSpec, Tick};
use s16_common::input::{Dips, InputState};
use s16_common::video::Framebuffer;

use crate::board16b::Hw16B;
use crate::board18::Hw18;
pub use crate::hw::{Hw, Hw16A, SoundBoard16A};

/// Machine state.
pub struct Machine {
    /// Nom court du romset (vérifié au chargement d'un savestate).
    pub game: &'static str,
    pub cpu: Cpu68k,
    /// Bus, mémoires et carte son de la carte mère.
    pub hw: Hw,
    pub z80: CpuZ80,
    /// Current time in ticks.
    pub now: Tick,
    /// Start of current frame (multiple of the frame period).
    pub frame_start: Tick,
    /// Frames executed since reset.
    pub frame: u64,
    /// IRQ4 pending (held until acknowledged).
    pub irq4: bool,
    /// Frame completion flag set by on_tick.
    pub frame_done: bool,
    /// VBLANK event already fired for this frame.
    pub vblank_done: bool,
    /// Output image, written by the VBLANK event (T402).
    pub fb: Framebuffer,
    /// Tile ROM region.
    pub tiles: Vec<u8>,
    /// Sprite ROM region (big-endian words already decoded).
    pub sprites: Vec<u16>,
    /// 16B : format de tuiles « alternatif » du jeu.
    pub alt_tiles: bool,
}

impl Machine {
    /// Construct machine from loaded game; calls reset().
    pub fn new(mut game: s16_cart::game::Game) -> Self {
        let hw = Hw::new(&mut game);
        let mut machine = Machine {
            game: game.set.name,
            cpu: Cpu68k::default(),
            hw,
            z80: CpuZ80::new(),
            now: 0,
            frame_start: 0,
            frame: 0,
            irq4: false,
            frame_done: false,
            vblank_done: false,
            fb: Framebuffer::new(),
            tiles: game.tiles,
            sprites: game.sprites,
            alt_tiles: game.set.alt_tiles,
        };
        machine.reset();
        machine
    }

    /// Full reset: bus, video, sound, CPUs, timing.
    pub fn reset(&mut self) {
        // Reset the main CPU.
        self.cpu = Cpu68k::default();
        self.cpu.reset();

        // Reset the Z80 sound CPU.
        self.z80 = CpuZ80::new();
        self.z80.reset();

        self.hw.reset();
        if let Some(chip) = self.hw.fd1094() {
            chip.reset();
        }
        self.fb = Framebuffer::new();

        // Reset timing state.
        self.now = 0;
        self.frame_start = 0;
        self.frame = 0;
        self.irq4 = false;
        self.frame_done = false;
        self.vblank_done = false;
    }

    pub fn board(&self) -> Board {
        self.hw.board()
    }

    /// Diviseurs d'horloge de la carte mère.
    pub fn clock(&self) -> ClockSpec {
        self.hw.clock()
    }

    /// Images par seconde de la carte mère.
    pub fn frame_hz(&self) -> f64 {
        let c = self.clock();
        c.tick_hz as f64 / c.frame() as f64
    }

    /// Matériel 16A, si la machine en est une.
    pub fn hw16a(&self) -> Option<&Hw16A> {
        match &self.hw {
            Hw::A(h) => Some(h),
            Hw::B(_) | Hw::S(_) => None,
        }
    }

    pub fn hw16a_mut(&mut self) -> Option<&mut Hw16A> {
        match &mut self.hw {
            Hw::A(h) => Some(h),
            Hw::B(_) | Hw::S(_) => None,
        }
    }

    /// Matériel 16B, si la machine en est une.
    pub fn hw16b(&self) -> Option<&Hw16B> {
        match &self.hw {
            Hw::B(h) => Some(h),
            Hw::A(_) | Hw::S(_) => None,
        }
    }

    pub fn hw16b_mut(&mut self) -> Option<&mut Hw16B> {
        match &mut self.hw {
            Hw::B(h) => Some(h),
            Hw::A(_) | Hw::S(_) => None,
        }
    }

    /// Matériel System 18, si la machine en est une.
    pub fn hw18(&self) -> Option<&Hw18> {
        match &self.hw {
            Hw::S(h) => Some(h),
            Hw::A(_) | Hw::B(_) => None,
        }
    }

    pub fn hw18_mut(&mut self) -> Option<&mut Hw18> {
        match &mut self.hw {
            Hw::S(h) => Some(h),
            Hw::A(_) | Hw::B(_) => None,
        }
    }

    /// Borrow the framebuffer (rendered image).
    pub fn framebuffer(&self) -> &Framebuffer {
        &self.fb
    }

    /// Frames executed since reset.
    pub fn frame_count(&self) -> u64 {
        self.frame
    }

    /// Set input state and propagate to bus.
    pub fn set_inputs(&mut self, i: InputState) {
        self.hw.set_inputs(i);
    }

    /// Ports et compteurs propres aux jeux à commandes spéciales (voir `controls`).
    pub fn set_extra_inputs(&mut self, extra: ExtraInputs) {
        self.hw.set_extra_inputs(extra);
    }

    /// Set DIP switches.
    pub fn set_dips(&mut self, d: Dips) {
        self.hw.set_dips(d);
    }

    /// Take mixed audio samples (duplicated to stereo).
    pub fn take_audio(&mut self) -> Vec<[f32; 2]> {
        let mono = self.hw.take_audio();
        mono.into_iter().map(|m| [m, m]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::synthetic_game;

    fn make_machine() -> Machine {
        // NOP loop program: 4E71 (NOP) repeated.
        let program = vec![0x4E, 0x71];
        let game = synthetic_game(&program);
        Machine::new(game)
    }

    #[test]
    fn construction_resets_state() {
        let m = make_machine();
        assert_eq!(m.now, 0);
        assert_eq!(m.frame_start, 0);
        assert_eq!(m.frame_count(), 0);
        assert!(!m.irq4);
    }

    #[test]
    fn reset_clears_timing() {
        let mut m = make_machine();
        m.now = 12345;
        m.frame_start = 10000;
        m.frame = 99;
        m.irq4 = true;
        m.reset();
        assert_eq!(m.now, 0);
        assert_eq!(m.frame_start, 0);
        assert_eq!(m.frame_count(), 0);
        assert!(!m.irq4);
    }

    #[test]
    fn framebuffer_is_black_320x224() {
        let m = make_machine();
        let fb = m.framebuffer();
        assert_eq!(fb.pixels.len(), 320 * 224);
        // All pixels should be black (0) initially.
        for &pix in &fb.pixels {
            assert_eq!(pix, 0);
        }
    }

    #[test]
    fn set_inputs_propagates_to_bus() {
        let mut m = make_machine();
        m.set_inputs(InputState {
            service: 0xFF,
            p1: 0x3C,
            ..Default::default()
        });
        assert_eq!(m.hw.inputs().p1, 0x3C);
    }

    #[test]
    fn set_dips_propagates_to_bus() {
        let mut m = make_machine();
        m.set_dips(Dips {
            dsw1: 0x55,
            dsw2: 0xAA,
        });
        assert_eq!(m.hw.dips().dsw1, 0x55);
        assert_eq!(m.hw.dips().dsw2, 0xAA);
    }

    #[test]
    fn take_audio_empty_on_fresh_machine() {
        let mut m = make_machine();
        let audio = m.take_audio();
        assert!(audio.is_empty());
    }
}
