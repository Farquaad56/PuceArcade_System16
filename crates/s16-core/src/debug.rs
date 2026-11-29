//! Débogage (T604) : pas à pas du 68000 et lectures mémoire SANS effet de bord.
//! spec: docs/spec/01-memory-map-16a.md ; carte son : docs/spec/03-audio-16a.md

use puce_m68k::cpu::Cpu as Cpu68k;

use crate::host68k::Host68k;
use crate::machine::Machine;

/// Garde-fou : horloges maximales d'une « instruction » (STOP ou CPU arrêté).
const STEP_CLOCK_LIMIT: u32 = 2_000;

impl Machine {
    /// Exécute une instruction du 68000 ; le Z80 et la vidéo suivent par catch-up.
    /// Les compteurs de trames avancent quand le pas franchit une fin de trame.
    pub fn step_instruction(&mut self) {
        self.finish_instruction();
        // Au moins une horloge, puis jusqu'à la frontière d'instruction suivante.
        for _ in 0..STEP_CLOCK_LIMIT {
            self.step_cpu_clock();
            if self.cpu.at_instruction_boundary() {
                break;
            }
        }
    }

    /// Une horloge du 68000, avec la tenue des trames faite d'ordinaire par `run_frame`.
    fn step_cpu_clock(&mut self) {
        let (cpu, mut host): (&mut Cpu68k, Host68k<'_>) = self.split();
        if cpu.step_clock(&mut host).is_none() {
            puce_m68k::bus::Bus::on_tick(&mut host, puce_m68k::pins::Pins::default());
        }
        if self.frame_done {
            self.end_frame();
        }
    }

    /// Octet de l'espace 68000 : ROM et RAM ; E/S, watchdog et zones non mappées -> 0xFF.
    pub fn peek68k(&self, addr: u32) -> u8 {
        let [high, low] = self
            .bus
            .peek_word(addr & !1)
            .unwrap_or(0xFFFF)
            .to_be_bytes();
        if addr & 1 == 0 {
            high
        } else {
            low
        }
    }

    /// Octet de l'espace Z80 : ROM et RAM ; latch, YM2151 et zones non mappées -> 0xFF.
    pub fn peek_z80(&self, addr: u16) -> u8 {
        self.sound.io.peek(addr)
    }
}

#[cfg(test)]
mod tests {
    use crate::machine::Machine;
    use crate::testutil::synthetic_game;

    /// NOP ; NOP ; NOP ; BRA.S 0x400
    fn nop_machine() -> Machine {
        Machine::new(synthetic_game(&[
            0x4E, 0x71, 0x4E, 0x71, 0x4E, 0x71, 0x60, 0xF8,
        ]))
    }

    #[test]
    fn step_advances_one_nop() {
        let mut m = nop_machine();
        m.step_instruction(); // fin du reset et 1re instruction
        let mut pcs = Vec::new();
        for _ in 0..8 {
            pcs.push(m.cpu.state().pc);
            m.step_instruction();
            assert!(m.cpu.at_instruction_boundary());
        }
        assert!(pcs.windows(2).any(|w| w[1] == w[0] + 2), "{pcs:X?}");
    }

    #[test]
    fn stepping_across_a_frame_counts_it() {
        let mut m = nop_machine();
        for _ in 0..200_000 {
            m.step_instruction();
            if m.frame_count() == 2 {
                break;
            }
        }
        assert_eq!(m.frame_count(), 2);
        // une trame normale reste possible après le pas à pas
        m.run_frame();
        assert_eq!(m.frame_count(), 3);
    }

    #[test]
    fn peeks_have_no_side_effect() {
        let mut m = nop_machine();
        m.run_frame();
        m.bus.workram[0] = 0x1234;
        m.sound.io.ram[0] = 0x56;
        let before = m.save_state().unwrap();
        assert_eq!((m.peek68k(0xC70000), m.peek68k(0xC70001)), (0x12, 0x34));
        assert_eq!((m.peek68k(0x400), m.peek68k(0x401)), (0x4E, 0x71));
        // E/S : PPI et DIP ne sont pas lus
        for addr in [0xC40001, 0xC40007, 0xC41001, 0xC42001, 0xC60001, 0x800001] {
            assert_eq!(m.peek68k(addr), 0xFF, "{addr:X}");
        }
        assert_eq!(m.peek_z80(0x0000), 0x76);
        assert_eq!(m.peek_z80(0xF800), 0x56);
        assert_eq!(m.peek_z80(0xE800), 0xFF);
        assert_eq!(m.save_state().unwrap(), before);
    }
}
