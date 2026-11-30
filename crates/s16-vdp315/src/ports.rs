// license:BSD-3-Clause
// copyright-holders:David Haywood
//! Ports de contrôle et de données, écritures et lectures des trois mémoires.

use crate::dma::Dma68k;
use crate::Vdp;

impl Vdp {
    /// `ctrl_port_w`. Rend le transfert 68000 à effectuer, s'il y en a un.
    pub fn write_ctrl(&mut self, data: u16) -> Option<Dma68k> {
        self.fill_pending = false;
        if self.command_pending {
            self.command_pending = false;
            self.command[1] = data;
            self.update_code_and_address();
            if self.code & 0x20 != 0 {
                return self.handle_dma_bits();
            }
        } else if data & 0xC000 == 0x8000 {
            self.set_register(usize::from((data >> 8) & 0x1F), data as u8);
            self.code = 0;
            self.address = 0;
        } else {
            self.command_pending = true;
            self.command[0] = data;
            // comme MAME : la seconde partie PRÉCÉDENTE participe encore au décodage
            self.update_code_and_address();
        }
        None
    }

    fn set_register(&mut self, register: usize, value: u8) {
        // hors du mode 5, les registres au-delà de 10 sont ignorés
        if self.regs[1] & 4 == 0 && register > 10 {
            return;
        }
        self.regs[register] = value;
    }

    fn update_code_and_address(&mut self) {
        let [first, second] = self.command;
        self.code = ((first >> 14) | ((second & 0x00F0) >> 2)) as u8;
        self.address = (first & 0x3FFF) | ((second & 3) << 14);
    }

    pub(crate) fn increment(&mut self) {
        self.address = self.address.wrapping_add(u16::from(self.regs[0x0F]));
    }

    /// `data_port_w`.
    pub fn write_data(&mut self, data: u16) {
        self.command_pending = false;
        if self.fill_pending {
            self.fill(data);
            return;
        }
        match self.code & 0x0F {
            0x01 => self.vram_write(data),
            0x03 => self.cram_write(data),
            0x05 => self.vsram_write(data),
            _ => {}
        }
    }

    /// `data_port_r`.
    pub fn read_data(&mut self) -> u16 {
        self.command_pending = false;
        let value = match self.code & 0x0F {
            0x00 => self.word(usize::from(self.address >> 1)),
            0x04 => self.vsram[usize::from((self.address & 0x7E) >> 1)],
            0x08 => self.cram[usize::from((self.address & 0x7E) >> 1)],
            0x05 => return 0,
            _ => return 0xFFFF,
        };
        self.increment();
        value
    }

    /// `vdp_vram_write` : adresse impaire = octets échangés ; copie de la table des sprites.
    pub(crate) fn vram_write(&mut self, data: u16) {
        let wide = self.regs[0x0C] & 1 != 0;
        let mask: u8 = if wide { 0x7E } else { 0x7F };
        let base = u32::from(self.regs[5] & mask) << 9;
        let size: u32 = if wide { 0x400 } else { 0x200 };
        let data = if self.address & 1 != 0 {
            data.swap_bytes()
        } else {
            data
        };
        self.vram_w(self.address >> 1, data, 0xFFFF);
        let address = u32::from(self.address);
        if (base..base + size).contains(&address) {
            self.sat[((address & (size - 1)) >> 1) as usize] = data;
        }
        self.increment();
    }

    pub(crate) fn cram_write(&mut self, data: u16) {
        self.cram[usize::from((self.address & 0x7E) >> 1)] = data;
        self.increment();
    }

    pub(crate) fn vsram_write(&mut self, data: u16) {
        self.vsram[usize::from((self.address & 0x7E) >> 1)] = data;
        self.increment();
    }
}
