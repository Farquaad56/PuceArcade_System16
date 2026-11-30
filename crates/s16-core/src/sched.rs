//! Boucle de trame : le 68000 avance une horloge à la fois, le reste suit par catch-up.
//! spec: docs/ARCHITECTURE.md §Ordonnanceur

use crate::host68k::Host68k;
use puce_m68k::bus::Bus;
use puce_m68k::cpu::Cpu as Cpu68k;
use puce_m68k::pins::Pins;

impl super::machine::Machine {
    /// Début de la trame qui contient `now`.
    fn current_frame_start(&self) -> u64 {
        self.now - self.now % self.clock().frame()
    }

    /// Exécute une trame complète (jusqu'à la fin de la frame).
    pub fn run_frame(&mut self) {
        self.frame_done = false;
        self.vblank_done = false;
        self.hw.new_frame();
        // Frontière absolue (multiple de la période de trame) : le dépassement de
        // finish_instruction ne doit pas s'accumuler d'une trame à l'autre.
        self.frame_start = self.current_frame_start();

        while !self.frame_done {
            self.clock_cpu();
        }
        self.end_frame();
        self.finish_instruction();
    }

    /// Une horloge du 68000 ; le reste de la machine suit par `on_tick`.
    pub(crate) fn clock_cpu(&mut self) {
        let boundary = self.cpu.at_instruction_boundary();
        let stalled = boundary && self.hw.cpu_stalled();
        let held = self.hw.cpu_held() || stalled;
        if stalled {
            self.hw.stalled_clock();
        }
        if !held && boundary {
            let r = &self.cpu.regs;
            if let Some(chip) = self.hw.fd1094() {
                chip.instruction(r.ir, r.irc, r.pc);
            }
        }
        let (cpu, mut host): (&mut Cpu68k, Host68k<'_>) = self.split();
        // CPU tenu en reset ou par le microcontrôleur, arrêté (double faute) ou opcode illégal : step_clock n'appelle
        // alors pas on_tick. Le reste de la machine doit continuer, sinon la trame ne finit pas.
        if held || cpu.step_clock(&mut host).is_none() {
            host.on_tick(Pins::default());
        }
        if self.hw.take_cpu_release() {
            if let Some(chip) = self.hw.fd1094() {
                chip.reset();
            }
            self.cpu = Cpu68k::default();
            self.cpu.reset();
        }
    }

    /// Clôt la trame signalée par `frame_done` et prépare la suivante.
    pub(crate) fn end_frame(&mut self) {
        self.frame += 1;
        self.frame_done = false;
        self.vblank_done = false;
        self.hw.new_frame();
        self.frame_start = self.current_frame_start();
    }

    /// Termine l'instruction en cours (avant un savestate ou un instantané de débogueur).
    /// Sans effet si le 68000 est tenu en reset.
    pub fn finish_instruction(&mut self) {
        while !self.cpu.at_instruction_boundary() && !self.hw.cpu_held() {
            let (cpu, mut host): (&mut Cpu68k, Host68k<'_>) = self.split();
            if cpu.step_clock(&mut host).is_none() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::machine::Machine;
    use crate::testutil;
    use s16_common::clock::CLOCK_16A;

    fn sound_a(m: &Machine) -> &s16_bus::sound16a::Sound16A<s16_bus::upd7751::Upd7751> {
        &m.hw16a().unwrap().sound.io
    }

    /// Programme NOP infini : vecteurs SSP/PC puis BRA.S * (boucle sur place).
    fn nop_loop_machine() -> Machine {
        // Vecteurs déjà configurés par synthetic_game (SSP=0x00C73F00, PC=0x400).
        // Programme : BRA.S * - boucle infinie sur place.
        let program = [0x60u8, 0xFE];

        let game = testutil::synthetic_game(&program);
        Machine::new(game)
    }

    #[test]
    fn nop_loop_runs_full_frame() {
        let mut m = nop_loop_machine();
        m.run_frame();

        // Une trame complète exécutée.
        assert_eq!(m.frame_count(), 1);

        // now >= CLOCK_16A.frame() (frame complète terminée).
        assert!(
            m.now >= CLOCK_16A.frame(),
            "now={} < {}",
            m.now,
            CLOCK_16A.frame()
        );

        // now < CLOCK_16A.frame() + marge (30 cycles 68k) - pas trop au-delà.
        let margin = 30 * CLOCK_16A.m68k;
        assert!(
            m.now < CLOCK_16A.frame() + margin,
            "now={} >= {}",
            m.now,
            CLOCK_16A.frame() + margin
        );

        // Carte son synchronisée : sound.time dans ]now-CLOCK_16A.z80, now].
        assert!(
            m.hw.sound_time() <= m.now,
            "sound.time={} > now={}",
            m.hw.sound_time(),
            m.now
        );
        assert!(
            m.hw.sound_time() + CLOCK_16A.z80 > m.now,
            "sound.time+{}={} <= now={}",
            CLOCK_16A.z80,
            m.hw.sound_time() + CLOCK_16A.z80,
            m.now
        );
    }

    #[test]
    fn second_frame_advances_time() {
        let mut m = nop_loop_machine();
        m.run_frame();

        m.run_frame();

        // Deuxième trame : now >= 2 * CLOCK_16A.frame().
        assert!(
            m.now >= 2 * CLOCK_16A.frame(),
            "now={} < {}",
            m.now,
            2 * CLOCK_16A.frame()
        );
        assert_eq!(m.frame_count(), 2);
    }

    #[test]
    fn frame_boundaries_do_not_drift() {
        let mut m = nop_loop_machine();
        for _ in 0..50 {
            m.run_frame();
        }
        // Fin de la trame 50 : juste après 50 × CLOCK_16A.frame().
        let end = 50 * CLOCK_16A.frame();
        assert!(
            m.now >= end && m.now - end < 100_000,
            "now={} end={end}",
            m.now
        );
        assert_eq!(m.frame_count(), 50);
    }

    #[test]
    fn deterministic_execution() {
        let mut m1 = nop_loop_machine();
        let mut m2 = nop_loop_machine();

        for _ in 0..3 {
            m1.run_frame();
            m2.run_frame();
        }

        // Même temps écoulé.
        assert_eq!(m1.now, m2.now, "now differs");

        // Même état CPU complet.
        assert_eq!(
            format!("{:?}", m1.cpu.state()),
            format!("{:?}", m2.cpu.state()),
            "CPU state differs"
        );
    }

    #[test]
    fn frame_start_is_multiple_of_frame_period() {
        let mut m = nop_loop_machine();
        for _ in 0..5 {
            m.run_frame();
        }
        // frame_start doit toujours être un multiple de CLOCK_16A.frame().
        assert_eq!(
            m.frame_start % CLOCK_16A.frame(),
            0,
            "frame_start={} not multiple of {}",
            m.frame_start,
            CLOCK_16A.frame()
        );
    }

    fn run_one_frame(program: &[u8]) -> Machine {
        let mut m = Machine::new(testutil::synthetic_game(program));
        m.run_frame();
        m
    }

    fn assert_in_loop(m: &Machine, bra: u32) {
        let pc = m.cpu.state().pc;
        assert!(!m.cpu.is_halted(), "68000 arrêté, PC={pc:#X}");
        assert!((bra..=bra + 4).contains(&pc), "PC={pc:#X} hors boucle");
    }

    #[test]
    fn ppi_mode_set_from_68000() {
        // MOVE.B #$80,$00C40007 ; BRA.S *
        let m = run_one_frame(&[0x13, 0xFC, 0x00, 0x80, 0x00, 0xC4, 0x00, 0x07, 0x60, 0xFE]);
        assert_in_loop(&m, 0x408);
        assert_eq!(m.hw16a().unwrap().bus.ppi.port_c_out_public(), 0x00); // mode 0, latch C à 0
        assert!(sound_a(&m).nmi);
    }

    #[test]
    fn ppi_write_sets_sound_latch() {
        // MOVE.B #$80,$00C40001 (port A, adresse impaire = LDS) ; BRA.S *
        let m = run_one_frame(&[0x13, 0xFC, 0x00, 0x80, 0x00, 0xC4, 0x00, 0x01, 0x60, 0xFE]);
        assert_in_loop(&m, 0x408);
        assert_eq!(sound_a(&m).latch, 0x80);
    }

    #[test]
    fn inputs_are_visible_to_68000() {
        // MOVE.W $00C41002,D0 ; MOVE.W D0,$00C70000 ; BRA.S *
        let program = [
            0x30, 0x39, 0x00, 0xC4, 0x10, 0x02, 0x33, 0xC0, 0x00, 0xC7, 0x00, 0x00, 0x60, 0xFE,
        ];
        let mut m = Machine::new(testutil::synthetic_game(&program));
        m.set_inputs(s16_common::input::InputState {
            p1: 0x5A,
            ..Default::default()
        });
        m.run_frame();
        assert_in_loop(&m, 0x40C);
        assert_eq!(m.hw.workram()[0], 0xFF5A);
    }

    #[test]
    fn z80_nmi_reads_latch_and_acknowledges() {
        // 68000 : PPI mode 1 (0xA0), puis port A = 0x42 ; BRA.S *
        let program = [
            0x13, 0xFC, 0x00, 0xA0, 0x00, 0xC4, 0x00, 0x07, 0x13, 0xFC, 0x00, 0x42, 0x00, 0xC4,
            0x00, 0x01, 0x60, 0xFE,
        ];
        let mut game = testutil::synthetic_game(&program);
        // Z80 : HALT en 0 ; NMI en 0x66 : LD A,($E800) ; LD ($F800),A ; HALT
        game.soundcpu[0x66..0x6D].copy_from_slice(&[0x3A, 0x00, 0xE8, 0x32, 0x00, 0xF8, 0x76]);
        let mut m = Machine::new(game);
        m.run_frame();
        assert_eq!(sound_a(&m).ram[0], 0x42);
        assert!(
            !sound_a(&m).nmi,
            "NMI non relâchée après la lecture du latch"
        );
        assert_eq!(m.hw16a().unwrap().bus.ppi.port_c_out_public() & 0x80, 0x80);
    }

    #[test]
    fn halted_68000_does_not_hang_the_frame() {
        // MOVE.W $00000001,D0 : lecture de mot impaire -> erreur d'adresse ; vecteurs invalides -> arrêt.
        let mut m = run_one_frame(&[0x30, 0x39, 0x00, 0x00, 0x00, 0x01]);
        m.run_frame();
        assert!(m.cpu.is_halted());
        assert_eq!(m.frame_count(), 2);
        assert!(m.now >= 2 * CLOCK_16A.frame());
    }

    #[test]
    fn sound_runs_during_frames() {
        let mut m = nop_loop_machine();
        m.run_frame();
        m.take_audio();
        m.run_frame();
        let n = m.take_audio().len();
        assert!((1041..=1042).contains(&n), "{n} échantillons");
    }
}
