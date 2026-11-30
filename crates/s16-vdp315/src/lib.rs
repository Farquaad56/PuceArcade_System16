// license:BSD-3-Clause
// copyright-holders:David Haywood
//! VDP Sega 315-5313 (mode 5) de la System 18 - port de ref/mame-video/315_5313.cpp.
//! spec: docs/spec/06-system18.md §VDP
//!
//! PORT-NOTE : ni mode 4 (SMS), ni entrelacement, ni mode 240 lignes ; DMA instantané ;
//! les lectures que MAME remplit avec `machine().rand()` rendent 0xFFFF ; le VDP n'interrompt pas
//! le 68000 (callbacks vides dans segas18.cpp). Le PSG n'est pas émulé (muet sur la carte).

#![forbid(unsafe_code)]

mod color;
mod compose;
mod dma;
mod planes;
mod ports;
mod render;
mod sprites;
mod status;
mod window;

#[cfg(test)]
mod tests_dma;
#[cfg(test)]
mod tests_ports;
#[cfg(test)]
mod tests_status;

pub use dma::{Dma68k, DmaTarget};

use serde::{Deserialize, Serialize};

/// État complet du VDP.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Vdp {
    /// 32 registres.
    pub regs: Vec<u8>,
    /// VRAM : 0x8000 mots.
    pub vram: Vec<u16>,
    /// CRAM : 64 mots, tels qu'écrits.
    pub cram: Vec<u16>,
    /// VSRAM : 64 mots.
    pub vsram: Vec<u16>,
    /// Copie interne de la table des sprites (0x200 mots).
    pub sat: Vec<u16>,
    pub(crate) command_pending: bool,
    pub(crate) command: [u16; 2],
    pub(crate) code: u8,
    pub(crate) address: u16,
    pub(crate) fill_pending: bool,
    pub(crate) fill_length: u16,
    pub(crate) vblank: bool,
    pub(crate) irq6_pending: bool,
    pub(crate) sprite_collision: bool,
    pub(crate) line: u16,
}

impl Default for Vdp {
    fn default() -> Self {
        Self::new()
    }
}

impl Vdp {
    pub fn new() -> Self {
        Self {
            regs: vec![0; 32],
            vram: vec![0; 0x8000],
            cram: vec![0; 64],
            vsram: vec![0; 64],
            sat: vec![0; 0x200],
            command_pending: false,
            command: [0; 2],
            code: 0,
            address: 0,
            fill_pending: false,
            fill_length: 0,
            vblank: false,
            irq6_pending: false,
            sprite_collision: false,
            line: 0,
        }
    }

    /// Reset à la mise sous tension.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Les longueurs des mémoires sont-elles correctes ? (savestates)
    pub fn is_valid(&self) -> bool {
        self.regs.len() == 32
            && self.vram.len() == 0x8000
            && self.cram.len() == 64
            && self.vsram.len() == 64
            && self.sat.len() == 0x200
    }

    /// Mot de VRAM (adresse en mots, repliée).
    pub(crate) fn word(&self, address: usize) -> u16 {
        self.vram[address & 0x7FFF]
    }

    /// Écriture masquée d'un mot de VRAM (`vram_w`).
    pub(crate) fn vram_w(&mut self, address: u16, data: u16, mask: u16) {
        let word = &mut self.vram[usize::from(address) & 0x7FFF];
        *word = (*word & !mask) | (data & mask);
    }

    /// 0 ou 1 : 32 colonnes ; 2 ou 3 : 40 colonnes (`get_hres`).
    pub(crate) fn hres(&self) -> u8 {
        (self.regs[0x0C] >> 7) | ((self.regs[0x0C] & 1) << 1)
    }

    /// Les 64 couleurs de la CRAM en 0x00RRGGBB.
    pub fn colors(&self) -> [u32; 64] {
        color::colors(&self.cram)
    }
}
