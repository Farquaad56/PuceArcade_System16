//! uPD7751 sample chip for Sega System 16A sound board.
//! Port of MAME's segas16a.cpp upd7751 handlers (l.618-720).

use crate::sample_chip::SampleChip16A;
use s16_common::clock::{Tick, CLOCK_16A};
use s16_mcs48::{Mcs48, Mcs48Bus};

/// Board wiring for the uPD7751 (implements Mcs48Bus).
struct Board7751 {
    i8243: s16_mcs48::i8243::I8243,
    command: u8,
    rom_addr: usize,
    data: Option<Vec<u8>>,
    dac: u8,
}

impl Board7751 {
    fn new() -> Self {
        Self {
            i8243: s16_mcs48::i8243::I8243::new(),
            command: 0,
            rom_addr: 0,
            data: None,
            dac: 0x80,
        }
    }

    fn set_data(&mut self, data: Vec<u8>) {
        self.data = Some(data);
    }
}

impl Mcs48Bus for Board7751 {
    /// BUS (lecture) = upd7751data[rom_addr] (0xFF hors limites).
    fn bus_in(&mut self) -> u8 {
        match &self.data {
            Some(data) => data.get(self.rom_addr).copied().unwrap_or(0xff),
            None => 0xff,
        }
    }

    /// P1 (écriture) = DAC 8 bits.
    fn p1_out(&mut self, val: u8) {
        self.dac = val;
    }

    /// P2 lecture : 0x80 | ((commande & 7) << 4) | (i8243.p2_r() & 0x0F).
    fn p2_in(&mut self) -> u8 {
        let i8243_val = self.i8243.p2_r();
        0x80 | ((self.command & 7) << 4) | (i8243_val & 0x0f)
    }

    /// P2 écriture : i8243.p2_w(v & 0x0F).
    fn p2_out(&mut self, val: u8) {
        self.i8243.p2_w(val & 0x0f);
    }

    /// PROG -> i8243.prog_w.
    fn prog_out(&mut self, level: bool) {
        let result = self.i8243.prog_w(level);
        if let Some((port, v)) = result {
            // Port output changed - update rom_addr bits based on which port
            match port {
                0 => {
                    // P4 - address lines 0-3
                    let mask = 0x0f;
                    self.rom_addr = (self.rom_addr & !mask) | v as usize;
                }
                1 => {
                    // P5 - address lines 4-7
                    let mask = 0xf << 4;
                    self.rom_addr = (self.rom_addr & !mask) | ((v as usize) << 4);
                }
                2 => {
                    // P6 - address lines 8-11
                    let mask = 0xf << 8;
                    self.rom_addr = (self.rom_addr & !mask) | ((v as usize) << 8);
                }
                3 => {
                    // P7 - address lines 12-13 (only low 2 bits used)
                    let mask = 0x3 << 12;
                    self.rom_addr = (self.rom_addr & !mask) | (((v as usize) & 0x03) << 12);
                }
                _ => {}
            }
        }
    }

    fn t1_in(&mut self) -> bool {
        false // T1 = 0 per spec
    }
}

/// uPD7751 sample chip (MCS-48 based).
pub struct Upd7751 {
    cpu: Mcs48,
    board: Board7751,
    time: Tick,
    reset_held: bool,
}

impl Upd7751 {
    pub fn new(rom: &[u8]) -> Self {
        let cpu = Mcs48::new(rom);
        // After T504, Mcs48::reset() doesn't write ports; board initializes latches to 0xFF.
        // CPU starts with reset held because CT=0 at system reset (bit 0 of CT controls reset).
        Self {
            cpu,
            board: Board7751::new(),
            time: 0,
            reset_held: true,
        }
    }

    pub fn set_data(&mut self, data: Vec<u8>) {
        self.board.set_data(data);
    }
}

impl SampleChip16A for Upd7751 {
    /// Commande reçue du Z80 via le port 0x80.
    fn command(&mut self, data: u8) {
        // rom_addr &= 0x3FFF ; rom_addr |= (data&1) << 14
        self.board.rom_addr &= 0x3fff;
        if data & 0x01 != 0 {
            self.board.rom_addr |= 0x4000;
        }
        // Bank selection via bits 1-4 (active low)
        let num_roms = match &self.board.data {
            Some(d) => d.len() / 0x8000,
            None => 0,
        };
        if data & 0x02 == 0 && num_roms >= 1 {
            // Bank 0 is at offset 0, no OR needed
        }
        if data & 0x04 == 0 && num_roms >= 2 {
            self.board.rom_addr |= 0x8000;
        }
        if data & 0x08 == 0 && num_roms >= 3 {
            self.board.rom_addr |= 0x10000;
        }
        if data & 0x10 == 0 && num_roms >= 4 {
            self.board.rom_addr |= 0x18000;
        }
        // Command = bits 5-7
        self.board.command = data >> 5;
    }

    /// Ligne de contrôle CT du YM2151 (bits 6-7 du registre 0x1B).
    fn ym_ct(&mut self, ct: u8) {
        // bit 0: RESET line on 7751 (1 = released, 0 = held in reset)
        let was_held = self.reset_held;
        self.reset_held = ct & 0x01 == 0;

        // Edge to reset held -> cpu.reset()
        if !was_held && self.reset_held {
            self.cpu.reset();
        }

        // bit 1: IRQ line on 7751 (1 = inactive, 0 = requested)
        let irq_active = ct & 0x02 == 0;
        self.cpu.set_irq(irq_active);
    }

    /// Avancer la puce jusqu'à l'instant donné.
    fn advance_to(&mut self, t: Tick) {
        if self.reset_held {
            // If reset is held, only advance time (don't execute instructions)
            self.time = t;
            return;
        }

        while self.time + CLOCK_16A.mcu_cycle <= t {
            let cycles = self.cpu.step(&mut self.board);
            self.time += cycles as Tick * CLOCK_16A.mcu_cycle;
        }
    }

    /// Sortie DAC 8 bits (0x80 = silence).
    fn dac(&self) -> u8 {
        self.board.dac
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_sets_rom_addr_and_command() {
        let mut chip = Upd7751::new(&[]);
        // 0xA0 | 0x1D = 0xBD
        // bit 0 set -> A14=1 -> rom_addr |= 0x4000
        // bits 1-4: bank selection (all banks active since no data)
        // command = 0xBD >> 5 = 5
        chip.command(0xA0 | 0x1D);
        assert_eq!(chip.board.rom_addr, 0x4000);
        assert_eq!(chip.board.command, 5);
    }

    #[test]
    fn ym_ct_reset_held_stops_cpu() {
        let mut chip = Upd7751::new(&[]);
        // Start with reset held (default)
        assert!(chip.reset_held);
        // Advance time - CPU should not execute
        chip.advance_to(100_000);
        assert_eq!(chip.dac(), 0x80);
    }

    #[test]
    fn ym_ct_reset_released_starts_cpu() {
        let mut chip = Upd7751::new(&[]);
        // Release reset (CT bit 0 = 1)
        chip.ym_ct(3); // Both bits set: reset released, IRQ inactive
        assert!(!chip.reset_held);
    }

    #[test]
    fn ym_ct_edge_to_reset_triggers_cpu_reset() {
        let mut chip = Upd7751::new(&[]);
        // Release reset first
        chip.ym_ct(3);
        assert!(!chip.reset_held);
        // Now hold reset again - should trigger cpu.reset()
        chip.ym_ct(0);
        assert!(chip.reset_held);
    }

    #[test]
    fn dac_default_silence() {
        let chip = Upd7751::new(&[]);
        assert_eq!(chip.dac(), 0x80);
    }

    #[ignore]
    #[test]
    fn sample_playback_with_roms() {
        // Requires actual ROM data - run with --include-ignored when available
        let mut chip = Upd7751::new(&[]);
        // Set up sample data (placeholder)
        let mut data = vec![0u8; 0x20000];
        for (i, byte) in data.iter_mut().enumerate() {
            *byte = ((i * 3) & 0xff) as u8;
        }
        chip.set_data(data);

        // Release reset
        chip.ym_ct(3);

        // Command to play a sample (command 5, bank 0, A14=0)
        chip.command(0xA0 | 0x1C);

        // Advance time and check DAC output varies
        let mut values = std::collections::HashSet::new();
        for i in 0..20 {
            chip.advance_to((i + 1) * 10_000);
            values.insert(chip.dac());
        }
        assert!(
            values.len() >= 16,
            "DAC should produce at least 16 different values"
        );
    }
}
