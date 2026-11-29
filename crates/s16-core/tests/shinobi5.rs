//! shinobi5 (System 16B) avec ses ROM.
//! `cargo test --release -p s16-core --test shinobi5 -- --include-ignored`

#[path = "common/run16b.rs"]
mod run16b;
#[path = "common/script.rs"]
mod script;

/// Image qui change après la pièce et START, musique et voix, deux fois à l'identique.
#[test]
#[ignore] // ROMs requises
fn shinobi5_plays_with_music_and_speech() {
    let first = run16b::play("shinobi5", 3000);
    let peak = first.audio.iter().fold(0f32, |m, s| m.max(s[0].abs()));
    println!(
        "{} échantillons, crête {peak:.3}, {} trames avec voix",
        first.audio.len(),
        first.speech_frames
    );
    assert!(peak > 0.01, "audio muet");
    assert!(first.speech_frames > 0, "le uPD7759 ne joue rien");
    let mut attract = run16b::machine("shinobi5");
    for _ in 0..3000 {
        attract.run_frame();
    }
    assert!(
        attract.framebuffer() != first.machine.framebuffer(),
        "la pièce et START ne changent rien"
    );
    let second = run16b::play("shinobi5", 3000);
    assert!(first.audio == second.audio, "audio non déterministe");
    assert!(first.machine.framebuffer() == second.machine.framebuffer());
}

/// Sauvegarde en cours de partie, puis 300 trames identiques (T714).
#[test]
#[ignore] // ROMs requises
fn shinobi5_resumes_from_a_savestate() {
    let mut first = run16b::play("shinobi5", 1000).machine;
    let saved = first.save_state().expect("sauvegarde");
    let play = |m: &mut s16_core::machine::Machine| {
        for frame in 1000..1300 {
            m.set_inputs(script::inputs_at(frame));
            m.run_frame();
        }
        m.take_audio()
    };
    first.take_audio();
    let audio = play(&mut first);
    let mut second = run16b::machine("shinobi5");
    second.load_state(&saved).expect("chargement");
    second.take_audio();
    assert!(play(&mut second) == audio, "audio différent");
    assert!(
        second.framebuffer() == first.framebuffer(),
        "image différente"
    );
    assert!(second.save_state().expect("état") == first.save_state().expect("état"));
}

#[test]
#[ignore] // ROMs et captures MAME requises
fn shinobi5_golden_comparison() {
    run16b::golden("shinobi5");
}

/// Contrôle croisé : l'autre version 16B de la même carte.
#[test]
#[ignore] // ROMs requises
fn shinobi2d_plays_with_sound() {
    let run = run16b::play("shinobi2d", 3000);
    let peak = run.audio.iter().fold(0f32, |m, s| m.max(s[0].abs()));
    println!("crête {peak:.3}, {} trames avec voix", run.speech_frames);
    assert!(peak > 0.01, "audio muet");
}
