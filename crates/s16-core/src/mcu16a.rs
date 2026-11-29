//! Microcontrôleur i8751 des cartes System 16A (Body Slam, Quartet). Son port 1 tient le
//! reset du 68000, choisit son niveau d'interruption et la zone que sa mémoire externe vise
//! dans l'espace du 68000. INT0 suit le VBLANK, qui n'interrompt pas le 68000.
//! Port du câblage de segas16a.cpp (`mcu_control_w`, `mcu_data_r`, `mcu_data_w`).

use s16_bus::mcs51::Mcs51Io;
use s16_common::Tick;
use serde::{Deserialize, Serialize};

use crate::hw::Hw16A;

/// Un cycle machine : 12 périodes du quartz de 8 MHz, en ticks de la carte 16A.
pub const MCU_CYCLE_16A: Tick = 11_790;

/// Ce que le port 1 commande.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuLines {
    /// Dernière valeur écrite.
    pub control: u8,
    /// Niveau d'interruption tenu sur le 68000 (0 : aucun).
    pub irq: u8,
    /// Le 68000 est tenu en reset.
    pub cpu_held: bool,
    /// Front de relâche : le 68000 doit repartir de son vecteur de reset.
    pub cpu_release: bool,
}

impl McuLines {
    /// Bit 6 : reset du 68000. Bits 0-2 : niveau d'interruption, inversé.
    pub fn write_control(&mut self, value: u8) {
        let held = value & 0x40 != 0;
        self.cpu_release |= self.cpu_held && !held;
        self.cpu_held = held;
        self.irq = !value & 7;
        self.control = value;
    }
}

/// Cible d'un accès à la mémoire externe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Octet de l'espace du 68000.
    Bus(u32),
    /// Octet de la ROM programme, à son adresse vue du 68000.
    Rom(usize),
    Open,
}

/// Les bits 3-5 du port 1 choisissent la zone.
pub fn target(control: u8, addr: u16) -> Target {
    let a = u32::from(addr);
    match (control >> 3) & 7 {
        0 if (0x4000..0x8000).contains(&a) => Target::Bus(0xC7_0001 ^ (a & 0x3FFF)),
        0 if (0x8000..0xC000).contains(&a) => Target::Bus(0xC4_0001 ^ (a & 0x3FFF)),
        1 if a < 0x8000 => Target::Bus(0x40_0001 ^ a),
        1 if a < 0x9000 => Target::Bus(0x41_0001 ^ (a & 0xFFF)),
        3 => Target::Bus(0x84_0001 ^ a),
        // MAME lit la région telle que l'hôte la range : octets de chaque mot échangés
        mode @ 5..=7 => Target::Rom((usize::from(mode - 5) * 0x1_0000 + usize::from(addr)) ^ 1),
        _ => Target::Open,
    }
}

/// Ce que la carte relie à la puce.
struct Wiring<'a> {
    hw: &'a mut Hw16A,
}

impl Mcs51Io for Wiring<'_> {
    fn port_in(&mut self, _port: usize) -> u8 {
        0xFF
    }

    fn port_out(&mut self, port: usize, value: u8) {
        if port == 1 {
            self.hw.lines.write_control(value);
            if value & 0x40 != 0 {
                self.hw.bus.ctl.display = true;
            }
        }
    }

    fn xdata_read(&mut self, addr: u16) -> u8 {
        match target(self.hw.lines.control, addr) {
            Target::Bus(at) => self.hw.read_byte(at),
            Target::Rom(at) => self.hw.bus.rom.get(at).copied().unwrap_or(0xFF),
            Target::Open => 0xFF,
        }
    }

    fn xdata_write(&mut self, addr: u16, value: u8) {
        if let Target::Bus(at) = target(self.hw.lines.control, addr) {
            // octet pair sur la moitié haute du bus, impair sur la moitié basse
            let high = at & 1 == 0;
            let word = u16::from_be_bytes([value, value]);
            self.hw.write(at & !1, high, !high, word);
        }
    }
}

impl Hw16A {
    fn read_byte(&mut self, at: u32) -> u8 {
        use s16_bus::mainbus::MainBus;
        let [high, low] = self.bus.read16(at & !1).to_be_bytes();
        if at & 1 == 0 {
            high
        } else {
            low
        }
    }

    /// À chaque horloge du 68000 : rattrape le microcontrôleur.
    pub fn run_mcu(&mut self, now: Tick, vblank: bool) {
        let Some(mut mcu) = self.mcu.take() else {
            return;
        };
        mcu.chip.set_int0(vblank);
        while mcu.time + MCU_CYCLE_16A <= now {
            let mut wiring = Wiring { hw: self };
            let cycles = mcu.chip.step(&mut wiring);
            mcu.time += Tick::from(cycles) * MCU_CYCLE_16A;
        }
        self.mcu = Some(mcu);
    }
}

#[cfg(test)]
#[path = "mcu16a_tests.rs"]
mod tests;
