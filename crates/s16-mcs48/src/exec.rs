//! Instruction execution loop for MCS-48 CPU.

use crate::state::{Mcs48, Mcs48Bus};

/// Execute one instruction and return machine cycles consumed.
pub fn step<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B) -> u8 {
    let opcode = cpu.fetch();

    // Decode by opcode group (T501-T504 will add more groups)
    decode(cpu, bus, opcode).unwrap_or(1)
}

/// Decode and execute an instruction. Returns machine cycles or None if illegal.
fn decode<B: Mcs48Bus>(_cpu: &mut Mcs48, _bus: &mut B, opcode: u8) -> Option<u8> {
    match opcode {
        // NOP - 1 cycle
        0x00 => Some(1),

        // All other opcodes are illegal for this card (T501-T504 will add them)
        _ => None,
    }
}
