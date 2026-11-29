//! Jumps, calls, returns and the 8-level stack (RAM 8-23, SP = PSW & 7).

use crate::state::{Mcs48, Mcs48Bus, C_FLAG, F_FLAG};

/// Execute `opcode` if it belongs to this group.
pub fn execute<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, opcode: u8) -> Option<()> {
    match opcode {
        // JMP : 0x04, 0x24 ... 0xE4 ; CALL : 0x14, 0x34 ... 0xF4 ; page = bits 7-5
        _ if opcode & 0x1f == 0x04 => {
            let target = page_target(cpu, opcode);
            jmp(cpu, target);
        }
        _ if opcode & 0x1f == 0x14 => {
            let target = page_target(cpu, opcode);
            call(cpu, target);
        }
        // JBb : 0x12, 0x32 ... 0xF2
        _ if opcode & 0x1f == 0x12 => {
            let taken = cpu.a & (1 << (opcode >> 5)) != 0;
            jcc(cpu, taken);
        }
        0x83 => pull_pc(cpu),
        0x93 => {
            cpu.irq_in_progress = false;
            pull_pc_psw(cpu);
        }
        0xb3 => {
            cpu.pc &= 0xf00;
            cpu.pc |= u16::from(cpu.program(cpu.pc | u16::from(cpu.a)));
        }
        0xe8..=0xef => {
            let r = cpu.reg(opcode);
            *r = r.wrapping_sub(1);
            let taken = *r != 0;
            jcc(cpu, taken);
        }
        _ => {
            let taken = condition(cpu, bus, opcode)?;
            jcc(cpu, taken);
        }
    }
    Some(())
}

/// Evaluate a conditional jump (None = not a conditional jump).
fn condition<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, opcode: u8) -> Option<bool> {
    Some(match opcode {
        0xf6 => cpu.psw & C_FLAG != 0,
        0xe6 => cpu.psw & C_FLAG == 0,
        0xc6 => cpu.a == 0,
        0x96 => cpu.a != 0,
        0xb6 => cpu.psw & F_FLAG != 0,
        0x76 => cpu.f1,
        0x36 => bus.t0_in(),
        0x26 => !bus.t0_in(),
        0x56 => bus.t1_in(),
        0x46 => !bus.t1_in(),
        0x16 => std::mem::take(&mut cpu.timer_flag),
        // JNI : saute si la ligne INT est active
        0x86 => {
            cpu.irq_polled = !cpu.irq_state;
            cpu.irq_state
        }
        _ => return None,
    })
}

fn page_target(cpu: &mut Mcs48, opcode: u8) -> u16 {
    let low = u16::from(cpu.fetch());
    (u16::from(opcode >> 5) << 8) | low
}

/// Conditional jump inside the page that holds the operand byte.
pub(crate) fn jcc(cpu: &mut Mcs48, taken: bool) {
    let page = cpu.pc & 0xf00;
    let offset = cpu.fetch();
    if taken {
        cpu.pc = page | u16::from(offset);
    }
}

fn jmp(cpu: &mut Mcs48, address: u16) {
    // A11 est forcé à 0 pendant une interruption.
    let a11 = if cpu.irq_in_progress { 0 } else { cpu.a11 };
    cpu.pc = address | a11;
}

/// Push PC and PSW, then jump.
pub(crate) fn call(cpu: &mut Mcs48, address: u16) {
    let sp = cpu.psw & 7;
    cpu.ram_w(8 + 2 * sp, cpu.pc as u8);
    cpu.ram_w(9 + 2 * sp, ((cpu.pc >> 8) as u8 & 0x0f) | (cpu.psw & 0xf0));
    cpu.psw = (cpu.psw & 0xf0) | ((sp + 1) & 7);
    jmp(cpu, address);
}

/// Pop one stack entry: (new SP, low byte, high byte).
fn pop(cpu: &Mcs48) -> (u8, u8, u8) {
    let sp = cpu.psw.wrapping_sub(1) & 7;
    (sp, cpu.ram_r(8 + 2 * sp), cpu.ram_r(9 + 2 * sp))
}

fn restored_pc(cpu: &Mcs48, low: u8, high: u8) -> u16 {
    let mask = if cpu.irq_in_progress { 0x7ff } else { 0xfff };
    (u16::from(low) | (u16::from(high) << 8)) & mask
}

/// RET: PC only, flags unchanged.
fn pull_pc(cpu: &mut Mcs48) {
    let (sp, low, high) = pop(cpu);
    cpu.pc = restored_pc(cpu, low, high);
    cpu.psw = (cpu.psw & 0xf0) | sp;
}

/// RETR: PC and PSW upper nibble (carry, aux carry, F0, bank).
fn pull_pc_psw(cpu: &mut Mcs48) {
    let (sp, low, high) = pop(cpu);
    cpu.pc = restored_pc(cpu, low, high);
    cpu.psw = (high & 0xf0) | sp;
}
