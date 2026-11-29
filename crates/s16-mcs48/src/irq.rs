//! Timer/counter and interrupt entry (burn_cycles, check_irqs).

use crate::ops_jump::{call, jcc};
use crate::state::{Mcs48, Mcs48Bus, COUNTER_ENABLED, TIMER_ENABLED};

/// Advance the timer or event counter by `count` machine cycles.
pub fn burn_cycles<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B, count: u8) {
    let mut overflow = false;
    if cpu.timecount_enabled & TIMER_ENABLED != 0 {
        // timer : prédiviseur par 32
        let old = cpu.timer;
        cpu.prescaler += count;
        cpu.timer = cpu.timer.wrapping_add(cpu.prescaler >> 5);
        cpu.prescaler &= 0x1f;
        overflow = cpu.timer < old;
    } else if cpu.timecount_enabled & COUNTER_ENABLED != 0 {
        // compteur : T1 lu à chaque cycle, compte les fronts descendants
        for _ in 0..count {
            cpu.t1_history = (cpu.t1_history << 1) | u8::from(bus.t1_in());
            if cpu.t1_history & 3 == 2 {
                cpu.timer = cpu.timer.wrapping_add(1);
                overflow |= cpu.timer == 0;
            }
        }
    }
    if overflow {
        cpu.timer_flag = true;
        // un débordement avec l'interruption coupée n'est pas mémorisé
        if cpu.tirq_enabled {
            cpu.timer_overflow = true;
        }
    }
}

/// Enter a pending interrupt. Returns the cycles used (0 or 2).
pub fn check_irqs<B: Mcs48Bus>(cpu: &mut Mcs48, bus: &mut B) -> u8 {
    if cpu.irq_in_progress {
        return 0;
    }
    if cpu.irq_state && cpu.xirq_enabled {
        burn_cycles(cpu, bus, 2);
        cpu.irq_in_progress = true;
        // JNI vient de lire la ligne inactive : MAME force le saut (même hack)
        if cpu.irq_polled {
            cpu.pc = ((cpu.prevpc + 1) & 0x7ff) | (cpu.prevpc & 0x800);
            jcc(cpu, true);
        }
        call(cpu, 0x03);
        2
    } else if cpu.timer_overflow && cpu.tirq_enabled {
        burn_cycles(cpu, bus, 2);
        cpu.irq_in_progress = true;
        call(cpu, 0x07);
        cpu.timer_overflow = false;
        2
    } else {
        0
    }
}
