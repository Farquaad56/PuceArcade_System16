//! MCS-48 CPU tests (uPD7751 / 8048 variant).

use crate::exec;
use crate::state::{Mcs48, Mcs48Bus};

/// Dummy bus for testing.
struct TestBus {
    pub last_p1: u8,
    pub last_p2: u8,
}

impl TestBus {
    fn new() -> Self {
        Self {
            last_p1: 0xff,
            last_p2: 0xff,
        }
    }
}

impl Mcs48Bus for TestBus {
    fn bus_in(&mut self) -> u8 {
        0x00
    }
    fn p1_out(&mut self, val: u8) {
        self.last_p1 = val;
    }
    fn p2_in(&mut self) -> u8 {
        0xff
    }
    fn p2_out(&mut self, val: u8) {
        self.last_p2 = val;
    }
    fn prog_out(&mut self, _active: bool) {}
}

#[test]
fn test_reset_pc_zero() {
    let rom = vec![0x00u8; 1024];
    let mut cpu = Mcs48::new(&rom);

    // Advance PC by executing some NOPs
    let mut bus = TestBus::new();
    for _ in 0..5 {
        exec::step(&mut cpu, &mut bus);
    }
    assert_eq!(cpu.pc, 5);

    // Reset should set pc to 0
    cpu.reset();
    assert_eq!(cpu.pc, 0);
}

#[test]
fn test_reset_preserves_a() {
    let rom = vec![0x00u8; 1024];
    let mut cpu = Mcs48::new(&rom);

    // Set accumulator to a known value
    cpu.a = 0x42;

    cpu.reset();
    assert_eq!(cpu.a, 0x42);
}

#[test]
fn test_reset_psw_and_regbank() {
    let rom = vec![0x00u8; 1024];
    let mut cpu = Mcs48::new(&rom);

    // Set some PSW bits and regbank values
    cpu.psw = 0xff;
    for i in 0..32 {
        cpu.regbank[i] = (i as u8) * 2;
    }

    cpu.reset();

    // PSW should have C and A preserved, F and B cleared
    assert_eq!(cpu.psw & !0xc0, 0); // bits other than C(7) and A(6) are clear

    // Regbank values are not reset (only pointer changes based on B flag)
}

#[test]
fn test_nop_advances_pc() {
    let rom = vec![0x00u8; 1024];
    let mut cpu = Mcs48::new(&rom);
    let mut bus = TestBus::new();

    // Execute 3 NOPs
    for _ in 0..3 {
        let cycles = exec::step(&mut cpu, &mut bus);
        assert_eq!(cycles, 1);
    }

    assert_eq!(cpu.pc, 3);
}

#[test]
fn test_illegal_opcode() {
    // ROM with an illegal opcode (0x55) at address 0
    let mut rom = vec![0x00u8; 1024];
    rom[0] = 0x55;

    let mut cpu = Mcs48::new(&rom);
    let mut bus = TestBus::new();

    // Illegal opcode should take 1 cycle and advance PC
    let cycles = exec::step(&mut cpu, &mut bus);
    assert_eq!(cycles, 1);
    assert_eq!(cpu.pc, 1);
}
