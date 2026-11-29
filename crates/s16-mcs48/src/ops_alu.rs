//! Arithmetic, logic, increments, rotations and carry operations.

use crate::state::{Mcs48, A_FLAG, C_FLAG};

#[derive(Clone, Copy)]
enum Alu {
    Add,
    Addc,
    Anl,
    Orl,
    Xrl,
}

/// Execute `opcode` if it belongs to this group.
pub fn execute(cpu: &mut Mcs48, opcode: u8) -> Option<()> {
    if let Some((op, operand)) = two_operand(cpu, opcode) {
        apply(cpu, op, operand);
        return Some(());
    }
    match opcode {
        0x07 => cpu.a = cpu.a.wrapping_sub(1),
        0x17 => cpu.a = cpu.a.wrapping_add(1),
        0x10 | 0x11 => {
            let addr = cpu.indirect_addr(opcode);
            let val = cpu.ram_r(addr).wrapping_add(1);
            cpu.ram_w(addr, val);
        }
        0x18..=0x1f => {
            let r = cpu.reg(opcode);
            *r = r.wrapping_add(1);
        }
        0xc8..=0xcf => {
            let r = cpu.reg(opcode);
            *r = r.wrapping_sub(1);
        }
        0x27 => cpu.a = 0,
        0x37 => cpu.a ^= 0xff,
        0x47 => cpu.a = cpu.a.rotate_left(4),
        0x57 => da_a(cpu),
        0xe7 => cpu.a = cpu.a.rotate_left(1),
        0x77 => cpu.a = cpu.a.rotate_right(1),
        0xf7 => {
            let carry = cpu.a & C_FLAG;
            cpu.a = (cpu.a << 1) | (cpu.psw >> 7);
            cpu.psw = (cpu.psw & !C_FLAG) | carry;
        }
        0x67 => {
            let carry = (cpu.a << 7) & C_FLAG;
            cpu.a = (cpu.a >> 1) | (cpu.psw & C_FLAG);
            cpu.psw = (cpu.psw & !C_FLAG) | carry;
        }
        0x97 => cpu.psw &= !C_FLAG,
        0xa7 => cpu.psw ^= C_FLAG,
        _ => return None,
    }
    Some(())
}

/// Decode "op A,<source>" instructions and read their operand.
fn two_operand(cpu: &mut Mcs48, opcode: u8) -> Option<(Alu, u8)> {
    let op = match opcode >> 4 {
        0x6 => Alu::Add,
        0x7 => Alu::Addc,
        0x5 => Alu::Anl,
        0x4 => Alu::Orl,
        0xd => Alu::Xrl,
        _ => {
            let op = match opcode {
                0x03 => Alu::Add,
                0x13 => Alu::Addc,
                _ => return None,
            };
            return Some((op, cpu.fetch()));
        }
    };
    let operand = match opcode & 0x0f {
        0x0 | 0x1 => {
            let addr = cpu.indirect_addr(opcode);
            cpu.ram_r(addr)
        }
        0x8..=0xf => *cpu.reg(opcode),
        _ => return immediate_logic(cpu, opcode),
    };
    Some((op, operand))
}

/// ORL/ANL/XRL A,#n.
fn immediate_logic(cpu: &mut Mcs48, opcode: u8) -> Option<(Alu, u8)> {
    let op = match opcode {
        0x43 => Alu::Orl,
        0x53 => Alu::Anl,
        0xd3 => Alu::Xrl,
        _ => return None,
    };
    Some((op, cpu.fetch()))
}

fn apply(cpu: &mut Mcs48, op: Alu, dat: u8) {
    match op {
        Alu::Add => add(cpu, dat, 0),
        Alu::Addc => add(cpu, dat, cpu.psw >> 7),
        Alu::Anl => cpu.a &= dat,
        Alu::Orl => cpu.a |= dat,
        Alu::Xrl => cpu.a ^= dat,
    }
}

fn add(cpu: &mut Mcs48, dat: u8, carry: u8) {
    let sum = u16::from(cpu.a) + u16::from(dat) + u16::from(carry);
    let low = u16::from(cpu.a & 0x0f) + u16::from(dat & 0x0f) + u16::from(carry);
    cpu.psw &= !(C_FLAG | A_FLAG);
    cpu.psw |= ((low << 2) as u8) & A_FLAG;
    cpu.psw |= ((sum >> 1) as u8) & C_FLAG;
    cpu.a = sum as u8;
}

fn da_a(cpu: &mut Mcs48) {
    if (cpu.a & 0x0f) > 0x09 || cpu.psw & A_FLAG != 0 {
        if cpu.a > 0xf9 {
            cpu.psw |= C_FLAG;
        }
        cpu.a = cpu.a.wrapping_add(0x06);
    }
    if (cpu.a & 0xf0) > 0x90 || cpu.psw & C_FLAG != 0 {
        cpu.a = cpu.a.wrapping_add(0x60);
        cpu.psw |= C_FLAG;
    }
}
