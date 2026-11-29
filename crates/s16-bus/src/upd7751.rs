//! uPD7751 et son expandeur i8243 : les échantillons du System 16A.
//! spec: docs/spec/03-audio-16a.md ; source : segas16a.cpp l.606-723.

use crate::sample_chip::SampleChip16A;
use s16_common::clock::{Tick, CLOCK_16A};
use s16_mcs48::i8243::I8243;
use s16_mcs48::{Mcs48, Mcs48Bus};
use serde::{Deserialize, Serialize};

/// État sauvegardé de la puce (sans le programme ni les ROMs d'échantillons).
#[derive(Serialize, Deserialize)]
pub struct Upd7751State {
    cpu: Mcs48,
    board: Board7751,
    time: Tick,
    reset_held: bool,
}

/// Câblage autour du CPU : latch de commande, adresse de ROM, DAC.
#[derive(Clone, Serialize, Deserialize)]
pub struct Board7751 {
    pub i8243: I8243,
    /// Bits 5-7 de la dernière commande du Z80.
    pub command: u8,
    pub rom_addr: u32,
    pub dac: u8,
    #[serde(skip)]
    data: Vec<u8>,
}

impl Mcs48Bus for Board7751 {
    fn bus_in(&mut self) -> u8 {
        self.data
            .get(self.rom_addr as usize)
            .copied()
            .unwrap_or(0xff)
    }

    fn p1_out(&mut self, val: u8) {
        self.dac = val;
    }

    fn p2_in(&mut self) -> u8 {
        0x80 | ((self.command & 7) << 4) | (self.i8243.p2_r() & 0x0f)
    }

    fn p2_out(&mut self, val: u8) {
        self.i8243.p2_w(val & 0x0f);
    }

    fn prog_out(&mut self, level: bool) {
        if let Some((port, value)) = self.i8243.prog_w(level) {
            // P4-P7 : adresse bits 0-3, 4-7, 8-11, 12-13
            let shift = 4 * port as u32;
            let mask = (0x0f_u32 << shift) & 0x3fff;
            self.rom_addr = (self.rom_addr & !mask) | ((u32::from(value) << shift) & mask);
        }
    }
}

/// La puce d'échantillons complète.
pub struct Upd7751 {
    pub cpu: Mcs48,
    pub board: Board7751,
    /// Instant atteint par le CPU.
    pub time: Tick,
    /// Ligne RESET maintenue (CT bit 0 à 0).
    pub reset_held: bool,
}

impl Upd7751 {
    /// `program` : ROM interne de 1 Kio ; `data` : ROMs d'échantillons.
    /// Un programme vide donne une puce muette (jeux sans 7751).
    pub fn new(program: &[u8], data: Vec<u8>) -> Self {
        Self {
            cpu: Mcs48::new(program),
            board: Board7751 {
                i8243: I8243::new(),
                command: 0,
                rom_addr: 0,
                dac: 0x80,
                data,
            },
            time: 0,
            reset_held: true,
        }
    }
}

impl Upd7751 {
    pub fn save_state(&self) -> Upd7751State {
        Upd7751State {
            cpu: self.cpu.clone(),
            board: self.board.clone(),
            time: self.time,
            reset_held: self.reset_held,
        }
    }

    /// Restaure l'état en conservant les ROMs de la puce.
    pub fn load_state(&mut self, mut state: Upd7751State) {
        state.cpu.rom = std::mem::take(&mut self.cpu.rom);
        state.board.data = std::mem::take(&mut self.board.data);
        self.cpu = state.cpu;
        self.board = state.board;
        self.time = state.time;
        self.reset_held = state.reset_held;
    }
}

impl SampleChip16A for Upd7751 {
    fn command(&mut self, data: u8) {
        let banks = self.board.data.len() / 0x8000;
        let mut addr = self.board.rom_addr & 0x3fff;
        addr |= u32::from(data & 0x01) << 14;
        // sélections de ROM actives à 0, ajoutées par OU
        for (bank, bit) in [0x02_u8, 0x04, 0x08, 0x10].into_iter().enumerate() {
            if data & bit == 0 && banks > bank {
                addr |= 0x8000 * bank as u32;
            }
        }
        self.board.rom_addr = addr;
        self.board.command = data >> 5;
    }

    fn ym_ct(&mut self, ct: u8) {
        let hold = ct & 0x01 == 0;
        if hold && !self.reset_held {
            // PORT-NOTE : MAME remet aussi P1 à 0xFF ; le DAC garde ici sa dernière valeur.
            self.cpu.reset();
            self.board.i8243.p2_w(0x0f);
        }
        self.reset_held = hold;
        self.cpu.set_irq(ct & 0x02 == 0);
    }

    fn advance_to(&mut self, t: Tick) {
        if self.reset_held || self.cpu.rom.is_empty() {
            self.time = self.time.max(t);
            return;
        }
        while self.time + CLOCK_16A.mcu_cycle <= t {
            let cycles = self.cpu.step(&mut self.board);
            self.time += Tick::from(cycles) * CLOCK_16A.mcu_cycle;
        }
    }

    fn dac(&self) -> u8 {
        self.board.dac
    }

    fn reset(&mut self) {
        let program = std::mem::take(&mut self.cpu.rom);
        let data = std::mem::take(&mut self.board.data);
        *self = Self::new(&program, data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chip(program: &[u8]) -> Upd7751 {
        let mut data = vec![0u8; 0x20000];
        data[0x0123] = 0x5a;
        Upd7751::new(program, data)
    }

    #[test]
    fn command_selects_bank_and_a14() {
        let mut c = chip(&[0]);
        c.command(0xa0 | 0x1d);
        assert_eq!((c.board.command, c.board.rom_addr), (5, 0x4000));
        // bit 2 à 0 : banque 1 ; A14 = 0
        c.board.rom_addr = 0;
        c.command(0x1a);
        assert_eq!(c.board.rom_addr, 0x8000);
    }

    #[test]
    fn missing_bank_is_ignored() {
        let mut c = Upd7751::new(&[0], vec![0; 0x8000]);
        c.command(0x00);
        assert_eq!(c.board.rom_addr, 0);
    }

    #[test]
    fn held_in_reset_does_not_run() {
        // MOV A,#0x11 ; OUTL P1,A
        let mut c = chip(&[0x23, 0x11, 0x39]);
        c.ym_ct(0);
        c.advance_to(1000 * CLOCK_16A.mcu_cycle);
        assert_eq!((c.dac(), c.cpu.pc), (0x80, 0));
        assert_eq!(c.time, 1000 * CLOCK_16A.mcu_cycle);
        c.ym_ct(3);
        c.advance_to(c.time + 4 * CLOCK_16A.mcu_cycle);
        assert_eq!(c.dac(), 0x11);
        c.ym_ct(2);
        assert_eq!(c.cpu.pc, 0);
    }

    #[test]
    fn expander_builds_address_and_bus_reads_data() {
        // MOV A,#3 ; MOVD P4,A ; MOV A,#2 ; MOVD P5,A ; MOV A,#1 ; MOVD P6,A ; INS A,BUS ; OUTL P1,A
        let program = [
            0x23, 3, 0x3c, 0x23, 2, 0x3d, 0x23, 1, 0x3e, 0x08, 0x39, 0x00,
        ];
        let mut c = chip(&program);
        c.ym_ct(3);
        c.advance_to(20 * CLOCK_16A.mcu_cycle);
        assert_eq!((c.board.rom_addr, c.dac()), (0x0123, 0x5a));
    }

    #[test]
    fn ct_bit1_low_requests_interrupt() {
        let mut c = chip(&[0]);
        c.ym_ct(1);
        assert!(c.cpu.irq_state);
        c.ym_ct(3);
        assert!(!c.cpu.irq_state);
    }

    #[test]
    fn p2_input_carries_command() {
        let mut c = chip(&[0]);
        c.command(0xa0 | 0x1f);
        assert_eq!(c.board.p2_in(), 0xdf);
    }

    /// Séquence relevée sur le Z80 de Shinobi : reset, commande, impulsion INT.
    #[test]
    #[ignore] // ROMs requises
    fn shinobi_sample_drives_the_dac() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let cfg = s16_cart::config::Config::load(&root.join("s16.toml")).expect("s16.toml");
        let game = s16_cart::game::load_game(&cfg, "shinobi").expect("ROMs de shinobi");
        let mut c = Upd7751::new(&game.upd7751, game.upd7751data);
        let ms = CLOCK_16A.tick_hz / 1000;
        let mut t = 0;
        let mut run = |c: &mut Upd7751, ticks: Tick| {
            t += ticks;
            c.advance_to(t);
        };
        c.ym_ct(2);
        run(&mut c, ms / 20);
        c.ym_ct(3);
        run(&mut c, 10 * ms);
        c.command(0xdc);
        c.ym_ct(1);
        run(&mut c, ms / 20);
        c.ym_ct(3);
        let mut values = std::collections::BTreeSet::new();
        for _ in 0..2000 {
            run(&mut c, ms / 10);
            values.insert(c.dac());
        }
        assert!(values.len() >= 16, "{} valeurs de DAC", values.len());
    }

    #[test]
    fn reset_returns_to_power_on() {
        let mut c = chip(&[0x23, 0x11, 0x39]);
        c.ym_ct(3);
        c.advance_to(10 * CLOCK_16A.mcu_cycle);
        c.reset();
        assert_eq!((c.dac(), c.time, c.reset_held), (0x80, 0, true));
        assert_eq!(c.cpu.rom, [0x23, 0x11, 0x39]);
    }
}
