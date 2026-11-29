// license:BSD-3-Clause
// copyright-holders:Nicola Salmoria, Andreas Naive, Charles MacDonald
//! 68000 chiffré Hitachi FD1094, port de ref/mame-sega/fd1094.cpp.
//!
//! Seules les instructions sont chiffrées. La clé dépend d'un état de 8 bits que le programme
//! choisit par `CMPI.L #$xxxxFFFF,D0`. Les interruptions passent dans un état fixe jusqu'au RTE.

use serde::{Deserialize, Serialize};

use crate::fd1094_core::{decrypt_word, MASKED_OPCODES};

pub const KEY_LEN: usize = 0x2000;

const CMPI_L_D0: u16 = 0x0C80;
const RTE: u16 = 0x4E73;

/// Partie variable de la puce, à sauvegarder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fd1094State {
    pub selected: u8,
    pub irq_mode: bool,
}

#[derive(Clone, Debug)]
pub struct Fd1094 {
    key: Vec<u8>,
    /// Deux tables d'instructions refusées, indexées par `instruction >> 1`.
    masked: [Vec<bool>; 2],
    pub state: Fd1094State,
    /// `CMPI.L #imm,D0` en cours : (adresse du mot bas de la valeur, mot haut).
    armed: Option<(u32, u16)>,
}

fn masked_tables() -> [Vec<bool>; 2] {
    let mut plain = vec![false; 0x8000];
    for op in MASKED_OPCODES {
        plain[usize::from(op >> 1)] = true;
    }
    // la seconde table refuse en plus les sauts et branchements
    let mut strict = plain.clone();
    for op in (0..=u16::MAX).step_by(2) {
        if op & 0xFF80 == 0x4E80 || op & 0xF0F8 == 0x50C8 || op & 0xF000 == 0x6000 {
            strict[usize::from(op >> 1)] = true;
        }
    }
    [plain, strict]
}

impl Fd1094 {
    /// `None` si la clé n'a pas la bonne taille.
    pub fn new(key: Vec<u8>) -> Option<Self> {
        (key.len() == KEY_LEN).then(|| Self {
            key,
            masked: masked_tables(),
            state: Fd1094State::default(),
            armed: None,
        })
    }

    /// État qui sert au déchiffrement : celui des interruptions est donné par la clé.
    pub fn effective_state(&self) -> u8 {
        if self.state.irq_mode {
            self.key[0]
        } else {
            self.state.selected
        }
    }

    /// Instruction lue à l'adresse `addr` du 68000.
    pub fn decrypt(&self, addr: u32, val: u16) -> u16 {
        let (out, table) = decrypt_word(
            (addr & 0x00FF_FFFF) >> 1,
            val,
            &self.key,
            self.effective_state(),
            addr < 8,
        );
        if self.masked[usize::from(table)][usize::from(out >> 1)] {
            0xFFFF
        } else {
            out
        }
    }

    /// Commande de changement d'état (mot haut de la valeur comparée).
    pub fn change(&mut self, code: u16) {
        let low = code as u8;
        match code & 0x0300 {
            0x0000 => self.state.selected = low,
            0x0100 => {
                self.state = Fd1094State {
                    selected: low,
                    irq_mode: false,
                }
            }
            0x0200 => self.state.irq_mode = true,
            _ => self.state.irq_mode = false,
        }
    }

    /// Entre deux instructions : `ir` va s'exécuter, `irc` est le mot suivant et `pc` l'adresse
    /// du prochain mot à précharger.
    pub fn instruction(&mut self, ir: u16, irc: u16, pc: u32) {
        if ir == RTE {
            // avant les préchargements de l'adresse de retour
            self.state.irq_mode = false;
        }
        self.armed = (ir == CMPI_L_D0).then_some((pc & 0x00FF_FFFE, irc));
    }

    /// Après chaque préchargement : le changement prend effet dès que la valeur est complète.
    pub fn fetched(&mut self, addr: u32, word: u16) {
        if let Some((at, high)) = self.armed {
            if at == addr {
                self.armed = None;
                if word == 0xFFFF {
                    self.change(high);
                }
            }
        }
    }

    pub fn interrupt(&mut self) {
        self.armed = None;
        self.state.irq_mode = true;
    }

    pub fn reset(&mut self) {
        self.armed = None;
        self.state = Fd1094State::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> Vec<u8> {
        (0..KEY_LEN)
            .map(|i| (i * 37 + i / 256 + 11) as u8)
            .collect()
    }

    /// Une erreur de recopie dans les échanges de bits casserait la réversibilité.
    #[test]
    fn the_cipher_is_a_permutation_before_masking() {
        let key = key();
        for (address, state) in [(0, 0), (1, 0x5A), (0x1235, 0xFF), (0x2FFF, 0x81)] {
            let mut seen = vec![false; 0x1_0000];
            for val in 0..=u16::MAX {
                let (out, _) = decrypt_word(address, val, &key, state, address < 4);
                assert!(!seen[usize::from(out)], "{address:#X} {state:#X} {val:#X}");
                seen[usize::from(out)] = true;
            }
        }
    }

    #[test]
    fn the_state_changes_the_result() {
        let mut chip = Fd1094::new(key()).unwrap();
        let words = |c: &Fd1094| {
            (0..64u32)
                .map(|i| c.decrypt(0x400 + 2 * i, 0xE234))
                .collect::<Vec<_>>()
        };
        let before = words(&chip);
        chip.change(0x0055);
        assert_ne!(words(&chip), before);
        assert!(Fd1094::new(vec![0; 4]).is_none());
    }

    /// Dans MAME, les mots dont les trois bits de poids fort sont nuls ne dépendent pas de la clé.
    #[test]
    fn low_words_do_not_depend_on_the_key() {
        let key = key();
        for val in [0x0000, 0x1234, 0x1FFF] {
            let (a, _) = decrypt_word(0x200, val, &key, 0, false);
            let (b, _) = decrypt_word(0x9AB, val, &key, 0x5A, false);
            assert_eq!(a, b);
        }
    }

    #[test]
    fn cmpi_l_d0_selects_a_state_once_the_value_is_complete() {
        let mut chip = Fd1094::new(key()).unwrap();
        chip.instruction(CMPI_L_D0, 0x0012, 0x1004);
        chip.fetched(0x1002, 0xFFFF);
        assert_eq!(chip.state.selected, 0, "autre adresse");
        chip.fetched(0x1004, 0xFFFF);
        assert_eq!(chip.state.selected, 0x12);
        chip.instruction(CMPI_L_D0, 0x0034, 0x2004);
        chip.fetched(0x2004, 0x1234);
        assert_eq!(chip.state.selected, 0x12, "comparaison ordinaire");
    }

    #[test]
    fn interrupts_use_the_key_state_until_rte() {
        let mut chip = Fd1094::new(key()).unwrap();
        chip.change(0x0012);
        chip.interrupt();
        assert_eq!(chip.effective_state(), key()[0]);
        chip.instruction(RTE, 0, 0);
        assert_eq!(chip.effective_state(), 0x12);
        chip.change(0x0200);
        assert!(chip.state.irq_mode);
        chip.change(0x0107);
        assert_eq!(
            chip.state,
            Fd1094State {
                selected: 7,
                irq_mode: false
            }
        );
        chip.reset();
        assert_eq!(chip.state, Fd1094State::default());
    }

    #[test]
    fn pc_relative_instructions_are_refused() {
        let [plain, strict] = masked_tables();
        assert!(plain[0x41BA >> 1] && strict[0x41BA >> 1]);
        assert!(!plain[0x6000 >> 1] && strict[0x6000 >> 1]);
        assert!(!strict[0x4E71 >> 1]);
    }
}
