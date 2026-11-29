//! Partie System 16B jouée sur les vraies ROM, et comparaison golden (T712, T713).

use std::path::Path;

use s16_core::machine::Machine;
use s16_core::{load_game, Config};
use s16_testkit::golden::{diff_frame, golden_dir, load_png_rgb, write_diff_ppm};

use crate::script;

/// Trames comparées à MAME : 120 (auto-test), 600, 1500, 3000.
const GOLDEN_FRAMES: [u64; 4] = [120, 600, 1500, 3000];
/// Proportion maximale de pixels différents.
const MAX_DIFF_RATIO: f64 = 0.02;

pub fn machine(name: &str) -> Machine {
    let toml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../s16.toml");
    let config = Config::load(&toml).expect("s16.toml");
    Machine::new(load_game(&config, name).expect("ROMs du jeu"))
}

pub struct Run {
    pub audio: Vec<[f32; 2]>,
    pub machine: Machine,
    /// Fins de trame où le uPD7759 jouait.
    pub speech_frames: u64,
}

/// Joue `frames` trames avec une pièce puis START.
pub fn play(name: &str, frames: u64) -> Run {
    let mut machine = machine(name);
    let mut audio = Vec::new();
    let mut speech_frames = 0;
    for frame in 0..frames {
        machine.set_inputs(script::inputs_at(frame));
        machine.run_frame();
        assert!(!machine.cpu.is_halted(), "68000 arrêté, trame {frame}");
        audio.extend(machine.take_audio());
        let speaking = machine.hw16b().expect("16B").sound.io.upd.busy_r() == 0;
        speech_frames += u64::from(speaking);
    }
    Run {
        audio,
        machine,
        speech_frames,
    }
}

/// Écarte au plus 2 % des pixels des captures de MAME, sans entrées.
pub fn golden(name: &str) {
    let mut machine = machine(name);
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    for frame in 1..=3000u64 {
        machine.run_frame();
        assert!(!machine.cpu.is_halted(), "68000 arrêté, trame {frame}");
        if !GOLDEN_FRAMES.contains(&frame) {
            continue;
        }
        let path = golden_dir(name).join(format!("f{frame:06}.png"));
        let (w, h, expected) =
            load_png_rgb(&path).unwrap_or_else(|e| panic!("capture MAME {} : {e}", path.display()));
        let diff = diff_frame(machine.framebuffer(), &expected, w, h).expect("taille");
        if diff.ratio() > MAX_DIFF_RATIO {
            let out = target.join(format!("diff/{name}_f{frame:06}.ppm"));
            std::fs::create_dir_all(target.join("diff")).expect("dossier diff");
            write_diff_ppm(machine.framebuffer(), &expected, &out).expect("diff PPM");
            panic!(
                "trame {frame} : {:.2} % de pixels différents",
                diff.ratio() * 100.0
            );
        }
    }
}
