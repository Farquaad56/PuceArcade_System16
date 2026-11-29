// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! E/S 68000 System 16B (région 7) et effets du mapper : méthodes de `Bus16B` (T702).
//! Port de segas16b.cpp `standard_io_r` / `standard_io_w`.
//! spec: docs/spec/04-system16b.md §E/S 16B

use crate::mainbus::{BusEffect, MainBus};
use crate::map16b::Bus16B;
use crate::mapper5195::MapperEffect;

impl Bus16B {
    /// Lecture E/S. `offset` = décalage en MOTS dans la région.
    pub(crate) fn io_read(&self, offset: u32) -> u16 {
        let o = offset & 0x1FFF;
        if let Some(word) = self.special.read_16b(o, &self.inputs) {
            return word;
        }
        let byte = match o & 0x1800 {
            // Ports : SERVICE, P1, UNUSED, P2
            0x0800 => match o & 3 {
                0 => self.inputs.service,
                1 => self.inputs.p1,
                3 => self.inputs.p2,
                _ => self.special.inputs.unused,
            },
            // ordre inverse du 16A
            0x1000 if o & 1 == 1 => self.dips.dsw1,
            0x1000 => self.dips.dsw2,
            _ => return 0xFFFF,
        };
        0xFF00 | u16::from(byte)
    }

    /// Écriture E/S : retournement (bit 6) et affichage (bit 5) par l'octet bas.
    pub(crate) fn io_write(&mut self, offset: u32, lds: bool, data: u16) -> BusEffect {
        if lds && offset & 0x1800 == 0 {
            self.ctl.flip = data & 0x40 != 0;
            self.ctl.display = data & 0x20 != 0;
        }
        BusEffect::None
    }

    /// Écriture d'un registre du mapper par le microcontrôleur.
    pub fn mcu_write(&mut self, reg: u8, data: u8) -> BusEffect {
        self.mapper_write(reg, data)
    }

    /// Écrit un registre du mapper et exécute les transferts de mots qu'il demande.
    pub(crate) fn mapper_write(&mut self, reg: u8, data: u8) -> BusEffect {
        match self.mapper.reg_write(reg, data) {
            MapperEffect::None => BusEffect::None,
            MapperEffect::CpuReset(held) => BusEffect::CpuReset(held),
            MapperEffect::ToSound(v) => BusEffect::SoundCmd(v),
            MapperEffect::Irq(level) => BusEffect::IrqRequest(level),
            // Un seul niveau de récursion : le transfert qui viserait de nouveau le registre 5
            // est ignoré (les autres effets sont rendus à l'hôte).
            MapperEffect::WriteWord { addr, data } => self.write_word_once(addr, data),
            MapperEffect::ReadWord { addr } => {
                let word = self.read16(addr);
                self.mapper.latch_read_result(word);
                BusEffect::None
            }
        }
    }

    fn write_word_once(&mut self, addr: u32, data: u16) -> BusEffect {
        if self.is_transfer_register(addr) {
            return BusEffect::None;
        }
        self.write16(addr, true, true, data)
    }
}

#[cfg(test)]
mod tests {
    use crate::mainbus::{BusEffect, MainBus};
    use crate::map16b::tests::{bus, place};
    use crate::map16b::{Bus16B, RomBoard16B};

    fn io_bus() -> Bus16B {
        let mut b = bus(RomBoard16B::B5358);
        place(&mut b, 7, 0, 0xC4);
        b
    }

    #[test]
    fn ports_and_dip_switches() {
        let mut b = io_bus();
        b.inputs.service = 0xFE;
        b.inputs.p1 = 0x5A;
        b.inputs.p2 = 0xA5;
        b.dips.dsw1 = 0x11;
        b.dips.dsw2 = 0x22;
        assert_eq!(b.read16(0xC4_1000), 0xFFFE);
        assert_eq!(b.read16(0xC4_1002), 0xFF5A);
        assert_eq!(b.read16(0xC4_1006), 0xFFA5);
        assert_eq!(b.read16(0xC4_2000), 0xFF22);
        assert_eq!(b.read16(0xC4_2002), 0xFF11);
        assert_eq!(b.read16(0xC4_3000), 0xFFFF);
        assert_eq!(b.peek_word(0xC4_1002), None);
    }

    #[test]
    fn display_and_flip() {
        let mut b = io_bus();
        b.write16(0xC4_0000, false, true, 0x20);
        assert!(b.ctl.display && !b.ctl.flip);
        b.write16(0xC4_0000, false, true, 0x40);
        assert!(!b.ctl.display && b.ctl.flip);
        b.write16(0xC4_0000, true, false, 0x2000);
        assert!(!b.ctl.display, "octet haut seul : ignoré");
    }

    #[test]
    fn mapper_effects_reach_the_host() {
        let mut b = io_bus();
        let reg = |r: u32| 0xFE_0001 + 2 * r;
        assert_eq!(
            b.write16(reg(3), false, true, 0x55),
            BusEffect::SoundCmd(0x55)
        );
        assert_eq!(b.write16(reg(2), false, true, 3), BusEffect::CpuReset(true));
        assert_eq!(
            b.write16(reg(4), false, true, 0x0B),
            BusEffect::IrqRequest(4)
        );
    }

    #[test]
    fn mapper_word_transfers_go_through_the_bus() {
        let mut b = io_bus();
        place(&mut b, 6, 0, 0x84);
        let set = |b: &mut Bus16B, r: u32, v: u16| b.write16(0xFE_0001 + 2 * r, false, true, v);
        // écrit 0xBEEF en 0x840002
        for (r, v) in [(0, 0xBE), (1, 0xEF), (0x0A, 0x42), (0x0B, 0), (0x0C, 1)] {
            set(&mut b, r, v);
        }
        set(&mut b, 5, 1);
        assert_eq!(b.video.paletteram[1], 0xBEEF);
        // relit ce mot dans les latches 0 et 1
        for (r, v) in [(0, 0), (1, 0), (7, 0x42), (8, 0), (9, 1), (5, 2)] {
            set(&mut b, r, v);
        }
        assert_eq!((b.mapper.regs[0], b.mapper.regs[1]), (0xBE, 0xEF));
    }

    /// Un transfert qui vise le registre 5 lui-même ne boucle pas.
    #[test]
    fn a_transfer_cannot_restart_itself() {
        let mut b = io_bus();
        let set = |b: &mut Bus16B, r: u32, v: u16| b.write16(0xFE_0001 + 2 * r, false, true, v);
        // adresse 0xFE000A = registre 5
        for (r, v) in [(1, 1), (0x0A, 0x7F), (0x0B, 0), (0x0C, 5), (5, 1)] {
            set(&mut b, r, v);
        }
        assert_eq!(b.mapper.regs[5], 1);
    }
}
