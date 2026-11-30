// license:BSD-3-Clause
// copyright-holders:David Haywood
//! Événements de ligne, registre d'état et compteurs HV.

use crate::Vdp;

/// Table `vc_ntsc_224` : lignes 0..=234 telles quelles, puis retour à 0xE5.
fn v_counter(line: u16) -> u8 {
    let line = line % 262;
    if line <= 234 {
        line as u8
    } else {
        (0xE5 + (line - 235)) as u8
    }
}

impl Vdp {
    /// À appeler au début de chaque ligne (0..262).
    pub fn start_line(&mut self, line: u16) {
        self.line = line;
        if line == 0 {
            self.vblank = false;
            self.sprite_collision = false;
        }
        if line == 224 {
            self.vblank = true;
            // jamais acquitté sur System 18 : l'IRQ du VDP n'est pas câblée
            self.irq6_pending = true;
        }
    }

    /// `ctrl_port_r`. `hpos` va de 0 à 480 sur la ligne.
    pub fn read_status(&self, hpos: u16) -> u16 {
        let vblank = self.vblank || self.regs[1] & 0x40 == 0;
        let hblank = hpos > 400 && hpos <= 460;
        0x3600
            | (u16::from(self.irq6_pending) << 7)
            | (u16::from(self.sprite_collision) << 5)
            | (u16::from(vblank) << 3)
            | (u16::from(hblank) << 2)
    }

    /// `megadriv_read_hv_counters`.
    pub fn read_hv(&self, hpos: u16) -> u16 {
        let line = self.line + u16::from(hpos > 460);
        let h = if hpos > 0xF7 { hpos - 0x49 } else { hpos };
        (u16::from(v_counter(line)) << 8) | (h & 0xFF)
    }
}
