//! E/S 68000 System 16A — plage C40000 (PPI, ports, DSW).
//! Voir docs/spec/01-memory-map-16a.md §E/S et §Effets.

use crate::i8255::Ppi;
use crate::mainbus::BusEffect;
use s16_common::{Dips, InputState};
use s16_gfx::mem::VideoCtl;

/// Bus E/S System 16A (plage C40000 uniquement).
pub struct Io16a {
    pub ppi: Ppi,
    pub inputs: InputState,
    pub dips: Dips,
    pub ctl: VideoCtl,
}

impl Io16a {
    /// Crée un bus E/S avec PPI et contrôles vidéo par défaut.
    pub fn new() -> Self {
        Self {
            ppi: Ppi::new(),
            inputs: InputState::default(),
            dips: Dips {
                dsw1: 0xFF,
                dsw2: 0xFC,
            },
            ctl: VideoCtl::new(),
        }
    }

    /// Lecture E/S : décode l'offset et retourne la valeur.
    pub fn read(&mut self, addr: u32) -> u16 {
        let offset = ((addr & !0x39C000) - 0xC40000) >> 1;
        let selection = offset & 0x1800;

        match selection {
            // PPI : lecture registre (o & 3), octet BAS seulement
            0x0000 => {
                let reg = (offset & 3) as u8;
                let val = self.ppi.read(reg);
                (val as u16) | 0xFF00
            }
            // Ports : SERVICE, P1, UNUSED, P2
            0x0800 => {
                let port = (offset & 3) as usize;
                match port {
                    0 => (self.inputs.service as u16) | 0xFF00,
                    1 => (self.inputs.p1 as u16) | 0xFF00,
                    2 => 0xFFFF, // UNUSED
                    _ => (self.inputs.p2 as u16) | 0xFF00,
                }
            }
            // DSW : DSW1 ou DSW2 selon o & 1
            0x1000 => {
                if (offset & 1) == 0 {
                    (self.dips.dsw1 as u16) | 0xFF00
                } else {
                    (self.dips.dsw2 as u16) | 0xFF00
                }
            }
            // Autres : lecture non mappée
            _ => 0xFFFF,
        }
    }

    /// Écriture E/S : PPI uniquement (offset 0x0000).
    pub fn write(&mut self, addr: u32, data: u8) -> BusEffect {
        let offset = ((addr & !0x39C000) - 0xC40000) >> 1;
        let selection = offset & 0x1800;

        if selection == 0x0000 {
            // PPI : registre o & 3, octet BAS seulement (LDS)
            let reg = (offset & 3) as u8;
            self.ppi.write(reg, data);

            // Effets vidéo immédiats après chaque écriture PPI
            let port_b = self.ppi.port_b();
            let port_c = self.ppi.port_c_out_public();

            self.ctl.flip = (port_b & 0x80) != 0;
            self.ctl.display = (port_b & 0x10) != 0;
            self.ctl.colscroll = (port_c & 0x04) == 0;
            self.ctl.rowscroll = (port_c & 0x02) == 0;

            BusEffect::PpiWrite { reg, data }
        } else {
            // Autres écritures : ignorées
            BusEffect::None
        }
    }
}

impl Default for Io16a {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_ports_service_p1_unused_p2() {
        let mut io = Io16a::new();
        io.inputs.service = 0x0F;
        io.inputs.p1 = 0xAA;
        io.inputs.p2 = 0x55;

        // SERVICE (offset & 3 == 0)
        assert_eq!(io.read(0xC41000), 0xFF0F);
        // P1 (offset & 3 == 1)
        assert_eq!(io.read(0xC41002), 0xFFAA);
        // UNUSED (offset & 3 == 2)
        assert_eq!(io.read(0xC41004), 0xFFFF);
        // P2 (offset & 3 == 3)
        assert_eq!(io.read(0xC41006), 0xFF55);
    }

    #[test]
    fn read_dsw() {
        let mut io = Io16a::new();
        io.dips.dsw1 = 0xFF;
        io.dips.dsw2 = 0xFC;

        // DSW1 (offset & 1 == 0)
        assert_eq!(io.read(0xC42000), 0xFFFF);
        // DSW2 (offset & 1 == 1)
        assert_eq!(io.read(0xC42002), 0xFFFC);
    }

    #[test]
    fn read_ppi_returns_byte_with_high_ff() {
        let mut io = Io16a::new();
        // PPI mode set (registre 3)
        io.write(0xC40006, 0x80);
        // Lecture registre 0 : devrait retourner latch A avec octet haut à FF
        assert_eq!(io.read(0xC40000), 0xFF00);
    }

    #[test]
    fn write_ppi_mode_set() {
        let mut io = Io16a::new();
        // Mode set : registre 3, valeur 0x80 (tout en entrée)
        let effect = io.write(0xC40006, 0x80);
        assert_eq!(effect, BusEffect::PpiWrite { reg: 3, data: 0x80 });
    }

    #[test]
    fn write_ppi_port_b_updates_video_ctl() {
        let mut io = Io16a::new();
        // Mode set d'abord
        io.write(0xC40006, 0x80);

        // Port B : b7=flip, b4=display
        io.write(0xC40002, 0x90); // flip=true, display=true
        assert!(io.ctl.flip);
        assert!(io.ctl.display);

        io.write(0xC40002, 0x10); // flip=false, display=true
        assert!(!io.ctl.flip);
        assert!(io.ctl.display);

        io.write(0xC40002, 0x80); // flip=true, display=false
        assert!(io.ctl.flip);
        assert!(!io.ctl.display);
    }

    #[test]
    fn write_ppi_port_c_updates_scroll_ctl() {
        let mut io = Io16a::new();
        io.write(0xC40006, 0x80); // mode set

        // Port C : b2=colscroll (active low), b1=rowscroll (active low)
        io.write(0xC40004, 0x06); // colscroll=false, rowscroll=false
        assert!(!io.ctl.colscroll);
        assert!(!io.ctl.rowscroll);

        io.write(0xC40004, 0x02); // colscroll=true (b2=0), rowscroll=false
        assert!(io.ctl.colscroll);
        assert!(!io.ctl.rowscroll);

        io.write(0xC40004, 0x04); // colscroll=false, rowscroll=true (b1=0)
        assert!(!io.ctl.colscroll);
        assert!(io.ctl.rowscroll);

        io.write(0xC40004, 0x00); // both true
        assert!(io.ctl.colscroll);
        assert!(io.ctl.rowscroll);
    }

    #[test]
    fn unmapped_io_read_returns_ffff() {
        let mut io = Io16a::new();
        // Adresse hors des plages E/S mappées
        assert_eq!(io.read(0xC43000), 0xFFFF);
    }

    #[test]
    fn unmapped_io_write_returns_none() {
        let mut io = Io16a::new();
        let effect = io.write(0xC43000, 0x42);
        assert_eq!(effect, BusEffect::None);
    }

    #[test]
    fn ppi_write_returns_effect_with_reg_and_data() {
        let mut io = Io16a::new();
        io.write(0xC40006, 0x80); // mode set

        // Écriture port A (registre 0)
        let effect = io.write(0xC40000, 0xAB);
        assert_eq!(effect, BusEffect::PpiWrite { reg: 0, data: 0xAB });

        // Écriture port B (registre 1)
        let effect = io.write(0xC40002, 0xCD);
        assert_eq!(effect, BusEffect::PpiWrite { reg: 1, data: 0xCD });

        // Écriture port C (registre 2)
        let effect = io.write(0xC40004, 0xEF);
        assert_eq!(effect, BusEffect::PpiWrite { reg: 2, data: 0xEF });
    }
}
