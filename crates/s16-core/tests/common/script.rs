//! Scénario d'entrées commun : une pièce puis START.

use s16_common::input::InputState;

/// Entrées de la trame `frame` : pièce de 600 à 609, START de 700 à 709.
pub fn inputs_at(frame: u64) -> InputState {
    let mut inputs = InputState::default();
    if (600..610).contains(&frame) {
        inputs.service &= !0x01;
    }
    if (700..710).contains(&frame) {
        inputs.service &= !0x10;
    }
    inputs
}
