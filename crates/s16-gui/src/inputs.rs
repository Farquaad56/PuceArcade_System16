//! Commandes JAMMA (actives hautes) -> ports d'entrée System 16 (actifs bas).
//! spec: docs/spec/01-memory-map-16a.md §Entrées ; bits : s16_common::InputState.

use puce_jamma::inputs::{JammaInputs, PlayerControls};
use puce_jamma::util::active_low;
use s16_common::input::InputState;

/// Octet d'un joueur. Comme MAME : bouton JAMMA 1 = BUTTON1 (bit 1), 2 = BUTTON2 (bit 2),
/// 3 = BUTTON3 (bit 0). Le bit 3 n'est pas câblé (toujours à 1).
fn player_byte(p: &PlayerControls) -> u8 {
    0x08 | active_low(p.buttons[2], 0x01)
        | active_low(p.buttons[0], 0x02)
        | active_low(p.buttons[1], 0x04)
        | active_low(p.down, 0x10)
        | active_low(p.up, 0x20)
        | active_low(p.right, 0x40)
        | active_low(p.left, 0x80)
}

pub fn to_s16_inputs(j: &JammaInputs) -> InputState {
    let [p1, p2, ..] = &j.players;
    // SERVICE : pièce 1, pièce 2, test, service, start 1, start 2, (1), (1)
    let service = 0xC0
        | active_low(j.coins[0], 0x01)
        | active_low(j.coins[1], 0x02)
        | active_low(j.test, 0x04)
        | active_low(j.service, 0x08)
        | active_low(p1.start, 0x10)
        | active_low(p2.start, 0x20);
    InputState {
        service,
        p1: player_byte(p1),
        p2: player_byte(p2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_pressed_is_default() {
        assert_eq!(
            to_s16_inputs(&JammaInputs::default()),
            InputState::default()
        );
    }

    #[test]
    fn player_one_button_one_and_left() {
        let mut j = JammaInputs::default();
        j.players[0].buttons[0] = true;
        j.players[0].left = true;
        let s = to_s16_inputs(&j);
        assert_eq!((s.p1, s.p2, s.service), (!0x02 & !0x80, 0xFF, 0xFF));
    }

    #[test]
    fn every_control_has_its_own_bit() {
        let mut j = JammaInputs::default();
        j.players[1].up = true;
        j.players[1].down = true;
        j.players[1].right = true;
        j.players[1].buttons = [false, true, true, true, true, true];
        assert_eq!(to_s16_inputs(&j).p2, !(0x01 | 0x04 | 0x10 | 0x20 | 0x40));

        let mut j = JammaInputs {
            coins: [true; 4],
            test: true,
            service: true,
            ..Default::default()
        };
        j.players[0].start = true;
        j.players[1].start = true;
        j.players[2].start = true;
        assert_eq!(to_s16_inputs(&j).service, 0xC0);
    }
}
