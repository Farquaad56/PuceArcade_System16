//! Instruction loop. Opcode numbers = position in MAME's `s_mcs48_opcodes` table
//! (8 entries per source line).

use crate::irq::{burn_cycles, check_irqs};
use crate::state::{Mcs48, Mcs48Bus};
use crate::{ops_alu, ops_io, ops_jump, ops_mov};

/// Execute one instruction and return the machine cycles consumed.
pub fn step<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B) -> u8 {
    let irq_cycles = check_irqs(cpu, bus);
    cpu.irq_polled = false;
    cpu.prevpc = cpu.pc;
    let opcode = cpu.fetch();
    let count = cycles(opcode);
    // As in MAME, time passes (timer/counter) before the instruction takes effect.
    burn_cycles(cpu, bus, count);
    // Opcodes claimed by no group are illegal: 1 cycle, no effect.
    let _ = ops_alu::execute(cpu, opcode)
        .or_else(|| ops_mov::execute(cpu, bus, opcode))
        .or_else(|| ops_jump::execute(cpu, bus, opcode))
        .or_else(|| ops_io::execute(cpu, bus, opcode));
    irq_cycles + count
}

/// Machine cycles of an opcode (1 or 2; illegal = 1).
pub fn cycles(opcode: u8) -> u8 {
    match opcode {
        // immediates, BUS and ports
        0x02 | 0x03 | 0x13 | 0x23 | 0x43 | 0x53 | 0xd3 => 2,
        0x08..=0x0a | 0x0c..=0x0f | 0x39 | 0x3a | 0x3c..=0x3f => 2,
        0x88..=0x8a | 0x8c..=0x8f | 0x98..=0x9a | 0x9c..=0x9f => 2,
        // MOVX, MOV @Rr,#n, MOV Rr,#n, MOVP, MOVP3, JMPP
        0x80 | 0x81 | 0x90 | 0x91 | 0xa3 | 0xe3 | 0xb0 | 0xb1 | 0xb3 | 0xb8..=0xbf => 2,
        // JMP and CALL (x4), JBb (x2)
        _ if opcode & 0x0f == 0x04 => 2,
        _ if opcode & 0x1f == 0x12 => 2,
        // conditional jumps, RET, RETR, DJNZ
        0x16 | 0x26 | 0x36 | 0x46 | 0x56 | 0x76 | 0x86 | 0x96 | 0xb6 | 0xc6 | 0xe6 | 0xf6 => 2,
        0x83 | 0x93 | 0xe8..=0xef => 2,
        _ => 1,
    }
}
