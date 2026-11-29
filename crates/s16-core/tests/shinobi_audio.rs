//! Shinobi avec ses ROMs : musique et échantillons (uPD7751).
//! `cargo test --release -p s16-core --test shinobi_audio -- --include-ignored`

#[path = "common/script.rs"]
mod script;

use s16_core::machine::Machine;
use s16_core::{load_game, Config};
use std::path::Path;

struct Run {
    audio: Vec<[f32; 2]>,
    dac_values: std::collections::BTreeSet<u8>,
}

fn play(frames: u64) -> Run {
    let toml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../s16.toml");
    let config = Config::load(&toml).expect("s16.toml");
    let mut machine = Machine::new(load_game(&config, "shinobi").expect("ROMs de shinobi"));
    let mut run = Run {
        audio: Vec::new(),
        dac_values: Default::default(),
    };
    for frame in 0..frames {
        machine.set_inputs(script::inputs_at(frame));
        machine.run_frame();
        assert!(!machine.cpu.is_halted(), "68000 arrêté, trame {frame}");
        run.audio.extend(machine.take_audio());
        run.dac_values
            .insert(machine.hw16a().expect("16A").sound.io.sample.board.dac);
    }
    run
}

#[test]
#[ignore] // ROMs requises
fn music_and_samples_are_deterministic() {
    let first = play(3000);
    let peak = first.audio.iter().fold(0f32, |m, s| m.max(s[0].abs()));
    println!(
        "{} échantillons, crête {peak:.3}, {} valeurs de DAC relevées en fin de trame",
        first.audio.len(),
        first.dac_values.len()
    );
    assert!(peak > 0.01, "audio muet");
    assert!(first.dac_values.len() >= 16, "le uPD7751 ne joue rien");
    let second = play(3000);
    assert!(first.audio == second.audio, "audio non déterministe");
}
