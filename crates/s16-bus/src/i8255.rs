//! PPI Intel 8255 — mode 0, et port A en sortie strobée (mode 1 sortie, ou mode 2).
//!
//! Spécification : docs/spec/01-memory-map-16a.md §PPI 8255.

#[derive(Default)]
pub struct PpiOut {
    pub a: Option<u8>,
    pub b: Option<u8>,
    pub c: u8,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Ppi {
    control: u8,
    latch: [u8; 3],
    obf: bool,
    inte_a: bool,
}

impl Ppi {
    pub fn new() -> Self {
        // 0x9B = mode set, tout en entrée (A in, B in, C haut/bas in)
        Ppi {
            control: 0x9B,
            latch: [0; 3],
            obf: true,
            inte_a: false,
        }
    }

    fn port_c_out(&self) -> u8 {
        if self.strobed_output_a() {
            let mut out = self.latch[2] & 0x07; // b0-b2 latch C
            if self.obf {
                out |= 0x80;
            } // b7 = OBF (vide)
            if self.inte_a && self.obf {
                out |= 0x08;
            } // b3 = INTR
            out
        } else {
            self.latch[2]
        }
    }

    /// Port A en sortie avec poignée de main : mode 2 (b6), ou mode 1 en sortie.
    fn strobed_output_a(&self) -> bool {
        let mode2 = self.control & 0x40 != 0;
        let mode1_out = (self.control & 0x60) == 0x20 && (self.control & 0x10) == 0;
        mode2 || mode1_out
    }

    pub fn write(&mut self, reg: u8, v: u8) -> PpiOut {
        let mut out = PpiOut::default();

        if reg == 3 {
            // Mode set ou BSR selon b7
            if (v & 0x80) != 0 {
                // Mode set : réinitialiser latches et états
                self.control = v;
                self.latch[0] = 0;
                self.latch[1] = 0;
                self.latch[2] = 0;
                self.obf = true;
                self.inte_a = false;
            } else {
                // BSR : bit set/reset sur port C
                let bit = ((v >> 1) & 7) as usize;
                if (v & 1) != 0 {
                    self.latch[2] |= 1 << bit;
                } else {
                    self.latch[2] &= !(1 << bit);
                }
                // En sortie strobée, le bit 6 règle INTE A (INTE1 en mode 2)
                if self.strobed_output_a() && bit == 6 {
                    self.inte_a = (v & 1) != 0;
                }
            }
        } else if reg == 0 {
            // Port A
            self.latch[0] = v;
            if self.strobed_output_a() {
                out.a = Some(v);
                self.obf = false;
            }
        } else if reg == 1 {
            // Port B
            self.latch[1] = v;
            out.b = Some(v);
        } else if reg == 2 {
            // Port C
            self.latch[2] = v;
        }

        out.c = self.port_c_out();
        out
    }

    pub fn read(&self, reg: u8) -> u8 {
        match reg {
            0 => self.latch[0],
            1 => self.latch[1],
            2 => self.port_c_out(),
            _ => 0xFF,
        }
    }

    pub fn pc6_w(&mut self, level: bool) {
        // Seul false (front descendant) agit en sortie strobée
        if !level && self.strobed_output_a() && !self.obf {
            self.obf = true;
        }
    }

    pub fn port_a(&self) -> u8 {
        self.latch[0]
    }

    pub fn port_b(&self) -> u8 {
        self.latch[1]
    }

    pub fn port_c_out_public(&self) -> u8 {
        self.port_c_out()
    }
}

impl Default for Ppi {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode0_port_b_and_c() {
        let mut ppi = Ppi::new();
        // Mode set 0x80 : tout en entrée, latches remis à 0
        ppi.write(3, 0x80);
        assert_eq!(ppi.port_b(), 0);

        // En mode 0, port_c_out == latch C
        let out = ppi.write(2, 0x80);
        assert_eq!(out.c & 0x80, 0x80);
    }

    #[test]
    fn mode1_output_a_strobe() {
        let mut ppi = Ppi::new();
        // Mode 1 sortie A : 0xA0 (A out strobed, B in, C upper mixed)
        let out = ppi.write(3, 0xA0);
        assert_eq!(out.c & 0x80, 0x80); // OBF high (empty)

        // Écrire port A : émet et met OBF=0
        let out = ppi.write(0, 0x42);
        assert_eq!(out.a, Some(0x42));
        assert_eq!(ppi.port_a(), 0x42);
        assert_eq!(out.c & 0x80, 0); // OBF low (data ready)

        // pc6_w(false) : acquittement -> OBF=1
        ppi.pc6_w(false);
        let out = ppi.write(3, 0xA0); // re-read mode to see C output
        assert_eq!(out.c & 0x80, 0x80); // OBF high again
    }

    #[test]
    fn bsr_bit_set_reset() {
        let mut ppi = Ppi::new();
        // BSR : bit 6 := 1 (v=0x0D -> bit=(0x0D>>1)&7=6, set)
        ppi.write(3, 0x0D);
        assert_eq!(ppi.latch[2] & 0x40, 0x40);

        // BSR : bit 6 := 0 (v=0x0C -> bit=6, clear)
        ppi.write(3, 0x0C);
        assert_eq!(ppi.latch[2] & 0x40, 0);
    }

    #[test]
    fn mode1_inte_a_via_bsr() {
        let mut ppi = Ppi::new();
        // Mode 1 sortie A
        ppi.write(3, 0xA0);

        // BSR bit 6 set -> INTE_A = true
        ppi.write(3, 0x0D);
        assert!(ppi.inte_a);

        // Écrire port A : tampon plein, INTR retombe (i8255.cpp write_mode1)
        let out = ppi.write(0, 0xFF);
        assert_eq!(out.c & 0x08, 0);

        // Acquittement -> tampon vide, INTR active (check_interrupt)
        ppi.pc6_w(false);
        assert_eq!(ppi.port_c_out_public() & 0x88, 0x88);
    }

    /// Shinobi programme le PPI en mode 2 (mot de contrôle 0xC0).
    #[test]
    fn mode2_handshake_drives_obf() {
        let mut ppi = Ppi::new();
        ppi.write(3, 0xC0);
        ppi.write(2, 0x07);
        assert_eq!(ppi.port_c_out_public(), 0x87);
        let out = ppi.write(0, 0x9A);
        assert_eq!((out.a, out.c), (Some(0x9A), 0x07)); // /OBF bas : NMI du Z80
        ppi.pc6_w(false);
        assert_eq!(ppi.port_c_out_public(), 0x87);
    }
}
