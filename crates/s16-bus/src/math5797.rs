// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Puces de calcul de la carte ROM 171-5797 : un multiplicateur 315-5248 (segaic16_m.cpp) et
//! deux comparateurs 315-5250. Adresses : segas16b.cpp `rom_5797_bank_math_r` / `_w`.

use serde::{Deserialize, Serialize};

use crate::compare5250::Compare5250;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Math5797 {
    /// Les deux opérandes du multiplicateur.
    pub operands: [u16; 2],
    /// Comparateurs des régions 1 et 2.
    pub compare: [Compare5250; 2],
}

impl Math5797 {
    /// Registres 0 et 1 : opérandes ; 2 et 3 : produit signé (poids fort puis faible).
    pub fn multiplier_read(&self, reg: u32) -> u16 {
        let [a, b] = self.operands.map(|v| i32::from(v as i16));
        let product = (a * b) as u32;
        match reg & 3 {
            0 => self.operands[0],
            1 => self.operands[1],
            2 => (product >> 16) as u16,
            _ => product as u16,
        }
    }

    /// Seul le bit de poids faible de l'adresse compte en écriture.
    pub fn multiplier_write(&mut self, reg: u32, uds: bool, lds: bool, data: u16) {
        let mask = if uds { 0xFF00 } else { 0 } | if lds { 0x00FF } else { 0 };
        let word = &mut self.operands[(reg & 1) as usize];
        *word = (*word & !mask) | (data & mask);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_product_in_two_words() {
        let mut m = Math5797::default();
        m.multiplier_write(0, true, true, 0x1234);
        m.multiplier_write(1, true, true, 0xFFFE); // -2
        let product = (i32::from(m.multiplier_read(2)) << 16) | i32::from(m.multiplier_read(3));
        assert_eq!(product, 0x1234 * -2);
        assert_eq!(
            (m.multiplier_read(0), m.multiplier_read(5)),
            (0x1234, 0xFFFE)
        );
    }

    #[test]
    fn byte_writes_and_mirrored_operands() {
        let mut m = Math5797::default();
        m.multiplier_write(0, true, true, 0xABCD);
        m.multiplier_write(0, false, true, 0x0011);
        m.multiplier_write(3, true, true, 0x7777);
        assert_eq!(m.operands, [0xAB11, 0x7777]);
    }
}
