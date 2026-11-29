//! Microcontrôleur i8751 des cartes System 16B (Altered Beast). Il accède au 315-5195 par sa
//! mémoire externe, reçoit le VBLANK sur INT0 et fournit seul ses interruptions au 68000.
//! Port du câblage de segas16b.cpp (`system16b_i8751`, `mcu_data_map`, `spin_68k_w`).

use s16_bus::mainbus::BusEffect;
use s16_bus::mcs51::{Mcs51, Mcs51Io, Mcs51State};
use s16_common::Tick;
use serde::{Deserialize, Serialize};

use crate::board16b::Hw16B;

/// Un cycle machine : 12 périodes du quartz de 8 MHz, en ticks de la carte 16B.
pub const MCU_CYCLE_16B: Tick = 7_552_440;
/// Chaque écriture du port 1 arrête le 68000 pendant ce nombre de ses horloges (MAME).
pub const MCU_STALL_CLOCKS: u32 = 20_000;

pub struct Mcu {
    pub chip: Mcs51,
    /// Instant atteint par la puce.
    pub time: Tick,
    /// Horloges du 68000 pendant lesquelles il reste arrêté.
    pub stall: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McuState {
    pub chip: Mcs51State,
    pub time: Tick,
    pub stall: u32,
}

impl Mcu {
    pub fn new(program: Vec<u8>) -> Self {
        Self {
            chip: Mcs51::new(program),
            time: 0,
            stall: 0,
        }
    }

    pub fn reset(&mut self) {
        self.chip.reset();
        self.time = 0;
        self.stall = 0;
    }

    pub fn save_state(&self) -> McuState {
        McuState {
            chip: self.chip.state.clone(),
            time: self.time,
            stall: self.stall,
        }
    }

    pub fn load_state(&mut self, state: McuState) {
        self.chip.state = state.chip;
        self.time = state.time;
        self.stall = state.stall;
    }
}

/// Ce que la carte relie à la puce.
struct Wiring<'a> {
    hw: &'a mut Hw16B,
    stall: &'a mut u32,
}

impl Mcs51Io for Wiring<'_> {
    fn port_in(&mut self, port: usize) -> u8 {
        if port == 1 {
            self.hw.bus.inputs.service
        } else {
            0xFF
        }
    }

    fn port_out(&mut self, port: usize, _value: u8) {
        if port == 1 {
            *self.stall = MCU_STALL_CLOCKS;
        }
    }

    // seuls les 8 bits bas de l'adresse sont décodés : 00-1F = registres du mapper
    fn xdata_read(&mut self, addr: u16) -> u8 {
        match addr as u8 {
            reg @ 0x00..=0x1F => self.hw.bus.mapper.reg_read(reg),
            _ => 0xFF,
        }
    }

    fn xdata_write(&mut self, addr: u16, value: u8) {
        if let reg @ 0x00..=0x1F = addr as u8 {
            let effect: BusEffect = self.hw.bus.mcu_write(reg, value);
            self.hw.apply(effect);
        }
    }
}

impl Hw16B {
    /// À chaque horloge du 68000 : décompte l'arrêt puis rattrape le microcontrôleur.
    pub fn run_mcu(&mut self, now: Tick, vblank: bool) {
        let Some(mut mcu) = self.mcu.take() else {
            return;
        };
        mcu.stall = mcu.stall.saturating_sub(1);
        mcu.chip.set_int0(vblank);
        while mcu.time + MCU_CYCLE_16B <= now {
            let mut wiring = Wiring {
                hw: self,
                stall: &mut mcu.stall,
            };
            let cycles = mcu.chip.step(&mut wiring);
            mcu.time += Tick::from(cycles) * MCU_CYCLE_16B;
        }
        self.mcu = Some(mcu);
    }
}

#[cfg(test)]
#[path = "mcu_tests.rs"]
mod tests;
