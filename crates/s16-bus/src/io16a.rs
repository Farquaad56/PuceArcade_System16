//! E/S 68000 System 16A, plage C40000 (PPI, ports, DSW) : méthodes de `Bus16A`.
//! Voir docs/spec/01-memory-map-16a.md §E/S et §Effets.

use crate::mainbus::BusEffect;
use crate::map16a::Bus16A;

impl Bus16A {
    /// Lecture E/S. `offset` = décalage en OCTETS depuis 0xC40000, miroirs retirés.
    pub(crate) fn io_read(&self, offset: u32) -> u16 {
        let o = offset >> 1;
        if let Some(word) = self.special.read_16a(o, self.ppi.port_b(), &self.inputs) {
            return word;
        }
        let byte = match o & 0x1800 {
            // PPI : registre o & 3
            0x0000 => self.ppi.read((o & 3) as u8),
            // Ports : SERVICE, P1, UNUSED, P2
            0x0800 => match o & 3 {
                0 => self.inputs.service,
                1 => self.inputs.p1,
                3 => self.inputs.p2,
                _ => self.special.inputs.unused,
            },
            // DSW1 ou DSW2 selon o & 1
            0x1000 if o & 1 == 0 => self.dips.dsw1,
            0x1000 => self.dips.dsw2,
            _ => 0xFF,
        };
        0xFF00 | u16::from(byte)
    }

    /// Écriture E/S : seul le PPI est écrit, par l'octet BAS (LDS).
    pub(crate) fn io_write(&mut self, offset: u32, lds: bool, data: u8) -> BusEffect {
        let o = offset >> 1;
        if !lds || o & 0x1800 != 0 {
            return BusEffect::None;
        }
        let reg = (o & 3) as u8;
        self.ppi.write(reg, data);

        // Effets vidéo immédiats après chaque écriture PPI.
        let port_b = self.ppi.port_b();
        let port_c = self.ppi.port_c_out_public();
        self.ctl.flip = port_b & 0x80 != 0;
        self.ctl.display = port_b & 0x10 != 0;
        self.ctl.colscroll = port_c & 0x04 == 0;
        self.ctl.rowscroll = port_c & 0x02 == 0;

        BusEffect::PpiWrite { reg, data }
    }
}

#[cfg(test)]
mod tests {
    use crate::mainbus::{BusEffect, MainBus};
    use crate::map16a::Bus16A;

    fn bus() -> Bus16A {
        Bus16A::new(0x40000)
    }

    #[test]
    fn read_ports_service_p1_unused_p2() {
        let mut io = bus();
        io.inputs.service = 0x0F;
        io.inputs.p1 = 0xAA;
        io.inputs.p2 = 0x55;

        // SERVICE (offset & 3 == 0)
        assert_eq!(io.read16(0xC41000), 0xFF0F);
        // P1 (offset & 3 == 1)
        assert_eq!(io.read16(0xC41002), 0xFFAA);
        // UNUSED (offset & 3 == 2)
        assert_eq!(io.read16(0xC41004), 0xFFFF);
        // P2 (offset & 3 == 3)
        assert_eq!(io.read16(0xC41006), 0xFF55);
    }

    #[test]
    fn read_dsw() {
        let mut io = bus();
        io.dips.dsw1 = 0xFF;
        io.dips.dsw2 = 0xFC;

        // DSW1 (offset & 1 == 0)
        assert_eq!(io.read16(0xC42000), 0xFFFF);
        // DSW2 (offset & 1 == 1)
        assert_eq!(io.read16(0xC42002), 0xFFFC);
    }

    #[test]
    fn read_ppi_returns_byte_with_high_ff() {
        let mut io = bus();
        // PPI mode set (registre 3)
        io.write16(0xC40006, true, true, 0x80);
        // Lecture registre 0 : devrait retourner latch A avec octet haut à FF
        assert_eq!(io.read16(0xC40000), 0xFF00);
    }

    #[test]
    fn write_ppi_mode_set() {
        let mut io = bus();
        // Mode set : registre 3, valeur 0x80 (tout en entrée)
        let effect = io.write16(0xC40006, true, true, 0x80);
        assert_eq!(effect, BusEffect::PpiWrite { reg: 3, data: 0x80 });
    }

    #[test]
    fn write_ppi_port_b_updates_video_ctl() {
        let mut io = bus();
        // Mode set d'abord
        io.write16(0xC40006, true, true, 0x80);

        // Port B : b7=flip, b4=display
        io.write16(0xC40002, true, true, 0x90); // flip=true, display=true
        assert!(io.ctl.flip);
        assert!(io.ctl.display);

        io.write16(0xC40002, true, true, 0x10); // flip=false, display=true
        assert!(!io.ctl.flip);
        assert!(io.ctl.display);

        io.write16(0xC40002, true, true, 0x80); // flip=true, display=false
        assert!(io.ctl.flip);
        assert!(!io.ctl.display);
    }

    #[test]
    fn write_ppi_port_c_updates_scroll_ctl() {
        let mut io = bus();
        io.write16(0xC40006, true, true, 0x80); // mode set

        // Port C : b2=colscroll (active low), b1=rowscroll (active low)
        io.write16(0xC40004, true, true, 0x06); // colscroll=false, rowscroll=false
        assert!(!io.ctl.colscroll);
        assert!(!io.ctl.rowscroll);

        io.write16(0xC40004, true, true, 0x02); // colscroll=true (b2=0), rowscroll=false
        assert!(io.ctl.colscroll);
        assert!(!io.ctl.rowscroll);

        io.write16(0xC40004, true, true, 0x04); // colscroll=false, rowscroll=true (b1=0)
        assert!(!io.ctl.colscroll);
        assert!(io.ctl.rowscroll);

        io.write16(0xC40004, true, true, 0x00); // both true
        assert!(io.ctl.colscroll);
        assert!(io.ctl.rowscroll);
    }

    #[test]
    fn unmapped_io_read_returns_ffff() {
        let mut io = bus();
        // Adresse hors des plages E/S mappées
        assert_eq!(io.read16(0xC43000), 0xFFFF);
    }

    #[test]
    fn unmapped_io_write_returns_none() {
        let mut io = bus();
        let effect = io.write16(0xC43000, true, true, 0x42);
        assert_eq!(effect, BusEffect::None);
    }

    #[test]
    fn ppi_write_returns_effect_with_reg_and_data() {
        let mut io = bus();
        io.write16(0xC40006, true, true, 0x80); // mode set

        // Écriture port A (registre 0)
        let effect = io.write16(0xC40000, true, true, 0xAB);
        assert_eq!(effect, BusEffect::PpiWrite { reg: 0, data: 0xAB });

        // Écriture port B (registre 1)
        let effect = io.write16(0xC40002, true, true, 0xCD);
        assert_eq!(effect, BusEffect::PpiWrite { reg: 1, data: 0xCD });

        // Écriture port C (registre 2)
        let effect = io.write16(0xC40004, true, true, 0xEF);
        assert_eq!(effect, BusEffect::PpiWrite { reg: 2, data: 0xEF });
    }

    #[test]
    fn byte_write_without_lds_is_ignored() {
        let mut io = bus();
        let effect = io.write16(0xC40006, true, false, 0x8000);
        assert_eq!(effect, BusEffect::None);
    }
}
