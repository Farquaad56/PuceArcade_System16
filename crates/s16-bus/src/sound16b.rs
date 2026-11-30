// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Carte son System 16B : Z80 5 MHz, YM2151 et uPD7759 (T710).
//! Port de segas16b.cpp `sound_map`, `sound_portmap`, `upd7759_control_w`.
//! spec: docs/spec/04-system16b.md §Z80, §Contrôle uPD7759, §Mixage

use s16_common::clock::{Tick, CLOCK_16B};
use s16_upd7759::Upd7759;
use s16_ym2151::clocked::ClockedYm2151;
use serde::{Deserialize, Serialize};

use crate::map16b::RomBoard16B;
use crate::mc8123;
use crate::soundboard::SoundIo;

/// Début des banques dans la région du Z80.
const BANKS_START: usize = 0x1_0000;

/// État sauvegardé de la carte (sans la ROM).
#[derive(Serialize, Deserialize)]
pub struct Sound16BState {
    pub ym: ClockedYm2151,
    pub upd: Upd7759,
    pub ram: Vec<u8>,
    latch: u8,
    irq: bool,
    ack: bool,
    bank: usize,
    upd_clocks: u64,
    nmi_ticks: u8,
    out: Vec<f32>,
}

pub struct Sound16B {
    pub rom: Vec<u8>,
    /// Z80 MC-8123 : instructions en clair de la ROM fixe (vide sinon).
    opcodes: Vec<u8>,
    pub rom_board: RomBoard16B,
    pub ram: [u8; 0x800],
    pub ym: ClockedYm2151,
    pub upd: Upd7759,
    /// Octet envoyé par le 68000, et demande INT (le « pbf » du mapper).
    pub latch: u8,
    pub irq: bool,
    /// Le Z80 a lu le latch : l'hôte retire la demande du mapper.
    pub ack: bool,
    /// Début de la banque visible en 0x8000, dans la région.
    pub bank: usize,
    upd_clocks: u64,
    /// Ticks Z80 pendant lesquels la ligne NMI reste active.
    nmi_ticks: u8,
    out: Vec<f32>,
}

/// Décalage de banque (avant le modulo) choisi par le registre de contrôle.
fn bank_offset(board: RomBoard16B, data: u8) -> usize {
    let d = usize::from(data);
    match board {
        RomBoard16B::B5358 | RomBoard16B::B5358Small => {
            // bits 2 à 5 : sélection de la ROM, active à 0 ; la dernière gagne
            let rom = (2..=5).rev().find(|b| d & (1 << b) == 0);
            rom.map_or(0, |b| (b - 2) * 0x1_0000) + (d & 3) * 0x4000
        }
        RomBoard16B::B5521 => ((d & 8) >> 3) * 0x2_0000 + (d & 7) * 0x4000,
        RomBoard16B::B5797 => {
            ((d & 8) >> 3) * 0x4_0000 + ((d & 0x10) >> 4) * 0x2_0000 + (d & 7) * 0x4000
        }
    }
}

impl Sound16BState {
    /// L'horloge du uPD7759 suit-elle l'instant `now` ? Un grand retard ferait boucler la carte.
    pub fn is_coherent(&self, now: Tick) -> bool {
        self.upd_clocks.abs_diff(now / CLOCK_16B.upd) <= 0x4000
    }
}

impl Sound16B {
    pub fn new(rom: Vec<u8>, rom_board: RomBoard16B) -> Self {
        Self {
            rom,
            opcodes: Vec::new(),
            rom_board,
            ram: [0; 0x800],
            ym: ClockedYm2151::new(),
            upd: Upd7759::new(),
            latch: 0,
            irq: false,
            ack: false,
            bank: BANKS_START,
            upd_clocks: 0,
            nmi_ticks: 0,
            out: Vec::new(),
        }
    }

    /// Z80 MC-8123 : déchiffre la ROM fixe avec sa clé.
    pub fn use_mc8123(&mut self, key: &[u8]) {
        self.opcodes = mc8123::decode(&mut self.rom, key);
    }

    /// RESET de la carte.
    pub fn reset(&mut self) {
        let opcodes = std::mem::take(&mut self.opcodes);
        *self = Self::new(std::mem::take(&mut self.rom), self.rom_board);
        self.opcodes = opcodes;
    }

    fn advance_upd(&mut self, now: Tick) {
        let target = now / CLOCK_16B.upd;
        if target > self.upd_clocks {
            self.upd.advance_clocks((target - self.upd_clocks) as u32);
            self.upd_clocks = target;
            self.latch_drq();
        }
    }

    /// Chaque montée de DRQ donne une impulsion NMI.
    fn latch_drq(&mut self) {
        if self.upd.drq_rising() {
            self.nmi_ticks = 2;
        }
    }

    /// Avance la carte jusqu'à `now` : uPD7759, YM2151 et mixage des échantillons.
    pub fn advance(&mut self, now: Tick) {
        let target = now / CLOCK_16B.ym;
        while self.ym.next_sample_clock() <= target {
            let sample_clock = self.ym.next_sample_clock();
            self.ym.advance_to(sample_clock);
            self.advance_upd(sample_clock * CLOCK_16B.ym);
            for s in self.ym.take_samples() {
                self.mix(s);
            }
        }
        self.ym.advance_to(target);
        self.advance_upd(now);
    }

    /// Mixage spec 04 : YM mono + uPD7759, écrêté à [-1, 1].
    fn mix(&mut self, s: [i32; 2]) {
        let ym = (s[0] + s[1]) as f32 / 32768.0 * 0.43;
        let speech = (self.upd.output() * 128) as f32 / 32768.0 * 0.48;
        self.out.push((ym + speech).clamp(-1.0, 1.0));
    }

    /// Échantillons mixés accumulés.
    pub fn take_audio(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.out)
    }

    /// `upd7759_control_w` : MD (bit 7 inversé) PUIS /RESET (bit 6), et banque.
    fn control_write(&mut self, data: u8) {
        let size = self.rom.len().saturating_sub(BANKS_START);
        if size == 0 {
            return;
        }
        self.upd.md_w(data & 0x80 == 0);
        self.upd.reset_w(data & 0x40 != 0);
        self.latch_drq();
        self.bank = BANKS_START + bank_offset(self.rom_board, data) % size;
    }

    /// Octet de la ROM, de la banque ou de la RAM, sans effet de bord ; 0xFF ailleurs.
    pub fn peek(&self, addr: u16) -> u8 {
        let rom = |i: usize| self.rom.get(i).copied().unwrap_or(0xFF);
        match addr {
            0x0000..=0x7FFF => rom(usize::from(addr)),
            0x8000..=0xDFFF => rom(self.bank + usize::from(addr - 0x8000)),
            0xF800..=0xFFFF => self.ram[usize::from(addr - 0xF800)],
            _ => 0xFF,
        }
    }

    /// `pread` : rend le latch et retire la demande INT.
    fn read_latch(&mut self) -> u8 {
        self.irq = false;
        self.ack = true;
        self.latch
    }

    pub fn save_state(&self) -> Sound16BState {
        Sound16BState {
            ym: self.ym.clone(),
            upd: self.upd.clone(),
            ram: self.ram.to_vec(),
            latch: self.latch,
            irq: self.irq,
            ack: self.ack,
            bank: self.bank,
            upd_clocks: self.upd_clocks,
            nmi_ticks: self.nmi_ticks,
            out: self.out.clone(),
        }
    }

    /// Applique un état dont la taille de RAM a été vérifiée par l'appelant.
    pub fn load_state(&mut self, state: Sound16BState) {
        self.ym = state.ym;
        self.upd = state.upd;
        self.ram.copy_from_slice(&state.ram);
        self.latch = state.latch;
        self.irq = state.irq;
        self.ack = state.ack;
        self.bank = state.bank;
        self.upd_clocks = state.upd_clocks;
        self.nmi_ticks = state.nmi_ticks;
        self.out = state.out;
    }
}

impl SoundIo for Sound16B {
    fn mem_read(&mut self, addr: u16) -> u8 {
        match addr {
            0xE800 => self.read_latch(),
            _ => self.peek(addr),
        }
    }

    fn opcode_read(&mut self, addr: u16) -> u8 {
        match self.opcodes.get(usize::from(addr)) {
            Some(&byte) => byte,
            None => self.mem_read(addr),
        }
    }

    fn mem_write(&mut self, addr: u16, val: u8) {
        if addr >= 0xF800 {
            self.ram[usize::from(addr - 0xF800)] = val;
        }
    }

    fn io_read(&mut self, port: u16) -> u8 {
        match port & 0xC0 {
            0x00 => self.ym.read(port as u8),
            0x80 => self.upd.busy_r() << 7,
            0xC0 => self.read_latch(),
            _ => 0xFF,
        }
    }

    fn io_write(&mut self, port: u16, val: u8) {
        match port & 0xC0 {
            0x00 => self.ym.write(port as u8, val),
            0x40 => self.control_write(val),
            0x80 => self.upd.port_w(val),
            _ => {}
        }
    }

    fn nmi_line(&mut self) -> bool {
        let active = self.nmi_ticks > 0;
        self.nmi_ticks = self.nmi_ticks.saturating_sub(1);
        active
    }

    fn int_line(&mut self) -> bool {
        self.irq
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Région de 0x50000 octets dont chaque octet vaut son numéro de bloc de 16 Ko.
    fn sound(board: RomBoard16B) -> Sound16B {
        let rom = (0..0x5_0000).map(|i| (i / 0x4000) as u8).collect();
        Sound16B::new(rom, board)
    }

    #[test]
    fn bank_at_reset() {
        let mut s = sound(RomBoard16B::B5358);
        assert_eq!(s.bank, 0x1_0000);
        assert_eq!(s.mem_read(0x8000), 4);
        assert_eq!(s.mem_read(0x0000), 0);
        assert_eq!(s.mem_read(0xE000), 0xFF);
    }

    #[test]
    fn bank_5358() {
        let mut s = sound(RomBoard16B::B5358);
        s.io_write(0x40, 0xF6);
        assert_eq!(s.bank, 0x1_0000 + 0x1_8000);
        assert_eq!(s.mem_read(0x8000), 10);
        // plusieurs bits à 0 : la ROM de plus haut rang gagne
        assert_eq!(bank_offset(RomBoard16B::B5358, 0xC0), 0x3_0000);
        assert_eq!(bank_offset(RomBoard16B::B5358, 0xFF), 0xC000);
    }

    #[test]
    fn mc8123_gives_two_views_of_the_fixed_rom() {
        use crate::mc8123::decrypt;
        let mut s = sound(RomBoard16B::B5358);
        let key: Vec<u8> = (0..0x2000usize).map(|i| (i * 37) as u8).collect();
        let clear = s.rom[0x4100];
        s.ram[0] = 0x5A;
        s.use_mc8123(&key);
        for _ in 0..2 {
            assert_eq!(s.mem_read(0x4100), decrypt(&key, 0x4100, clear, false));
            assert_eq!(s.opcode_read(0x4100), decrypt(&key, 0x4100, clear, true));
            // les banques et la RAM ne sont pas chiffrées
            assert_eq!(s.opcode_read(0x8000), 4);
            s.reset(); // le RESET garde la ROM déchiffrée
            s.ram[0] = 0x5A;
        }
        assert_eq!(s.opcode_read(0xF800), 0x5A);
    }

    #[test]
    fn bank_5521() {
        let mut s = sound(RomBoard16B::B5521);
        s.io_write(0x7F, 0x0B);
        assert_eq!(s.bank, 0x1_0000 + 0x2_C000);
    }

    #[test]
    fn latch_and_interrupt() {
        let mut s = sound(RomBoard16B::B5358);
        s.latch = 0x42;
        s.irq = true;
        assert!(s.int_line());
        assert_eq!(s.mem_read(0xE800), 0x42);
        assert!(!s.int_line() && s.ack);
        s.irq = true;
        assert_eq!(s.io_read(0xC0), 0x42);
        assert!(!s.irq);
    }

    #[test]
    fn idle_chip_reports_busy_bit() {
        let mut s = sound(RomBoard16B::B5358);
        assert_eq!(s.io_read(0x80), 0x80);
    }

    #[test]
    fn drq_pulses_the_nmi() {
        let mut s = sound(RomBoard16B::B5358);
        // bit 7 : MD bas (démarrage), bit 6 : reset relâché
        s.io_write(0x40, 0xC0);
        assert_eq!(s.io_read(0x80), 0, "occupée");
        s.advance(69 * CLOCK_16B.upd);
        assert!(!s.nmi_line());
        s.advance(70 * CLOCK_16B.upd);
        assert!(s.nmi_line() && s.nmi_line());
        assert!(!s.nmi_line());
    }

    #[test]
    fn one_second_gives_62500_samples() {
        let mut s = sound(RomBoard16B::B5358);
        s.advance(CLOCK_16B.tick_hz);
        assert!((62_499..=62_501).contains(&s.take_audio().len()));
    }

    /// Le uPD7759 s'entend dans le mixage : silence YM, échantillon ADPCM non nul.
    #[test]
    fn speech_is_mixed() {
        let mut s = sound(RomBoard16B::B5358);
        s.io_write(0x40, 0xC0);
        let mut bytes = [0x20, 0xFF, 0, 0, 0, 0x9F, 1, 0x77, 0x3F].into_iter();
        let mut now = 0;
        for _ in 0..4000 {
            now += CLOCK_16B.upd;
            s.advance(now);
            if s.nmi_ticks > 0 {
                s.nmi_ticks = 0;
                if let Some(b) = bytes.next() {
                    s.io_write(0x80, b);
                }
            }
        }
        let peak = s.take_audio().into_iter().fold(0.0f32, f32::max);
        assert!(
            (peak - 29.0 * 128.0 / 32768.0 * 0.48).abs() < 1e-6,
            "{peak}"
        );
    }
}
