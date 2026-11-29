// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Comparateur 315-5250, port de segaic16_m.cpp `sega_315_5250_compare_timer_device`.
//! La minuterie n'est pas portée : sur la carte 171-5797, ni son horloge ni ses interruptions
//! ne sont raccordées (segas16b.cpp `rom_5797_fragment`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compare5250 {
    /// 0 et 1 : bornes ; 2 : valeur ; 3 : drapeaux ; 4 : historique ; 7 : valeur bornée.
    regs: [u16; 8],
    /// Prochain bit de l'historique.
    bit: u8,
}

impl Compare5250 {
    pub fn read(&self, reg: u32) -> u16 {
        match reg & 15 {
            n @ (0..=4 | 7) => self.regs[n as usize],
            5 => self.regs[1],
            6 => self.regs[2],
            _ => 0xFFFF,
        }
    }

    pub fn write(&mut self, reg: u32, uds: bool, lds: bool, data: u16) {
        let mask = if uds { 0xFF00 } else { 0 } | if lds { 0x00FF } else { 0 };
        let (target, history) = match reg & 15 {
            0 => (0, false),
            1 => (1, false),
            2 => (2, true),
            6 => (2, false),
            4 => {
                self.regs[4] = 0;
                self.bit = 0;
                return;
            }
            _ => return,
        };
        self.regs[target] = (self.regs[target] & !mask) | (data & mask);
        self.execute(history);
    }

    /// Borne la valeur entre les deux limites (nombres signés).
    fn execute(&mut self, update_history: bool) {
        let [a, b, value] = [0, 1, 2].map(|i| self.regs[i] as i16);
        let (min, max) = (a.min(b), a.max(b));
        let flags = if value < min {
            0x8000
        } else if value > max {
            0x4000
        } else {
            0
        };
        self.regs[7] = value.clamp(min, max) as u16;
        self.regs[3] = flags;
        if update_history && self.bit < 16 {
            self.regs[4] |= u16::from(flags == 0) << self.bit;
            self.bit += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chip(bound1: i16, bound2: i16) -> Compare5250 {
        let mut c = Compare5250::default();
        c.write(0, true, true, bound1 as u16);
        c.write(1, true, true, bound2 as u16);
        c
    }

    #[test]
    fn clamps_a_signed_value_between_bounds_in_any_order() {
        let mut c = chip(100, -100);
        for (value, flags, clamped) in [(-200, 0x8000, -100), (200, 0x4000, 100), (-5, 0, -5)] {
            c.write(6, true, true, value as i16 as u16);
            assert_eq!((c.read(3), c.read(7) as i16), (flags, clamped as i16));
        }
        assert_eq!((c.read(5) as i16, c.read(6) as i16), (-100, -5));
        assert_eq!(c.read(8), 0xFFFF);
    }

    #[test]
    fn history_follows_register_2_only() {
        let mut c = chip(0, 10);
        for value in [5, 20, 7] {
            c.write(2, true, true, value);
        }
        c.write(6, true, true, 3);
        assert_eq!(c.read(4), 0b101);
        for _ in 0..40 {
            c.write(2, true, true, 1);
        }
        assert_eq!(c.read(4), 0xFFFD);
        c.write(4, true, true, 0x1234);
        assert_eq!(c.read(4), 0);
    }
}
