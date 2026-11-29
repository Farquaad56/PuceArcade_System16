// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Mapper mémoire Sega 315-5195 (T700) — port de ref/mame-sega/315_5195.cpp.
//! spec: docs/spec/04-system16b.md §Memory mapper 315-5195
//!
//! PORT-NOTE : les écritures vers et depuis le son sont immédiates (MAME les synchronise par un
//! minuteur) et l'« open bus » vaut 0xFF (Q-OPENBUS).

use serde::{Deserialize, Serialize};

/// Masques de taille choisis par les bits 0-1 du registre de taille d'une région.
const REGION_SIZE_MAP: [u32; 4] = [0x00_FFFF, 0x01_FFFF, 0x07_FFFF, 0x1F_FFFF];

/// Fenêtre d'une entrée de région dans l'espace du 68000.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionMap {
    pub start: u32,
    pub end: u32,
    pub mirror: u32,
}

impl RegionMap {
    /// Décalage en octets depuis `start` quand l'adresse tombe dans la fenêtre ou un miroir.
    pub fn matches(&self, addr: u32) -> Option<u32> {
        let a = addr & 0xFF_FFFF & !self.mirror;
        (self.start..=self.end).contains(&a).then(|| a - self.start)
    }
}

/// Effet d'une écriture de registre, à exécuter par le bus ou l'hôte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapperEffect {
    None,
    /// true : le 68000 est tenu en reset ; false : relâché.
    CpuReset(bool),
    /// Octet pour le Z80 (le latch et la demande INT sont déjà à jour).
    ToSound(u8),
    /// Demande d'IRQ de ce niveau.
    Irq(u8),
    WriteWord {
        addr: u32,
        data: u16,
    },
    /// Le mot lu est rendu au mapper par `latch_read_result`.
    ReadWord {
        addr: u32,
    },
}

/// Registres et latches du 315-5195.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mapper {
    pub regs: [u8; 32],
    pub to_sound: u8,
    pub from_sound: u8,
    /// Demande INT vers le Z80 (levée par le registre 3, retirée par `pread`).
    pub sound_irq: bool,
}

impl Mapper {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fenêtre de l'entrée (offset, longueur, miroir) de la région `index` (0 à 7).
    pub fn compute(&self, index: usize, offset: u32, len: u32, mirror: u32) -> RegionMap {
        let size_mask = REGION_SIZE_MAP[usize::from(self.regs[0x10 + 2 * index] & 3)];
        let base = (u32::from(self.regs[0x11 + 2 * index]) << 16) & !size_mask;
        let start = base + (offset & size_mask);
        RegionMap {
            start,
            end: start + (len - 1).min(size_mask),
            mirror: mirror & size_mask,
        }
    }

    /// Écriture du 68000 (`reg` pris modulo 32).
    pub fn reg_write(&mut self, reg: u8, value: u8) -> MapperEffect {
        let reg = usize::from(reg & 0x1F);
        let old = std::mem::replace(&mut self.regs[reg], value);
        match reg {
            0x02 if (old ^ value) & 3 != 0 => MapperEffect::CpuReset(value & 3 == 3),
            0x03 => {
                self.to_sound = value;
                self.sound_irq = true;
                MapperEffect::ToSound(value)
            }
            // logique négative : écrire 0xB demande l'IRQ 4
            0x04 if value & 7 != 7 => MapperEffect::Irq(!value & 7),
            0x05 => self.transfer(value),
            _ => MapperEffect::None,
        }
    }

    /// Registre 5 : 1 = écrire r0:r1 à l'adresse 0A-0C ; 2 = lire à l'adresse 07-09.
    fn transfer(&self, command: u8) -> MapperEffect {
        let address = |first: usize| {
            let [high, mid, low] = [0, 1, 2].map(|i| u32::from(self.regs[first + i]));
            ((high << 17) | (mid << 9) | (low << 1)) & 0xFF_FFFF
        };
        match command {
            1 => MapperEffect::WriteWord {
                addr: address(0x0A),
                data: u16::from_be_bytes([self.regs[0], self.regs[1]]),
            },
            2 => MapperEffect::ReadWord {
                addr: address(0x07),
            },
            _ => MapperEffect::None,
        }
    }

    /// Range le mot demandé par `MapperEffect::ReadWord`.
    pub fn latch_read_result(&mut self, word: u16) {
        [self.regs[0], self.regs[1]] = word.to_be_bytes();
    }

    /// Lecture du 68000 (`reg` pris modulo 32).
    pub fn reg_read(&self, reg: u8) -> u8 {
        match reg & 0x1F {
            r @ (0x00 | 0x01) => self.regs[usize::from(r)],
            // 00 quand le 68000 est arrêté, 0F quand il tourne
            0x02 if self.regs[2] & 3 == 3 => 0x00,
            0x02 => 0x0F,
            0x03 => self.from_sound,
            _ => 0xFF,
        }
    }

    /// Lecture du latch par le Z80 : retire la demande INT.
    pub fn pread(&mut self) -> u8 {
        self.sound_irq = false;
        self.to_sound
    }

    /// Écriture du Z80 vers le 68000.
    pub fn pwrite(&mut self, value: u8) {
        self.from_sound = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_five_in_palette_position() {
        let mut m = Mapper::new();
        m.regs[0x1A] = 0x00;
        m.regs[0x1B] = 0x84;
        let r = m.compute(5, 0, 0x1_0000, 0xFE_0000);
        assert_eq!((r.start, r.end, r.mirror), (0x84_0000, 0x84_FFFF, 0));
        assert_eq!(r.matches(0x84_0002), Some(2));
        assert_eq!(r.matches(0x85_0000), None);
        // bits au-dessus de 23 ignorés
        assert_eq!(r.matches(0xFF84_0004), Some(4));
    }

    #[test]
    fn size_mask_limits_base_offset_length_and_mirror() {
        let mut m = Mapper::new();
        // taille 1 = 128 Ko ; la base 0x85 est ramenée à 0x84
        m.regs[0x1A] = 0x01;
        m.regs[0x1B] = 0x85;
        let text = m.compute(5, 0x1_0000, 0x1000, 0xFE_F000);
        assert_eq!(
            (text.start, text.end, text.mirror),
            (0x85_0000, 0x85_0FFF, 0x00_F000)
        );
        assert_eq!(text.matches(0x85_F002), Some(2));
    }

    #[test]
    fn at_reset_the_rom_region_is_at_zero() {
        let r = Mapper::new().compute(0, 0, 0x2_0000, 0xFE_0000);
        assert_eq!((r.start, r.end), (0, 0xFFFF));
        assert_eq!(r.matches(0x1_0000), None);
    }

    #[test]
    fn irq_register_uses_negative_logic() {
        let mut m = Mapper::new();
        assert_eq!(m.reg_write(4, 0x0B), MapperEffect::Irq(4));
        assert_eq!(m.reg_write(4, 7), MapperEffect::None);
    }

    #[test]
    fn sound_latches_both_ways() {
        let mut m = Mapper::new();
        assert_eq!(m.reg_write(3, 0x42), MapperEffect::ToSound(0x42));
        assert!(m.sound_irq);
        assert_eq!(m.pread(), 0x42);
        assert!(!m.sound_irq);
        m.pwrite(0x99);
        assert_eq!(m.reg_read(3), 0x99);
        assert_eq!(m.reg_read(0x23), 0x99);
    }

    #[test]
    fn halt_bits_and_cpu_reset() {
        let mut m = Mapper::new();
        assert_eq!(m.reg_read(2), 0x0F);
        assert_eq!(m.reg_write(2, 3), MapperEffect::CpuReset(true));
        assert_eq!(m.reg_read(2), 0);
        assert_eq!(m.reg_write(2, 3), MapperEffect::None, "pas de front");
        assert_eq!(m.reg_write(2, 0), MapperEffect::CpuReset(false));
        assert_eq!(m.reg_read(6), 0xFF);
    }

    #[test]
    fn word_transfers() {
        let mut m = Mapper::new();
        for (reg, v) in [(0, 0xBE), (1, 0xEF), (0x0A, 0x42), (0x0B, 0), (0x0C, 0x01)] {
            m.reg_write(reg, v);
        }
        assert_eq!(
            m.reg_write(5, 1),
            MapperEffect::WriteWord {
                addr: 0x84_0002,
                data: 0xBEEF
            }
        );
        for (reg, v) in [(7, 0x63), (8, 0x80), (9, 0x00)] {
            m.reg_write(reg, v);
        }
        assert_eq!(
            m.reg_write(5, 2),
            MapperEffect::ReadWord { addr: 0xC7_0000 }
        );
        m.latch_read_result(0x1234);
        assert_eq!((m.reg_read(0), m.reg_read(1)), (0x12, 0x34));
    }
}
