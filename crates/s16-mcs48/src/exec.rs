//! Instruction execution loop for MCS-48 CPU.

use crate::ops_alu::*;
use crate::ops_jump::*;
use crate::ops_mov::*;
use crate::state::{Mcs48, Mcs48Bus};

/// Get the base index for the current register bank.
fn regbank_base(cpu: &Mcs48) -> usize {
    if cpu.psw & 0x10 != 0 {
        24 // Bank 1 at indices 24-31
    } else {
        0 // Bank 0 at indices 0-7
    }
}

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
            let addr = cpu.regbank[regbank_base(cpu) + reg as usize];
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
            let idx = regbank_base(cpu) + reg as usize;
            execute_orl(cpu, cpu.regbank[idx]);
            Some(1)
        }

        // ANL A,@R0/@R1 - 1 cycle
        0x50 | 0x51 => {
            let reg = opcode & 0x01;
            let addr = cpu.regbank[regbank_base(cpu) + reg as usize];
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
            let idx = regbank_base(cpu) + reg as usize;
            execute_anl(cpu, cpu.regbank[idx]);
            Some(1)
        }

        // ADD A,@R0/@R1 - 1 cycle
        0x60 | 0x61 => {
            let reg = opcode & 0x01;
            let addr = cpu.regbank[regbank_base(cpu) + reg as usize];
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
            let idx = regbank_base(cpu) + reg as usize;
            execute_add(cpu, cpu.regbank[idx]);
            Some(1)
        }

        // ADC A,@R0/@R1 - 1 cycle
        0x70 | 0x71 => {
            let reg = opcode & 0x01;
            let addr = cpu.regbank[regbank_base(cpu) + reg as usize];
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
            let idx = regbank_base(cpu) + reg as usize;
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
            let addr = cpu.regbank[regbank_base(cpu) + reg as usize];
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
            let idx = regbank_base(cpu) + reg as usize;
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

        // MOV A,#n - 2 cycles
        0x23 => {
            let dat = argument_fetch(cpu, bus);
            execute_mov_a_imm(cpu, dat);
            Some(2)
        }

        // XCH A,@R0/@R1 - 1 cycle each
        0x20 | 0x21 => {
            let reg = opcode & 0x01;
            execute_xch_a_indir(cpu, reg);
            Some(1)
        }

        // XCH A,Rr (R0-R7) - 1 cycle each
        0x28..=0x2F => {
            let reg = opcode & 0x07;
            execute_xch_a_r(cpu, reg);
            Some(1)
        }

        // XCHD A,@R0/@R1 - 1 cycle each
        0x30 | 0x31 => {
            let reg = opcode & 0x01;
            execute_xchd_a_indir(cpu, reg);
            Some(1)
        }

        // MOV A,T - 1 cycle
        0x42 => {
            execute_mov_a_t(cpu);
            Some(1)
        }

        // MOV T,A - 1 cycle
        0x62 => {
            execute_mov_t_a(cpu);
            Some(1)
        }

        // MOVX A,@R0/@R1 - 2 cycles each
        0x80 | 0x81 => {
            let reg = opcode & 0x01;
            execute_movx_a_indir(cpu, reg, bus);
            Some(2)
        }

        // CLR F0 - 1 cycle
        0x85 => {
            execute_clr_f0(cpu);
            Some(1)
        }

        // MOVX @R0/A,@R1/A - 2 cycles each
        0x90 | 0x91 => {
            let reg = opcode & 0x01;
            execute_movx_indir_a(cpu, reg, bus);
            Some(2)
        }

        // CPL F0 - 1 cycle
        0x95 => {
            execute_cpl_f0(cpu);
            Some(1)
        }

        // MOV @R0/A,@R1/A - 1 cycle each
        0xA0 | 0xA1 => {
            let reg = opcode & 0x01;
            execute_mov_indir_a(cpu, reg);
            Some(1)
        }

        // MOVP A,@A (page of PC) - 2 cycles
        0xA3 => {
            execute_movp_a(cpu);
            Some(2)
        }

        // CLR F1 - 1 cycle
        0xA5 => {
            execute_clr_f1(cpu);
            Some(1)
        }

        // MOV Rr,A (R0-R7) - 1 cycle each
        0xA8..=0xAF => {
            let reg = opcode & 0x07;
            execute_mov_r_a(cpu, reg);
            Some(1)
        }

        // MOV @R0/#n,@R1/#n - 2 cycles each
        0xB0 | 0xB1 => {
            let reg = opcode & 0x01;
            let dat = argument_fetch(cpu, bus);
            execute_mov_indir_imm(cpu, reg, dat);
            Some(2)
        }

        // CPL F1 - 1 cycle
        0xB5 => {
            execute_cpl_f1(cpu);
            Some(1)
        }

        // MOV Rr,#n (R0-R7) - 2 cycles each
        0xB8..=0xBF => {
            let reg = opcode & 0x07;
            let dat = argument_fetch(cpu, bus);
            execute_mov_r_imm(cpu, reg, dat);
            Some(2)
        }

        // SEL RB0 - 1 cycle
        0xC5 => {
            execute_sel_rb0(cpu);
            Some(1)
        }

        // MOV A,PSW - 1 cycle
        0xC7 => {
            execute_mov_a_psw(cpu);
            Some(1)
        }

        // DEC Rr (R0-R7) - 1 cycle each
        0xC8..=0xCF => {
            let reg = opcode & 0x07;
            execute_dec_r(cpu, reg);
            Some(1)
        }

        // SEL RB1 - 1 cycle
        0xD5 => {
            execute_sel_rb1(cpu);
            Some(1)
        }

        // MOV PSW,A - 1 cycle (changes active register bank)
        0xD7 => {
            execute_mov_psw_a(cpu);
            Some(1)
        }

        // MOVP3 A,@A (page 0x300) - 2 cycles
        0xE3 => {
            execute_movp3_a(cpu);
            Some(2)
        }

        // SEL MB0 - 1 cycle
        0xE5 => {
            execute_sel_mb0(cpu);
            Some(1)
        }

        // MOV A,@R0/@R1 - 1 cycle each
        0xF0 | 0xF1 => {
            let reg = opcode & 0x01;
            execute_mov_a_indir(cpu, reg);
            Some(1)
        }

        // SEL MB1 - 1 cycle
        0xF5 => {
            execute_sel_mb1(cpu);
            Some(1)
        }

        // MOV A,Rr (R0-R7) - 1 cycle each
        0xF8..=0xFF => {
            let reg = opcode & 0x07;
            execute_mov_a_r(cpu, reg);
            Some(1)
        }

        // === T503: Jump, Call, Return operations ===

        // JMP page N (N=0-7) - 2 cycles each
        0x04 | 0x24 | 0x44 | 0x64 | 0x84 | 0xA4 | 0xC4 | 0xE4 => {
            let page = (opcode >> 3) & 7;
            let offset = argument_fetch(cpu, bus);
            execute_jmp(cpu, page as u16, offset);
            Some(2)
        }

        // CALL page N (N=0-7) - 2 cycles each
        0x14 | 0x34 | 0x54 | 0x74 | 0x94 | 0xB4 | 0xD4 | 0xF4 => {
            let page = (opcode >> 3) & 7;
            let offset = argument_fetch(cpu, bus);
            execute_call(cpu, page as u16, offset);
            Some(2)
        }

        // RET - return from subroutine, 2 cycles
        0x83 => {
            execute_ret(cpu);
            Some(2)
        }

        // RETR - return from interrupt, 2 cycles
        0x93 => {
            execute_retr(cpu);
            Some(2)
        }

        // JMPP @A - indirect jump through page table, 2 cycles
        0xB3 => {
            execute_jmpp_a(cpu);
            Some(2)
        }

        // DJNZ Rr,rel (R0-R7) - decrement and jump if not zero, 2 cycles each
        0xE8..=0xEF => {
            let reg = opcode & 0x07;
            let offset = argument_fetch(cpu, bus);
            execute_djnz_r(cpu, reg, offset);
            Some(2)
        }

        // JB b,rel (bit test on A) - jump if bit set, 2 cycles each
        0x12 | 0x32 | 0x52 | 0x72 | 0x92 | 0xB2 | 0xD2 | 0xF2 => {
            let bit = (opcode >> 4) & 7;
            let offset = argument_fetch(cpu, bus);
            execute_jb(cpu, bit, offset);
            Some(2)
        }

        // JC rel - jump if carry set, 2 cycles
        0xF6 => {
            let offset = argument_fetch(cpu, bus);
            execute_jc(cpu, offset);
            Some(2)
        }

        // JNC rel - jump if carry not set, 2 cycles
        0xE6 => {
            let offset = argument_fetch(cpu, bus);
            execute_jnc(cpu, offset);
            Some(2)
        }

        // JZ rel - jump if A is zero, 2 cycles
        0xC6 => {
            let offset = argument_fetch(cpu, bus);
            execute_jz(cpu, offset);
            Some(2)
        }

        // JNZ rel - jump if A is not zero, 2 cycles
        0x96 => {
            let offset = argument_fetch(cpu, bus);
            execute_jnz(cpu, offset);
            Some(2)
        }

        // JF0 rel - jump if F0 flag set, 2 cycles
        0xB6 => {
            let offset = argument_fetch(cpu, bus);
            execute_jf0(cpu, offset);
            Some(2)
        }

        // JF1 rel - jump if F1 flag set, 2 cycles
        0x76 => {
            let offset = argument_fetch(cpu, bus);
            execute_jf1(cpu, offset);
            Some(2)
        }

        // JT0 rel - jump if T0 test bit set (R0 non-zero), 2 cycles
        0x36 => {
            let offset = argument_fetch(cpu, bus);
            execute_jt0(cpu, offset);
            Some(2)
        }

        // JNT0 rel - jump if T0 test bit not set (R0 zero), 2 cycles
        0x26 => {
            let offset = argument_fetch(cpu, bus);
            execute_jnt0(cpu, offset);
            Some(2)
        }

        // JT1 rel - jump if T1 test bit set (R1 non-zero), 2 cycles
        0x56 => {
            let offset = argument_fetch(cpu, bus);
            execute_jt1(cpu, offset);
            Some(2)
        }

        // JNT1 rel - jump if T1 test bit not set (R1 zero), 2 cycles
        0x46 => {
            let offset = argument_fetch(cpu, bus);
            execute_jnt1(cpu, offset);
            Some(2)
        }

        // JTF rel - jump and clear timer flag, 2 cycles
        0x16 => {
            let offset = argument_fetch(cpu, bus);
            execute_jtf(cpu, offset);
            Some(2)
        }

        // JNI rel - jump if interrupt pending, 2 cycles
        0x86 => {
            let offset = argument_fetch(cpu, bus);
            execute_jni(cpu, offset);
            Some(2)
        }

        // All other opcodes are illegal for this card (T504 will add them)
        _ => None,
    }
}
