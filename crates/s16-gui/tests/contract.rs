//! T606 — bout en bout par le contrat JAMMA uniquement (`Box<dyn JammaBoard>`), comme le frontal.

use std::path::Path;

use puce_jamma::board::JammaBoard;
use puce_jamma::inputs::JammaInputs;
use s16_cart::config::Config;
use s16_cart::game::load_game;
use s16_common::input::InputState;
use s16_core::machine::Machine;
use s16_core::testutil::synthetic_game;
use s16_gui::S16Board;

/// MOVE.W $00C41002,D0 ; MOVE.W D0,$00C70000 ; BRA.S début — recopie P1 en RAM à chaque tour.
fn copy_p1_board() -> Box<dyn JammaBoard> {
    let program = [
        0x30, 0x39, 0x00, 0xC4, 0x10, 0x02, 0x33, 0xC0, 0x00, 0xC7, 0x00, 0x00, 0x60, 0xF2,
    ];
    Box::new(S16Board::new(synthetic_game(&program)))
}

#[test]
fn inputs_reach_the_68000() {
    let mut b = copy_p1_board();
    let mut j = JammaInputs::default();
    j.players[0].right = true;
    j.players[0].buttons[0] = true;
    b.set_inputs(&j);
    b.run_frame();
    let d = b.debug().expect("débogueur");
    assert_eq!(d.peek(0, 0xC70001), !0x40 & !0x02);
}

#[test]
fn sixty_frames_cadence() {
    let mut b = copy_p1_board();
    let mut audio = Vec::new();
    for _ in 0..60 {
        b.run_frame();
        b.take_audio(&mut audio);
    }
    assert_eq!(b.frame_count(), 60);
    // une seconde à 62 500 Hz, plus la fin de la dernière instruction
    assert!((62_500..=62_502).contains(&audio.len()), "{}", audio.len());
}

/// Pièce de la trame 600 à 609, Start de 700 à 709 : vus par la machine et par le contrat.
fn script(frame: u64) -> (InputState, JammaInputs) {
    let (coin, start) = ((600..610).contains(&frame), (700..710).contains(&frame));
    let mut direct = InputState::default();
    if coin {
        direct.service &= !0x01;
    }
    if start {
        direct.service &= !0x10;
    }
    let mut jamma = JammaInputs::default();
    jamma.coins[0] = coin;
    jamma.players[0].start = start;
    (direct, jamma)
}

/// ROM réelles : l'adaptateur ne change ni les images ni le son (attract, pièce, Start, jeu).
#[test]
#[ignore = "ROM commerciales (s16.toml)"]
fn shinobi_through_the_contract_matches_the_machine() {
    contract_matches_machine("shinobi", 60.0);
}

/// Le même bout en bout sur la version System 16B.
#[test]
#[ignore = "ROM commerciales (s16.toml)"]
fn shinobi5_through_the_contract_matches_the_machine() {
    contract_matches_machine("shinobi5", 6_293_700.0 / (400.0 * 262.0));
}

fn contract_matches_machine(name: &str, hz: f64) {
    let cfg = Config::load(Path::new("../../s16.toml")).expect("s16.toml");
    let game = || load_game(&cfg, name).expect("ROM du jeu");
    let mut machine = Machine::new(game());
    let mut board: Box<dyn JammaBoard> = Box::new(S16Board::new(game()));
    assert!((board.info().video.refresh_hz - hz).abs() < 1e-9);
    assert!((machine.frame_hz() - hz).abs() < 1e-9);
    let (mut direct_audio, mut board_audio) = (Vec::new(), Vec::new());
    for frame in 0..900 {
        let (direct, jamma) = script(frame);
        machine.set_inputs(direct);
        board.set_inputs(&jamma);
        machine.run_frame();
        board.run_frame();
        direct_audio.extend(machine.take_audio().iter().map(|s| s[0]));
        board.take_audio(&mut board_audio);
        assert!(
            board.video().pixels == machine.framebuffer().pixels,
            "images différentes à la trame {frame}"
        );
    }
    assert!(direct_audio == board_audio, "sons différents");
    assert!(board_audio.iter().any(|&s| s != 0.0), "aucun son");
}
