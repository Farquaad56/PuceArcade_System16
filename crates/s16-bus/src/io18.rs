// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! E/S et fenêtre du VDP de la System 18 : méthodes de `Bus18`.
//! Port de segas18.cpp `misc_io_r` / `misc_io_w` / `misc_outputs_w` et des ports du VDP.
//! spec: docs/spec/06-system18.md §E/S, §Entrées

use s16_vdp315::Dma68k;

use crate::map18::Bus18;

/// Boutons : `InputState` (b0 = 3, b1 = 1, b2 = 2) vers System 18 (b0 = 1, b1 = 2, b2 = 3).
pub fn buttons_18(p: u8) -> u8 {
    (p & 0xF8) | ((p >> 1) & 1) | (((p >> 2) & 1) << 1) | ((p & 1) << 2)
}

impl Bus18 {
    /// Niveaux présents sur les huit ports du 315-5296.
    fn port_inputs(&self) -> [u8; 8] {
        [
            buttons_18(self.inputs.p1),
            buttons_18(self.inputs.p2),
            0xFF,
            0xFF,
            self.inputs.service,
            self.dips.dsw1,
            self.dips.dsw2,
            0xFF,
        ]
    }

    /// Lecture E/S. `offset` = décalage en MOTS dans la région.
    pub(crate) fn io_read(&self, offset: u32) -> u16 {
        let o = offset & 0x1FFF;
        let byte = match o & 0x1800 {
            0x0000 | 0x0800 => self.io.read(o, &self.port_inputs()),
            0x1000 if o & 1 == 0 => self.inputs.service,
            0x1000 => self.dips.dsw1,
            _ => return 0xFFFF,
        };
        0xFF00 | u16::from(byte)
    }

    /// Écriture E/S : octet bas seulement.
    pub(crate) fn io_write(&mut self, offset: u32, lds: bool, data: u16) {
        if !lds {
            return;
        }
        match offset & 0x1800 {
            0x0000 | 0x0800 => {
                self.io.write(offset & 0x1FFF, data as u8);
                self.apply_outputs();
            }
            0x1000 => self.vdp_mixing = data as u8,
            _ => {}
        }
    }

    /// Recopie les sorties du 315-5296 vers la vidéo.
    pub fn apply_outputs(&mut self) {
        // port D : bit 5 = écran retourné ; CNT1 = affichage
        self.ctl.flip = self.io.output(3) & 0x20 != 0;
        self.ctl.display = self.io.cnt_bit(1);
        // port H : deux groupes de quatre banques de tuiles
        let value = self.io.output(7);
        self.tile_bank = std::array::from_fn(|i| {
            let nibble = if i < 4 { value & 0x0F } else { value >> 4 };
            nibble * 4 + (i % 4) as u8
        });
    }

    /// CNT2 : le VDP participe à l'image.
    pub fn vdp_enabled(&self) -> bool {
        self.io.cnt_bit(2)
    }

    pub(crate) fn vdp_read(&mut self, offset: u32) -> u16 {
        match offset & 0x1E {
            0x00 | 0x02 => self.vdp.read_data(),
            0x04 | 0x06 => self.vdp.read_status(self.vdp_hpos),
            0x08..=0x0E => self.vdp.read_hv(self.vdp_hpos),
            _ => 0xFFFF,
        }
    }

    /// Une écriture d'un seul octet le présente sur les deux moitiés du bus.
    pub(crate) fn vdp_write(&mut self, offset: u32, uds: bool, lds: bool, data: u16) {
        let data = match (uds, lds) {
            (true, false) => (data & 0xFF00) | (data >> 8),
            (false, true) => (data << 8) | (data & 0x00FF),
            _ => data,
        };
        match offset & 0x1E {
            0x00 | 0x02 => self.vdp.write_data(data),
            0x04 | 0x06 => {
                if let Some(dma) = self.vdp.write_ctrl(data) {
                    self.run_dma(&dma);
                }
            }
            // 0x10 à 0x1E : PSG, non émulé
            _ => {}
        }
    }

    /// DMA instantané depuis la ROM, la RAM de travail ou la RAM vidéo.
    fn run_dma(&mut self, dma: &Dma68k) {
        let words: Vec<u16> = (0..dma.words())
            .map(|i| self.peek_word(dma.address(i)).unwrap_or(0xFFFF))
            .collect();
        self.vdp.dma_apply(dma, &words);
        self.dma_stall_ns += dma.stall_ns();
    }
}
