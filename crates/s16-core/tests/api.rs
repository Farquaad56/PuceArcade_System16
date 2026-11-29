//! Tests de l'API publique s16-core (T403).
//! Vérifie que chaque trame produit le bon nombre d'échantillons audio.

use s16_core::machine::Machine;
use s16_core::testutil::synthetic_game;

/// Programme NOP infini : vecteurs SSP/PC puis BRA.S * (boucle sur place).
fn nop_loop_machine() -> Machine {
    let program = [0x60u8, 0xFE]; // BRA.S *
    let game = synthetic_game(&program);
    Machine::new(game)
}

#[test]
fn each_frame_produces_correct_audio_samples() {
    let mut m = nop_loop_machine();

    // Première trame : peut produire de l'audio (pas d'assertion).
    m.run_frame();
    let _first = m.take_audio().len();

    // Trames suivantes : chacune produit 1041 ou 1042 échantillons.
    for i in 1..=5 {
        m.run_frame();
        let samples = m.take_audio().len();
        assert!(
            (1041..=1042).contains(&samples),
            "trame {}: {} échantillons (attendu 1041-1042)",
            i,
            samples
        );
    }
}

#[test]
fn sixty_frames_produce_expected_total_samples() {
    let mut m = nop_loop_machine();

    // Exécuter 60 trames.
    for _ in 0..60 {
        m.run_frame();
    }

    // Collecter tout l'audio.
    let audio = m.take_audio();
    let total = audio.len();

    // Attendu : ~62500 échantillons (±2).
    assert!(
        (62498..=62502).contains(&total),
        "60 trames: {} échantillons (attendu 62500 ±2)",
        total
    );
}
