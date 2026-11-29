//! Tests ciblés. La fidélité instruction par instruction est couverte par tests/mame_golden.rs.

use crate::irq::{burn_cycles, check_irqs};
use crate::state::{Mcs48, Mcs48Bus, A_FLAG, C_FLAG, TIMER_ENABLED};

/// Bus qui journalise les sorties.
#[derive(Default)]
struct TestBus {
    log: Vec<(&'static str, u8)>,
    p1_pins: u8,
    p2_pins: u8,
}

impl Mcs48Bus for TestBus {
    fn bus_in(&mut self) -> u8 {
        0
    }
    fn p1_in(&mut self) -> u8 {
        self.p1_pins
    }
    fn p1_out(&mut self, val: u8) {
        self.log.push(("p1", val));
    }
    fn p2_in(&mut self) -> u8 {
        self.p2_pins
    }
    fn p2_out(&mut self, val: u8) {
        self.log.push(("p2", val));
    }
    fn prog_out(&mut self, level: bool) {
        self.log.push(("prog", u8::from(level)));
    }
}

/// CPU avec `code` en 0 ; exécute `steps` instructions et rend les cycles.
fn run(code: &[u8], steps: usize) -> (Mcs48, TestBus, u32) {
    let mut rom = vec![0u8; 1024];
    rom[..code.len()].copy_from_slice(code);
    let mut cpu = Mcs48::new(&rom);
    let mut bus = TestBus::default();
    let cycles = (0..steps).map(|_| u32::from(cpu.step(&mut bus))).sum();
    (cpu, bus, cycles)
}

#[test]
fn reset_keeps_a_and_ram() {
    let (mut cpu, _, _) = run(&[], 5);
    cpu.a = 0x42;
    cpu.ram[3] = 7;
    cpu.psw = 0xff;
    cpu.reset();
    assert_eq!((cpu.pc, cpu.a, cpu.ram[3]), (0, 0x42, 7));
    assert_eq!(cpu.psw, C_FLAG | A_FLAG);
}

#[test]
fn add_sets_carry_and_aux_carry() {
    // MOV A,#0x3A ; ADD A,#0xC6
    let (cpu, _, cycles) = run(&[0x23, 0x3a, 0x03, 0xc6], 2);
    assert_eq!((cpu.a, cpu.psw & (C_FLAG | A_FLAG), cycles), (0, 0xc0, 4));
}

#[test]
fn registers_live_in_ram() {
    // SEL RB1 ; MOV R0,#5
    let (cpu, _, _) = run(&[0xd5, 0xb8, 0x05], 2);
    assert_eq!(cpu.ram[24], 5);
}

#[test]
fn call_then_ret() {
    let mut rom = vec![0u8; 1024];
    rom[0x10..0x12].copy_from_slice(&[0x34, 0x23]); // CALL 0x123
    rom[0x123] = 0x83; // RET
    let mut cpu = Mcs48::new(&rom);
    let mut bus = TestBus::default();
    cpu.pc = 0x10;
    cpu.step(&mut bus);
    assert_eq!((cpu.pc, cpu.psw & 7), (0x123, 1));
    cpu.step(&mut bus);
    assert_eq!((cpu.pc, cpu.psw & 7), (0x012, 0));
}

#[test]
fn conditional_jump_uses_page_of_operand() {
    let mut rom = vec![0u8; 1024];
    rom[0x1ff] = 0xc6; // JZ
    rom[0x200] = 0x40;
    let mut cpu = Mcs48::new(&rom);
    cpu.pc = 0x1ff;
    cpu.step(&mut TestBus::default());
    assert_eq!(cpu.pc, 0x240);
}

#[test]
fn djnz_loops_five_times() {
    // MOV R1,#5 ; DJNZ R1,2
    let (cpu, _, _) = run(&[0xb9, 0x05, 0xe9, 0x02], 6);
    assert_eq!((cpu.ram[1], cpu.pc), (0, 4));
}

#[test]
fn ports_are_quasi_bidirectional() {
    let mut cpu = Mcs48::new(&[0x09, 0x39]); // IN A,P1 ; OUTL P1,A
    let mut bus = TestBus {
        p1_pins: 0xaa,
        ..TestBus::default()
    };
    cpu.p1 = 0x0f;
    cpu.step(&mut bus);
    assert_eq!(cpu.a, 0x0a);
    cpu.step(&mut bus);
    assert_eq!(bus.log, [("p1", 0x0a)]);
}

#[test]
fn movd_write_sequence() {
    // MOV A,#5 ; MOVD P4,A
    let (_, bus, _) = run(&[0x23, 0x05, 0x3c], 2);
    assert_eq!(
        bus.log,
        [("p2", 0xf4), ("prog", 0), ("p2", 0xf5), ("prog", 1)]
    );
}

#[test]
fn timer_prescaler_and_overflow() {
    let mut cpu = Mcs48::new(&[0; 4]);
    let mut bus = TestBus::default();
    cpu.timecount_enabled = TIMER_ENABLED;
    burn_cycles(&mut cpu, &mut bus, 31);
    assert_eq!(cpu.timer, 0);
    burn_cycles(&mut cpu, &mut bus, 1);
    assert_eq!(cpu.timer, 1);
    cpu.timer = 0xff;
    burn_cycles(&mut cpu, &mut bus, 32);
    assert!(cpu.timer_flag && !cpu.timer_overflow);
}

#[test]
fn external_interrupt_takes_two_cycles() {
    let (mut cpu, mut bus, _) = run(&[0x05], 1); // EN I
    cpu.set_irq(true);
    assert_eq!(check_irqs(&mut cpu, &mut bus), 2);
    assert_eq!((cpu.pc, cpu.irq_in_progress), (3, true));
    assert_eq!(check_irqs(&mut cpu, &mut bus), 0);
}

#[test]
fn step_includes_interrupt_entry() {
    let (mut cpu, mut bus, _) = run(&[0x05], 1);
    cpu.set_irq(true);
    // 2 cycles d'entrée + le NOP en 3
    assert_eq!(cpu.step(&mut bus), 3);
    assert_eq!(cpu.pc, 4);
}

#[test]
fn illegal_opcode_takes_one_cycle() {
    let (cpu, _, cycles) = run(&[0x01], 1);
    assert_eq!((cpu.pc, cycles), (1, 1));
}
