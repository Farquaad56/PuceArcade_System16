//! Valeurs de la carte T919.
use crate::machine::Machine;
use crate::testutil::{synthetic_game_16b, synthetic_game_18};

/// Compteur écrit en boucle en palette : l'état évolue à chaque trame.
fn machine() -> Machine {
    // LEA $400000.L inutile ici : ADDQ.W #1,D0 ; BRA.S retour
    Machine::new(synthetic_game_18(&[0x52, 0x40, 0x60, 0xFC]))
}

fn run(m: &mut Machine, frames: u32) -> (Vec<u32>, Vec<[f32; 2]>, u64, u32) {
    m.take_audio();
    for _ in 0..frames {
        m.run_frame();
    }
    let d0 = m.cpu.state().d[0];
    (m.framebuffer().pixels.to_vec(), m.take_audio(), m.now, d0)
}

#[test]
fn a_loaded_state_replays_the_same_frames() {
    let mut m = machine();
    run(&mut m, 30);
    let saved = m.save_state().expect("sauvegarde");
    let first = run(&mut m, 30);
    m.load_state(&saved).expect("chargement");
    let second = run(&mut m, 30);
    assert_eq!(first, second);
    // une autre machine du même jeu reprend au même point
    let mut other = machine();
    other.load_state(&saved).expect("chargement");
    assert_eq!(run(&mut other, 30), first);
}

#[test]
fn a_system18_state_is_refused_by_another_board() {
    let mut m = machine();
    m.run_frame();
    let saved = m.save_state().expect("sauvegarde");
    let mut other = Machine::new(synthetic_game_16b(&[0x60, 0xFE]));
    assert!(other.load_state(&saved).is_err());
    // même nom de jeu, autre carte : refusé aussi
    other.game = "shdancer";
    assert!(other.load_state(&saved).is_err());
}

#[test]
fn a_truncated_state_changes_nothing() {
    let mut m = machine();
    m.run_frame();
    let saved = m.save_state().expect("sauvegarde");
    let now = m.now;
    assert!(m.load_state(&saved[..saved.len() / 2]).is_err());
    assert_eq!(m.now, now);
}
