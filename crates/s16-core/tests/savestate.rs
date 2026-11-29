//! Savestates : format, refus des données invalides, reprise déterministe.

use s16_core::machine::Machine;
use s16_core::testutil::synthetic_game;

/// Boucle qui incrémente un mot en RAM et le recopie en palette.
fn counting_machine() -> Machine {
    // ADDQ.W #1,$C70000 ; MOVE.W $C70000,$840000 ; BRA.S début
    let program = [
        0x52, 0x79, 0x00, 0xC7, 0x00, 0x00, 0x33, 0xF9, 0x00, 0xC7, 0x00, 0x00, 0x00, 0x84, 0x00,
        0x00, 0x60, 0xEE,
    ];
    Machine::new(synthetic_game(&program))
}

fn run(m: &mut Machine, frames: usize) -> Vec<[f32; 2]> {
    for _ in 0..frames {
        m.run_frame();
    }
    m.take_audio()
}

#[test]
fn save_load_save_is_identical() {
    let mut m = counting_machine();
    run(&mut m, 5);
    let first = m.save_state().unwrap();
    assert_eq!(&first[..4], b"S16S");
    m.load_state(&first).unwrap();
    assert!(m.save_state().unwrap() == first);
}

#[test]
fn loading_resumes_deterministically() {
    let mut m = counting_machine();
    run(&mut m, 20);
    let saved = m.save_state().unwrap();
    let audio = run(&mut m, 20);
    let end = m.save_state().unwrap();
    assert!(m.hw.workram()[0] != 0);

    let mut fresh = counting_machine();
    fresh.load_state(&saved).unwrap();
    assert!(run(&mut fresh, 20) == audio);
    assert!(fresh.save_state().unwrap() == end);
}

#[test]
fn invalid_data_is_refused_and_changes_nothing() {
    let mut m = counting_machine();
    run(&mut m, 2);
    let saved = m.save_state().unwrap();
    run(&mut m, 2);
    let before = m.save_state().unwrap();

    for cut in [0, 3, 4, 7, 8, 40, saved.len() / 2, saved.len() - 1] {
        assert!(m.load_state(&saved[..cut]).is_err(), "coupé à {cut}");
    }
    let mut longer = saved.clone();
    longer.push(0);
    assert!(m.load_state(&longer).is_err(), "octet en trop");
    let mut version = saved.clone();
    // l'ancienne version 1 et une version future sont refusées
    for v in [1, 3] {
        version[4] = v;
        assert!(m.load_state(&version).unwrap_err().contains("version"));
    }
    assert!(m.load_state(b"CPS1\x01\0\0\0").is_err());

    m.game = "autre";
    assert!(m.load_state(&saved).unwrap_err().contains("autre jeu"));
    m.game = "shinobi";
    assert!(m.save_state().unwrap() == before);
}

/// Partie réelle : sauvegarde à la trame 1000, puis 300 trames identiques.
#[test]
#[ignore] // ROMs requises
fn shinobi_resumes_with_same_image_audio_and_state() {
    let toml = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../s16.toml");
    let config = s16_core::Config::load(&toml).expect("s16.toml");
    let load = || Machine::new(s16_core::load_game(&config, "shinobi").expect("ROMs de shinobi"));
    let play = |m: &mut Machine, range: std::ops::Range<u64>| {
        for frame in range {
            m.set_inputs(script::inputs_at(frame));
            m.run_frame();
        }
        m.take_audio()
    };
    let mut first = load();
    play(&mut first, 0..1000);
    let saved = first.save_state().unwrap();
    let audio = play(&mut first, 1000..1300);

    let mut second = load();
    second.load_state(&saved).unwrap();
    assert!(play(&mut second, 1000..1300) == audio, "audio différent");
    assert!(
        second.framebuffer() == first.framebuffer(),
        "image différente"
    );
    assert!(second.save_state().unwrap() == first.save_state().unwrap());
}

#[path = "common/script.rs"]
mod script;
