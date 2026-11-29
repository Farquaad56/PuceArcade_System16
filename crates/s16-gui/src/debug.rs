//! `BoardDebug` de la carte System 16 : processeurs, mémoire, pas à pas (T604) ;
//! registres, images et couches dans `debug_video` (T605).

use puce_jamma::debug::{BoardDebug, CpuView, DebugImage};

use crate::board::S16Board;
use crate::debug_video;

/// Garde-fou du pas à pas Z80 : nombre maximal d'instructions 68000.
const Z80_STEP_LIMIT: usize = 1000;

impl S16Board {
    fn view_68k(&self) -> CpuView {
        let s = self.machine.cpu.state();
        let mut registers: Vec<(String, u32)> = (0..8).map(|i| (format!("D{i}"), s.d[i])).collect();
        // A7 = pile active (SSP en mode superviseur, USP sinon)
        let a7 = if s.sr & 0x2000 != 0 { s.ssp } else { s.usp };
        registers.extend((0..7).map(|i| (format!("A{i}"), s.a[i])));
        registers.push(("A7".into(), a7));
        registers.push(("SR".into(), u32::from(s.sr)));
        registers.push(("SSP".into(), s.ssp));
        registers.push(("USP".into(), s.usp));
        // state().pc pointe après les deux mots prélus : l'instruction suivante est à pc - 4
        CpuView {
            name: "68000".into(),
            pc: s.pc.wrapping_sub(4) & 0xFF_FFFF,
            registers,
            address_bits: 24,
        }
    }

    fn view_z80(&self) -> CpuView {
        let r = &self.machine.z80.regs;
        let pair = |h: u8, l: u8| u32::from(h) << 8 | u32::from(l);
        let registers = vec![
            ("AF".into(), pair(r.a, r.f)),
            ("BC".into(), pair(r.b, r.c)),
            ("DE".into(), pair(r.d, r.e)),
            ("HL".into(), pair(r.h, r.l)),
            ("IX".into(), u32::from(r.ix)),
            ("IY".into(), u32::from(r.iy)),
            ("SP".into(), u32::from(r.sp)),
            ("AF'".into(), pair(r.a2, r.f2)),
            ("BC'".into(), pair(r.b2, r.c2)),
            ("DE'".into(), pair(r.d2, r.e2)),
            ("HL'".into(), pair(r.h2, r.l2)),
            ("I".into(), u32::from(r.i)),
            ("R".into(), u32::from(r.r)),
        ];
        CpuView {
            name: "Z80".into(),
            pc: u32::from(r.pc),
            registers,
            address_bits: 16,
        }
    }
}

impl BoardDebug for S16Board {
    fn cpus(&self) -> Vec<CpuView> {
        vec![self.view_68k(), self.view_z80()]
    }

    fn peek(&self, cpu: usize, addr: u32) -> u8 {
        match (cpu, u16::try_from(addr)) {
            (0, _) => self.machine.peek68k(addr),
            (1, Ok(a)) => self.machine.peek_z80(a),
            _ => 0xFF,
        }
    }

    /// Pas à pas Z80 : le 68000 avance jusqu'à ce que le PC du Z80 change.
    fn step_instruction(&mut self, cpu: usize) {
        match cpu {
            0 => self.machine.step_instruction(),
            1 => {
                let pc = self.machine.z80.regs.pc;
                for _ in 0..Z80_STEP_LIMIT {
                    self.machine.step_instruction();
                    if self.machine.z80.regs.pc != pc {
                        break;
                    }
                }
            }
            _ => {}
        }
    }

    fn registers(&self) -> Vec<(String, Vec<(String, String)>)> {
        debug_video::registers(&self.machine)
    }

    fn images(&self) -> Vec<DebugImage> {
        debug_video::images(&self.machine)
    }

    fn layer_names(&self) -> Vec<String> {
        debug_video::LAYER_NAMES
            .iter()
            .map(|s| (*s).into())
            .collect()
    }

    /// Bits de poids fort ignorés : quatre couches seulement.
    fn set_layer_mask(&mut self, mask: u32) {
        self.machine.hw.ctl_mut().layer_mask = (mask & 0xFF) as u8;
    }
}

#[cfg(test)]
mod tests {
    use crate::board::tests::synthetic_board;
    use puce_jamma::board::JammaBoard;
    use puce_jamma::debug::BoardDebug;

    #[test]
    fn debug_cpus_and_memory() {
        let mut b = synthetic_board();
        b.run_frame();
        let c = b.cpus();
        assert_eq!((c.len(), c[0].name.as_str()), (2, "68000"));
        assert!(c[0].registers.iter().any(|(n, _)| n == "SR"));
        assert_eq!((c[1].name.as_str(), c[1].address_bits), ("Z80", 16));
        assert_eq!(b.peek(0, 0x400), 0x60);
        assert_eq!(b.peek(1, 0), 0x76);
        assert_eq!((b.peek(1, 0x1_0000), b.peek(7, 0)), (0xFF, 0xFF));
        assert!(b.debug().is_some());
    }

    #[test]
    fn debug_step_68000() {
        let mut b = synthetic_board();
        b.run_frame();
        b.step_instruction(0);
        b.step_instruction(0);
        // BRA.S * en 0x400 : le PC affiché (sans la prélecture) reste 0x400
        assert_eq!(b.cpus()[0].pc, 0x400);
        b.step_instruction(1);
    }
}
