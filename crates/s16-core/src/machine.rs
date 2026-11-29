//! System 16A Machine: construction, reset, accessors.
//! spec: docs/spec/00-clock-timing.md, docs/ARCHITECTURE.md §Ordonnanceur

use puce_m68k::cpu::Cpu as Cpu68k;
use puce_z80::Cpu as CpuZ80;
use s16_common::clock::{Tick, CLOCK_16A};
use s16_common::input::{Dips, InputState};
use s16_common::video::Framebuffer;

/// Carte son 16A : Z80, YM2151 et uPD7751.
pub type SoundBoard16A =
    s16_bus::soundboard::SoundBoard<s16_bus::sound16a::Sound16A<s16_bus::upd7751::Upd7751>>;

/// System 16A machine state.
pub struct Machine {
    /// Nom court du romset (vérifié au chargement d'un savestate).
    pub game: &'static str,
    pub cpu: Cpu68k,
    pub bus: s16_bus::map16a::Bus16A,
    pub sound: SoundBoard16A,
    pub z80: CpuZ80,
    /// Current time in ticks.
    pub now: Tick,
    /// Start of current frame (multiple of CLOCK_16A.frame()).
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
}

impl Machine {
    /// Construct machine from loaded game; calls reset().
    pub fn new(game: s16_cart::game::Game) -> Self {
        // Build the main bus with program ROM.
        let mut bus = s16_bus::map16a::Bus16A::new(0x40000);
        bus.load_rom(&game.maincpu);
        bus.dips = game.dips;

        // Sound board (Z80 + YM2151 + uPD7751 ; muet si le jeu n'en a pas).
        let samples = s16_bus::upd7751::Upd7751::new(&game.upd7751, game.upd7751data);
        let sound_io = s16_bus::sound16a::Sound16A::new(game.soundcpu, samples);
        let sound = s16_bus::soundboard::SoundBoard::new(sound_io, CLOCK_16A.z80);

        let mut machine = Machine {
            game: game.set.name,
            cpu: Cpu68k::default(),
            bus,
            sound,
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

        // I/O chip and video controls (RAM contents are kept).
        self.bus.ppi = s16_bus::i8255::Ppi::new();
        let layer_mask = self.bus.ctl.layer_mask;
        self.bus.ctl = Default::default();
        self.bus.ctl.layer_mask = layer_mask;

        // Sound board and pin server.
        self.sound.reset();
        self.sound.io.reset();
        self.fb = Framebuffer::new();

        // Reset timing state.
        self.now = 0;
        self.frame_start = 0;
        self.frame = 0;
        self.irq4 = false;
        self.frame_done = false;
        self.vblank_done = false;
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
        self.bus.inputs = i;
    }

    /// Set DIP switches.
    pub fn set_dips(&mut self, d: Dips) {
        self.bus.dips = d;
    }

    /// Take mixed audio samples (duplicated to stereo).
    pub fn take_audio(&mut self) -> Vec<[f32; 2]> {
        let mono = self.sound.io.take_audio();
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
        assert_eq!(m.bus.inputs.p1, 0x3C);
    }

    #[test]
    fn set_dips_propagates_to_bus() {
        let mut m = make_machine();
        m.set_dips(Dips {
            dsw1: 0x55,
            dsw2: 0xAA,
        });
        assert_eq!(m.bus.dips.dsw1, 0x55);
        assert_eq!(m.bus.dips.dsw2, 0xAA);
    }

    #[test]
    fn take_audio_empty_on_fresh_machine() {
        let mut m = make_machine();
        let audio = m.take_audio();
        assert!(audio.is_empty());
    }
}
