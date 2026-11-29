//! Transfers, exchanges, program-memory reads, bank selects and F0/F1.

use crate::state::{Mcs48, Mcs48Bus, B_FLAG, F_FLAG};

/// Execute `opcode` if it belongs to this group.
pub fn execute<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, opcode: u8) -> Option<()> {
    match opcode {
        0x23 => cpu.a = cpu.fetch(),
        0xf8..=0xff => cpu.a = *cpu.reg(opcode),
        0xa8..=0xaf => *cpu.reg(opcode) = cpu.a,
        0xb8..=0xbf => {
            let val = cpu.fetch();
            *cpu.reg(opcode) = val;
        }
        0xf0 | 0xf1 => {
            let addr = cpu.indirect_addr(opcode);
            cpu.a = cpu.ram_r(addr);
        }
        0xa0 | 0xa1 => {
            let addr = cpu.indirect_addr(opcode);
            cpu.ram_w(addr, cpu.a);
        }
        0xb0 | 0xb1 => {
            let addr = cpu.indirect_addr(opcode);
            let val = cpu.fetch();
            cpu.ram_w(addr, val);
        }
        0xc7 => cpu.a = cpu.psw | 0x08,
        0xd7 => cpu.psw = cpu.a & !0x08,
        0x42 => cpu.a = cpu.timer,
        0x62 => cpu.timer = cpu.a,
        0x28..=0x2f => {
            let a = cpu.a;
            cpu.a = std::mem::replace(cpu.reg(opcode), a);
        }
        0x20 | 0x21 => {
            let addr = cpu.indirect_addr(opcode);
            let old = cpu.ram_r(addr);
            cpu.ram_w(addr, cpu.a);
            cpu.a = old;
        }
        0x30 | 0x31 => {
            let addr = cpu.indirect_addr(opcode);
            let old = cpu.ram_r(addr);
            cpu.ram_w(addr, (old & 0xf0) | (cpu.a & 0x0f));
            cpu.a = (cpu.a & 0xf0) | (old & 0x0f);
        }
        // MOVP / MOVP3 : page de PC après l'opcode, ou page 3
        0xa3 => cpu.a = cpu.program((cpu.pc & 0xf00) | u16::from(cpu.a)),
        0xe3 => cpu.a = cpu.program(0x300 | u16::from(cpu.a)),
        0x80 | 0x81 => {
            let addr = cpu.indirect_addr(opcode);
            cpu.a = bus.ext_in(addr);
        }
        0x90 | 0x91 => {
            let addr = cpu.indirect_addr(opcode);
            bus.ext_out(addr, cpu.a);
        }
        0xc5 => cpu.psw &= !B_FLAG,
        0xd5 => cpu.psw |= B_FLAG,
        0xe5 => cpu.a11 = 0x000,
        0xf5 => cpu.a11 = 0x800,
        0x85 => cpu.psw &= !F_FLAG,
        0x95 => cpu.psw ^= F_FLAG,
        0xa5 => cpu.f1 = false,
        0xb5 => cpu.f1 = !cpu.f1,
        _ => return None,
    }
    Some(())
}
