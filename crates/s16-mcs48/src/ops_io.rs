//! Ports, BUS, 8243 expander and interrupt/timer control instructions.

use crate::state::{Mcs48, Mcs48Bus, COUNTER_ENABLED, TIMER_ENABLED};

/// 8243 operation codes (EXPANDER_OP_*).
pub const EXPANDER_READ: u8 = 0;
pub const EXPANDER_WRITE: u8 = 1;
pub const EXPANDER_OR: u8 = 2;
pub const EXPANDER_AND: u8 = 3;

/// Execute `opcode` if it belongs to this group.
pub fn execute<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, opcode: u8) -> Option<()> {
    match opcode {
        0x02 => bus.bus_out(cpu.a),
        0x08 => cpu.a = bus.bus_in(),
        // ports quasi bidirectionnels : entrée ET latch
        0x09 => cpu.a = bus.p1_in() & cpu.p1,
        0x0a => cpu.a = bus.p2_in() & cpu.p2,
        0x39 => set_p1(cpu, bus, cpu.a),
        0x3a => set_p2(cpu, bus, cpu.a),
        0x88 => bus_logic(cpu, bus, |bus_val, n| bus_val | n),
        0x98 => bus_logic(cpu, bus, |bus_val, n| bus_val & n),
        0x89 => {
            let val = cpu.p1 | cpu.fetch();
            set_p1(cpu, bus, val);
        }
        0x99 => {
            let val = cpu.p1 & cpu.fetch();
            set_p1(cpu, bus, val);
        }
        0x8a => {
            let val = cpu.p2 | cpu.fetch();
            set_p2(cpu, bus, val);
        }
        0x9a => {
            let val = cpu.p2 & cpu.fetch();
            set_p2(cpu, bus, val);
        }
        0x0c..=0x0f => expander(cpu, bus, EXPANDER_READ, opcode),
        0x3c..=0x3f => expander(cpu, bus, EXPANDER_WRITE, opcode),
        0x8c..=0x8f => expander(cpu, bus, EXPANDER_OR, opcode),
        0x9c..=0x9f => expander(cpu, bus, EXPANDER_AND, opcode),
        _ => return control(cpu, bus, opcode),
    }
    Some(())
}

/// Interrupt enables and timer/counter control.
fn control<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, opcode: u8) -> Option<()> {
    match opcode {
        0x00 => {} // NOP
        0x05 => cpu.xirq_enabled = true,
        0x15 => cpu.xirq_enabled = false,
        0x25 => cpu.tirq_enabled = true,
        0x35 => {
            cpu.tirq_enabled = false;
            cpu.timer_overflow = false;
        }
        0x45 => {
            if cpu.timecount_enabled & COUNTER_ENABLED == 0 {
                cpu.t1_history = u8::from(bus.t1_in());
            }
            cpu.timecount_enabled = COUNTER_ENABLED;
        }
        0x55 => {
            cpu.timecount_enabled = TIMER_ENABLED;
            cpu.prescaler = 0;
        }
        0x65 => cpu.timecount_enabled = 0,
        0x75 => {} // ENT0 CLK : sortie d'horloge non utilisée
        _ => return None,
    }
    Some(())
}

fn set_p1<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, val: u8) {
    cpu.p1 = val;
    bus.p1_out(val);
}

fn set_p2<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, val: u8) {
    cpu.p2 = val;
    bus.p2_out(val);
}

fn bus_logic<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, op: fn(u8, u8) -> u8) {
    let current = bus.bus_in();
    let operand = cpu.fetch();
    bus.bus_out(op(current, operand));
}

/// expander_operation: command on P20-P23, PROG low, data, PROG high.
/// `port` : bits 1-0 = P4 à P7.
fn expander<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, operation: u8, port: u8) {
    let command = (cpu.p2 & 0xf0) | (operation << 2) | (port & 3);
    set_p2(cpu, bus, command);
    bus.prog_out(false);
    if operation == EXPANDER_READ {
        let release = cpu.p2 | 0x0f;
        set_p2(cpu, bus, release);
        cpu.a = bus.p2_in() & 0x0f;
    } else {
        let data = (cpu.p2 & 0xf0) | (cpu.a & 0x0f);
        set_p2(cpu, bus, data);
    }
    bus.prog_out(true);
}
