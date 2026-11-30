//! Simulation du i8751 des jeux dont MAME n'exécute pas le microcontrôleur : ROM jamais lue
//! (Tough Turf, Wonder Boy III) ou inutilisée (Dump Matsumoto). Une fois par trame, au VBLANK,
//! elle retouche la RAM de travail ; l'interruption 4 reste celle de la carte.
//! Port de `tturf_i8751_sim`, `wb3_i8751_sim` (segas16b.cpp) et `dumpmtmt_i8751_sim`
//! (segas16a.cpp). Tout son état est dans la RAM : rien de plus à sauvegarder.

use s16_cart::romset::McuSim;
use s16_common::input::InputState;

use crate::hw::Hw;

/// Une trame de simulation ; rend l'octet à envoyer à la carte son, le cas échéant.
pub fn mcu_sim_frame(kind: McuSim, ram: &mut [u16], inputs: &InputState) -> Option<u8> {
    match kind {
        McuSim::ToughTurf => tough_turf(ram, inputs),
        McuSim::WonderBoy3 => wonder_boy_3(ram),
        McuSim::DumpMatsumoto => {
            dump_matsumoto_timer(ram);
            None
        }
    }
}

/// Octets $1D0 (commande son), $1E6-$1EA (entrées recopiées).
fn tough_turf(ram: &mut [u16], inputs: &InputState) -> Option<u8> {
    let command = ram[0x1D0 / 2];
    let sound = (command & 0xFF00 != 0).then_some(command as u8);
    if sound.is_some() {
        ram[0x1D0 / 2] = command & 0x00FF;
    }
    ram[0x1E6 / 2] = u16::from(inputs.service) << 8;
    ram[0x1E8 / 2] = u16::from(inputs.p1) << 8;
    ram[0x1EA / 2] = u16::from(inputs.p2) << 8;
    sound
}

/// Mot $008 : commande son dans l'octet bas, valeur dans l'octet haut.
fn wonder_boy_3(ram: &mut [u16]) -> Option<u8> {
    let command = ram[0x008 / 2];
    if command & 0x00FF == 0 {
        return None;
    }
    ram[0x008 / 2] = command & 0xFF00;
    Some((command >> 8) as u8)
}

/// Chronomètre du match : $200 = drapeau et 64e de seconde, $202 = secondes (BCD) et minutes.
fn dump_matsumoto_timer(ram: &mut [u16]) {
    let [mut flag, mut tick] = ram[0x200 / 2].to_be_bytes();
    let [mut sec, mut min] = ram[0x202 / 2].to_be_bytes();
    if tick == 0 && sec == 0 && min == 0 {
        flag = 1;
    } else if tick != 0 {
        tick -= 1;
    } else {
        tick = 0x40;
        if sec != 0 {
            sec = if sec & 0x0F != 0 {
                sec - 1
            } else {
                sec - 0x10 + 9
            };
        } else {
            sec = 0x59;
            if min != 0 {
                min -= 1;
            } else {
                (flag, tick, sec) = (1, 0, 0);
            }
        }
    }
    ram[0x200 / 2] = u16::from_be_bytes([flag, tick]);
    ram[0x202 / 2] = u16::from_be_bytes([sec, min]);
}

impl Hw {
    /// Au VBLANK : trame du microcontrôleur simulé, si le jeu en a un.
    pub fn run_mcu_sim(&mut self) {
        match self {
            Hw::A(h) => {
                // le seul jeu 16A simulé n'envoie rien à la carte son
                if let Some(kind) = h.sim {
                    let inputs = h.bus.inputs;
                    mcu_sim_frame(kind, &mut h.bus.workram, &inputs);
                }
            }
            Hw::B(h) => {
                let Some(kind) = h.sim else { return };
                let inputs = h.bus.inputs;
                if let Some(value) = mcu_sim_frame(kind, &mut h.bus.workram, &inputs) {
                    // registre 3 du 315-5195 : commande pour la carte son
                    let effect = h.bus.mcu_write(0x03, value);
                    h.apply(effect);
                }
            }
            Hw::S(_) => {}
        }
    }
}

#[cfg(test)]
#[path = "mcu_sim_tests.rs"]
mod tests;
