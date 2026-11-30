// license:BSD-3-Clause
// copyright-holders:David Haywood
//! DMA : 68000 vers VRAM / CRAM / VSRAM, remplissage et copie.

use serde::{Deserialize, Serialize};

use crate::Vdp;

/// Destination d'un transfert venant du 68000.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DmaTarget {
    Vram,
    Cram,
    Vsram,
}

/// Transfert demandé au bus : lire `words()` mots puis appeler `dma_apply`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dma68k {
    pub source: u32,
    /// Longueur en octets (jamais nulle).
    pub length: u16,
    pub target: DmaTarget,
}

impl Dma68k {
    pub fn words(&self) -> u16 {
        self.length >> 1
    }

    /// Adresse du mot `i`, avec le retour en début de RAM après 0xFFFFFF.
    pub fn address(&self, i: u16) -> u32 {
        let linear = self.source + 2 * u32::from(i);
        if linear <= 0xFF_FFFF {
            return linear;
        }
        let base = match self.target {
            DmaTarget::Vram => 0xE0_0000,
            DmaTarget::Cram | DmaTarget::Vsram => 0xFE_0000,
        };
        base + (linear - 0x100_0000)
    }

    /// Arrêt du 68000 : seulement pour la VRAM (`spin_until_time`).
    pub fn stall_ns(&self) -> u64 {
        match self.target {
            DmaTarget::Vram => u64::from(self.length) * 1000 / 3500,
            DmaTarget::Cram | DmaTarget::Vsram => 0,
        }
    }
}

impl Vdp {
    fn length_registers(&self) -> u16 {
        u16::from_le_bytes([self.regs[0x13], self.regs[0x14]])
    }

    /// `handle_dma_bits`, appelé seulement si le bit DMA du code est levé.
    pub(crate) fn handle_dma_bits(&mut self) -> Option<Dma68k> {
        let enabled = self.regs[1] & 0x10 != 0;
        let write_code = matches!(self.code & 0x0F, 0x01 | 0x03 | 0x05);
        match self.regs[0x17] >> 6 {
            0 | 1 if enabled => self.request_68k(),
            2 if enabled && write_code => {
                self.fill_pending = true;
                self.fill_length = self.length_registers();
                None
            }
            3 if enabled && (self.code & 0x10 != 0 || self.code & 0x0F == 0x01) => {
                let source = u16::from_le_bytes([self.regs[0x15], self.regs[0x16]]);
                self.copy(source, self.length_registers());
                None
            }
            _ => None,
        }
    }

    fn request_68k(&self) -> Option<Dma68k> {
        let target = match self.code & 0x0F {
            0x01 => DmaTarget::Vram,
            0x03 => DmaTarget::Cram,
            0x05 => DmaTarget::Vsram,
            _ => return None,
        };
        let source = (u32::from(self.regs[0x15])
            | (u32::from(self.regs[0x16]) << 8)
            | (u32::from(self.regs[0x17] & 0x7F) << 16))
            << 1;
        // la longueur en octets est tronquée à 16 bits ; 0 vaut 0xFFFF
        let length = match self.length_registers().wrapping_shl(1) {
            0 => 0xFFFF,
            n => n,
        };
        Some(Dma68k {
            source,
            length,
            target,
        })
    }

    /// Applique les mots lus par le bus (`insta_68k_to_*_dma`).
    pub fn dma_apply(&mut self, dma: &Dma68k, words: &[u16]) {
        for &word in words.iter().take(usize::from(dma.words())) {
            match dma.target {
                DmaTarget::Vram => self.vram_write(word),
                DmaTarget::Cram => self.cram_write(word),
                DmaTarget::Vsram => {
                    if self.address >= 0x80 {
                        return; // abandon : les registres ne changent pas
                    }
                    self.vsram_write(word);
                }
            }
        }
        let end = dma.address(dma.words());
        self.regs[0x13] = 0;
        self.regs[0x14] = 0;
        self.regs[0x15] = (end >> 1) as u8;
        self.regs[0x16] = (end >> 9) as u8;
        self.regs[0x17] = (end >> 17) as u8;
    }

    /// Remplissage, déclenché par l'écriture de données qui suit la commande.
    pub(crate) fn fill(&mut self, data: u16) {
        self.fill_pending = false;
        // d'abord l'octet bas, à l'adresse courante
        if self.address & 1 != 0 {
            self.vram_w(self.address >> 1, data & 0x00FF, 0x00FF);
        } else {
            self.vram_w(self.address >> 1, data << 8, 0xFF00);
        }
        for _ in 0..=u32::from(self.fill_length) {
            if self.address & 1 != 0 {
                self.vram_w(self.address >> 1, data & 0xFF00, 0xFF00);
            } else {
                self.vram_w(self.address >> 1, data >> 8, 0x00FF);
            }
            self.increment();
        }
        self.regs[0x13] = 0;
        self.regs[0x14] = 0;
    }

    /// Copie VRAM vers VRAM, octet par octet (`insta_vram_copy`).
    fn copy(&mut self, mut source: u16, length: u16) {
        for _ in 0..length {
            let word = self.word(usize::from(source >> 1));
            let byte = if source & 1 != 0 {
                word & 0x00FF
            } else {
                word >> 8
            };
            if self.address & 1 != 0 {
                self.vram_w(self.address >> 1, byte, 0x00FF);
            } else {
                self.vram_w(self.address >> 1, byte << 8, 0xFF00);
            }
            source = source.wrapping_add(1);
            self.increment();
        }
    }
}
