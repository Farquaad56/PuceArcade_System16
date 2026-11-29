use super::*;

fn mapped(controls: Controls, board: Board, panel: &Panel) -> (InputState, ExtraInputs) {
    ControlMapper::new(controls, board)
        .map(panel)
        .expect("commandes spéciales")
}

#[test]
fn standard_games_are_left_to_the_standard_mapping() {
    let mut m = ControlMapper::new(Controls::Standard, Board::System16B);
    assert_eq!(m.map(&Panel::default()), None);
}

#[test]
fn nothing_pressed_leaves_every_port_high() {
    for controls in [Controls::PassingShotJ, Controls::Sdi, Controls::DunkShot] {
        let (std, extra) = mapped(controls, Board::System16B, &Panel::default());
        assert_eq!(std, InputState::default());
        assert_eq!(extra, ExtraInputs::default());
    }
}

#[test]
fn tennis_wires_four_players_and_their_starts() {
    let mut p = Panel::default();
    p.players[0].down = true;
    p.players[1].left = true;
    p.players[2].buttons[0] = true;
    p.players[2].start = true;
    p.players[3].buttons[3] = true;
    p.players[3].start = true;
    let (std, extra) = mapped(Controls::PassingShot16A, Board::System16A, &p);
    assert_eq!((std.p1, std.p2), (!0x01, !0x08));
    assert_eq!((extra.p3, extra.p4), (!0x10, !0x80));
    assert_eq!(std.service, !(0x40 | 0x80));
}

#[test]
fn sdi_uses_the_stick_for_the_satellite_and_buttons_for_the_ball() {
    let mut p = Panel::default();
    p.players[0].up = true;
    p.players[1].right = true;
    p.players[0].buttons[0] = true;
    let (std, extra) = mapped(Controls::Sdi, Board::System16B, &p);
    assert_eq!(extra.unused, !(0x02 | 0x40));
    assert_eq!(std.service, !0x40);
    assert_eq!(extra.analog, [0; 8], "le manche ne bouge pas le viseur");

    let mut p = Panel::default();
    p.players[0].buttons[5] = true; // droite
    p.players[0].buttons[3] = true; // bas
    let (_, b) = mapped(Controls::Sdi, Board::System16B, &p);
    assert_eq!(&b.analog[..2], &[251, 5], "16B : X inversé");
    let (_, a) = mapped(Controls::Sdi, Board::System16A, &p);
    assert_eq!(&a.analog[..2], &[5, 251], "16A : Y inversé");
}

#[test]
fn a_held_direction_keeps_rolling_the_ball_and_motion_adds_to_it() {
    let mut m = ControlMapper::new(Controls::DunkShot, Board::System16B);
    let mut p = Panel::default();
    p.players[1].right = true; // X2, sens normal
    p.motion = [0, 0, 3, -2];
    m.map(&p);
    let (_, extra) = m.map(&p).expect("commandes spéciales");
    assert_eq!(extra.analog[2], 16);
    assert_eq!(extra.analog[3], 4, "Y2 inversé");
    m.reset();
    let (_, extra) = m.map(&Panel::default()).expect("commandes spéciales");
    assert_eq!(extra.analog, [0; 8]);
}

#[test]
fn dunk_shot_packs_the_eight_buttons_in_one_port() {
    let mut p = Panel::default();
    p.players[0].buttons[0] = true;
    p.players[3].buttons[1] = true;
    let (std, _) = mapped(Controls::DunkShot, Board::System16B, &p);
    assert_eq!((std.p1, std.p2), (!(0x02 | 0x40), 0xFF));
}

#[test]
fn quartet_gives_each_player_a_port_and_a_coin() {
    let mut panel = Panel::default();
    panel.players[0].left = true;
    panel.players[1].buttons[0] = true;
    panel.players[2].up = true;
    panel.coins[3] = true;
    let mut mapper = ControlMapper::new(Controls::Quartet, Board::System16A);
    let (std, extra) = mapper.map(&panel).expect("panneau");
    assert_eq!((std.service, std.p1), (!0x08, !0x20));
    assert_eq!((extra.unused, std.p2), (!0x02, !0x40));
}
