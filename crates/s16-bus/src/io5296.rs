// license:BSD-3-Clause
// copyright-holders:hap
//! Circuit d'entrées / sorties Sega 315-5296 - port de ref/mame-sega/315_5296.cpp.
//!
//! PORT-NOTE : pas de fonctions de rappel ; le bus lit `output` et `cnt_bit` quand il en a besoin.

use serde::{Deserialize, Serialize};

/// Registres du 315-5296.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Io5296 {
    /// Dernière valeur écrite sur chacun des ports A à H.
    pub latch: [u8; 8],
    /// Direction : un bit à 1 met le port en sortie.
    pub dir: u8,
    pub cnt: u8,
}

impl Io5296 {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn is_output(&self, port: usize) -> bool {
        self.dir & (1 << (port & 7)) != 0
    }

    pub fn read(&self, offset: u32, inputs: &[u8; 8]) -> u8 {
        match offset & 0x3F {
            port @ 0..=7 => {
                let port = port as usize;
                if self.is_output(port) {
                    self.latch[port]
                } else {
                    inputs[port]
                }
            }
            // signature de protection
            o @ 8..=11 => b"SEGA"[(o - 8) as usize],
            0x0C | 0x0E => self.cnt,
            0x0D | 0x0F => self.dir,
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, offset: u32, data: u8) {
        match offset & 0x3F {
            port @ 0..=7 => self.latch[port as usize] = data,
            0x0E => self.cnt = data,
            0x0F => self.dir = data,
            _ => {}
        }
    }

    /// Niveau des broches du port quand il est en sortie, 0 sinon.
    pub fn output(&self, port: usize) -> u8 {
        if self.is_output(port) {
            self.latch[port & 7]
        } else {
            0
        }
    }

    /// Sortie CNT0 à CNT2.
    pub fn cnt_bit(&self, n: u8) -> bool {
        self.cnt & (1 << (n & 7)) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_and_unused_offsets() {
        let chip = Io5296::default();
        let read = |o| chip.read(o, &[0; 8]);
        assert_eq!([read(8), read(9), read(10), read(11)], *b"SEGA");
        assert_eq!((read(0x48), read(0x10)), (b'S', 0xFF));
    }

    #[test]
    fn direction_chooses_input_or_latch() {
        let mut chip = Io5296::default();
        let inputs = [0x12; 8];
        assert_eq!(chip.read(0, &inputs), 0x12);
        chip.write(7, 0x21);
        assert_eq!(chip.output(7), 0);
        chip.write(0x0F, 0x80);
        assert_eq!((chip.output(7), chip.read(7, &inputs)), (0x21, 0x21));
    }

    #[test]
    fn cnt_register_and_reset() {
        let mut chip = Io5296::default();
        chip.write(0x0F, 0x88);
        chip.write(0x0E, 0x06);
        assert!(chip.cnt_bit(1) && chip.cnt_bit(2) && !chip.cnt_bit(0));
        let read = |o| chip.read(o, &[0; 8]);
        assert_eq!((read(0x0C), read(0x0D), read(0x0F)), (6, 0x88, 0x88));
        chip.reset();
        assert_eq!(chip, Io5296::default());
    }
}
