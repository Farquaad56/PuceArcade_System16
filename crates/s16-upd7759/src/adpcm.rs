// license:BSD-3-Clause
// copyright-holders:Juergen Buchmueller, Mike Balfour, Howie Cohen, Olivier Galibert, Aaron Giles
//! Décodage ADPCM du uPD7759 (T707) — port de upd7759.cpp `update_adpcm`.

use serde::{Deserialize, Serialize};

const UPD775X_STEP: [[i16; 16]; 16] = [
    [0, 0, 1, 2, 3, 5, 7, 10, 0, 0, -1, -2, -3, -5, -7, -10],
    [0, 1, 2, 3, 4, 6, 8, 13, 0, -1, -2, -3, -4, -6, -8, -13],
    [0, 1, 2, 4, 5, 7, 10, 15, 0, -1, -2, -4, -5, -7, -10, -15],
    [0, 1, 3, 4, 6, 9, 13, 19, 0, -1, -3, -4, -6, -9, -13, -19],
    [0, 2, 3, 5, 8, 11, 15, 23, 0, -2, -3, -5, -8, -11, -15, -23],
    [
        0, 2, 4, 7, 10, 14, 19, 29, 0, -2, -4, -7, -10, -14, -19, -29,
    ],
    [
        0, 3, 5, 8, 12, 16, 22, 33, 0, -3, -5, -8, -12, -16, -22, -33,
    ],
    [
        1, 4, 7, 10, 15, 20, 29, 43, -1, -4, -7, -10, -15, -20, -29, -43,
    ],
    [
        1, 4, 8, 13, 18, 25, 35, 53, -1, -4, -8, -13, -18, -25, -35, -53,
    ],
    [
        1, 6, 10, 16, 22, 31, 43, 64, -1, -6, -10, -16, -22, -31, -43, -64,
    ],
    [
        2, 7, 12, 19, 27, 37, 51, 76, -2, -7, -12, -19, -27, -37, -51, -76,
    ],
    [
        2, 9, 16, 24, 34, 46, 64, 96, -2, -9, -16, -24, -34, -46, -64, -96,
    ],
    [
        3, 11, 19, 29, 41, 57, 79, 117, -3, -11, -19, -29, -41, -57, -79, -117,
    ],
    [
        4, 13, 24, 36, 50, 69, 96, 143, -4, -13, -24, -36, -50, -69, -96, -143,
    ],
    [
        4, 16, 29, 44, 62, 85, 118, 175, -4, -16, -29, -44, -62, -85, -118, -175,
    ],
    [
        6, 20, 36, 54, 76, 104, 144, 214, -6, -20, -36, -54, -76, -104, -144, -214,
    ],
];

const UPD775X_STATE_TABLE: [i8; 16] = [-1, -1, 0, 0, 1, 2, 2, 3, -1, -1, 0, 0, 1, 2, 2, 3];

/// Échantillon courant et indice d'état.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adpcm {
    pub state: u8,
    pub sample: i16,
}

impl Adpcm {
    /// Ajoute le quartet `data` (4 bits de poids faible).
    pub fn update(&mut self, data: u8) {
        let data = usize::from(data & 0x0F);
        let step = UPD775X_STEP[usize::from(self.state & 0x0F)][data];
        self.sample = self.sample.wrapping_add(step);
        self.state = (self.state as i8 + UPD775X_STATE_TABLE[data]).clamp(0, 15) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_sevens_from_reset() {
        let mut a = Adpcm::default();
        a.update(7);
        assert_eq!((a.sample, a.state), (10, 3));
        a.update(7);
        assert_eq!((a.sample, a.state), (29, 6));
    }

    #[test]
    fn state_stays_in_range() {
        let mut a = Adpcm::default();
        a.update(0);
        assert_eq!(a.state, 0);
        for _ in 0..20 {
            a.update(15);
            assert!(a.state <= 15);
        }
        assert_eq!(a.state, 15);
    }

    #[test]
    fn table_corners() {
        assert_eq!(UPD775X_STEP[15][7], 214);
        assert_eq!(UPD775X_STEP[15][15], -214);
        assert_eq!(UPD775X_STEP[7][8], -1);
    }
}
