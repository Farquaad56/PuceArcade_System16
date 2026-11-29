//! Instruction execution loop for MCS-48 CPU.

use crate::ops_alu::*;
use crate::state::{Mcs48, Mcs48Bus};

/// Execute one instruction and return machine cycles consumed.
pub fn step<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B) -> u8 {
    let opcode = cpu.fetch();

    // Decode by opcode group (T501-T504 will add more groups)
    decode(cpu, bus, opcode).unwrap_or(1)
}

/// Fetch an immediate operand byte from ROM.
fn argument_fetch<B: Mcs48Bus>(cpu: &mut Mcs48, _bus: &mut B) -> u8 {
    cpu.fetch()
}

/// Decode and execute an instruction. Returns machine cycles or None if illegal.
fn decode<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, opcode: u8) -> Option<u8> {
    match opcode {
        // NOP - 1 cycle
        0x00 => Some(1),

        // ADD A,#n - 2 cycles
        0x03 => {
            let dat = argument_fetch(cpu, bus);
            execute_add(cpu, dat);
            Some(2)
        }

        // DEC A - 1 cycle
        0x07 => {
            execute_dec_a(cpu);
            Some(1)
        }

        // ADC A,#n - 2 cycles
        0x13 => {
            let dat = argument_fetch(cpu, bus);
            execute_addc(cpu, dat);
            Some(2)
        }

        // INC A - 1 cycle
        0x17 => {
            execute_inc_a(cpu);
            Some(1)
        }

        // INC Rr (R0-R7) - 1 cycle each
        0x18..=0x1F => {
            let reg = opcode & 0x07;
            execute_inc_r(cpu, reg);
            Some(1)
        }

        // CLR A - 1 cycle
        0x27 => {
            execute_clr_a(cpu);
            Some(1)
        }

        // CPL A - 1 cycle
        0x37 => {
            execute_cpl_a(cpu);
            Some(1)
        }

        // ORL A,@R0/@R1 - 1 cycle
        0x40 | 0x41 => {
            let reg = opcode & 0x01;
            let addr = cpu.regbank[(cpu.psw >> 4) as usize * 8 + reg as usize];
            execute_orl(cpu, cpu.ram[addr as usize]);
            Some(1)
        }

        // ORL A,#n - 2 cycles
        0x43 => {
            let dat = argument_fetch(cpu, bus);
            execute_orl(cpu, dat);
            Some(2)
        }

        // SWAP A - 1 cycle
        0x47 => {
            execute_swap_a(cpu);
            Some(1)
        }

        // ORL A,Rr (R0-R7) - 1 cycle each
        0x48..=0x4F => {
            let reg = opcode & 0x07;
            let idx = (cpu.psw >> 4) as usize * 8 + reg as usize;
            execute_orl(cpu, cpu.regbank[idx]);
            Some(1)
        }

        // ANL A,@R0/@R1 - 1 cycle
        0x50 | 0x51 => {
            let reg = opcode & 0x01;
            let addr = cpu.regbank[(cpu.psw >> 4) as usize * 8 + reg as usize];
            execute_anl(cpu, cpu.ram[addr as usize]);
            Some(1)
        }

        // ANL A,#n - 2 cycles
        0x53 => {
            let dat = argument_fetch(cpu, bus);
            execute_anl(cpu, dat);
            Some(2)
        }

        // DA A - 1 cycle
        0x57 => {
            execute_da_a(cpu);
            Some(1)
        }

        // ANL A,Rr (R0-R7) - 1 cycle each
        0x58..=0x5F => {
            let reg = opcode & 0x07;
            let idx = (cpu.psw >> 4) as usize * 8 + reg as usize;
            execute_anl(cpu, cpu.regbank[idx]);
            Some(1)
        }

        // ADD A,@R0/@R1 - 1 cycle
        0x60 | 0x61 => {
            let reg = opcode & 0x01;
            let addr = cpu.regbank[(cpu.psw >> 4) as usize * 8 + reg as usize];
            execute_add(cpu, cpu.ram[addr as usize]);
            Some(1)
        }

        // RRC A - 1 cycle
        0x67 => {
            execute_rrc_a(cpu);
            Some(1)
        }

        // ADD A,Rr (R0-R7) - 1 cycle each
        0x68..=0x6F => {
            let reg = opcode & 0x07;
            let idx = (cpu.psw >> 4) as usize * 8 + reg as usize;
            execute_add(cpu, cpu.regbank[idx]);
            Some(1)
        }

        // ADC A,@R0/@R1 - 1 cycle
        0x70 | 0x71 => {
            let reg = opcode & 0x01;
            let addr = cpu.regbank[(cpu.psw >> 4) as usize * 8 + reg as usize];
            execute_addc(cpu, cpu.ram[addr as usize]);
            Some(1)
        }

        // RR A - 1 cycle
        0x77 => {
            execute_rr_a(cpu);
            Some(1)
        }

        // ADC A,Rr (R0-R7) - 1 cycle each
        0x78..=0x7F => {
            let reg = opcode & 0x07;
            let idx = (cpu.psw >> 4) as usize * 8 + reg as usize;
            execute_addc(cpu, cpu.regbank[idx]);
            Some(1)
        }

        // CLR C - 1 cycle
        0x97 => {
            execute_clr_c(cpu);
            Some(1)
        }

        // CPL C - 1 cycle
        0xA7 => {
            execute_cpl_c(cpu);
            Some(1)
        }

        // XRL A,@R0/@R1 - 1 cycle
        0xD0 | 0xD1 => {
            let reg = opcode & 0x01;
            let addr = cpu.regbank[(cpu.psw >> 4) as usize * 8 + reg as usize];
            execute_xrl(cpu, cpu.ram[addr as usize]);
            Some(1)
        }

        // XRL A,#n - 2 cycles
        0xD3 => {
            let dat = argument_fetch(cpu, bus);
            execute_xrl(cpu, dat);
            Some(2)
        }

        // XRL A,Rr (R0-R7) - 1 cycle each
        0xD8..=0xDF => {
            let reg = opcode & 0x07;
            let idx = (cpu.psw >> 4) as usize * 8 + reg as usize;
            execute_xrl(cpu, cpu.regbank[idx]);
            Some(1)
        }

        // RL A - 1 cycle
        0xE7 => {
            execute_rl_a(cpu);
            Some(1)
        }

        // RLC A - 1 cycle
        0xF7 => {
            execute_rlc_a(cpu);
            Some(1)
        }

        // DEC Rr (R0-R7) - 1 cycle each
        0xC0..=0xC7 => {
            let reg = opcode & 0x07;
            execute_dec_r(cpu, reg);
            Some(1)
        }

        // All other opcodes are illegal for this card (T502-T504 will add them)
        _ => None,
    }
}
