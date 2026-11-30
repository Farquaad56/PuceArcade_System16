// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Carte son System 18 : Z80 8 MHz, deux YM3438 et un RF5C68 (T916).
//! Port de segas18.cpp `sound_map`, `sound_portmap`, `soundbank_w`.
//! spec: docs/spec/06-system18.md §Son

use s16_common::clock::{Tick, CLOCK_18};
use s16_ym3438::clocked::ClockedYm3438;
use serde::{Deserialize, Serialize};

use crate::rf5c68::Rf5c68;
use crate::soundboard::SoundIo;

/// Taille de la région du Z80.
pub const SOUND_ROM_LEN: usize = 0x20_0000;
/// Ticks entre deux échantillons du RF5C68 (384 horloges à 10 MHz, le diviseur du 68000).
const PCM_PERIOD: Tick = 384 * CLOCK_18.m68k;

/// État sauvegardé de la carte (sans la ROM).
#[derive(Serialize, Deserialize)]
pub struct Sound18State {
    pub ym: [ClockedYm3438; 2],
    pub pcm: Rf5c68,
    pub ram: Vec<u8>,
    latch: u8,
    irq: bool,
    ack: bool,
    bank: u8,
    pcm_samples: u64,
    pcm_out: [i16; 2],
    out: Vec<f32>,
}

impl Sound18State {
    /// Les mémoires ont les bonnes tailles et le RF5C68 suit l'instant `now`
    /// (un grand retard ferait boucler la carte).
    pub fn is_coherent(&self, now: Tick) -> bool {
        self.ram.len() == 0x2000
            && self.pcm.ram.len() == 0x1_0000
            && self.pcm_samples.abs_diff(now / PCM_PERIOD) <= 0x100
    }
}

pub struct Sound18 {
    pub rom: Vec<u8>,
    pub ram: Vec<u8>,
    pub ym: [ClockedYm3438; 2],
    pub pcm: Rf5c68,
    /// Octet envoyé par le 68000, et demande NMI (le « pbf » du mapper).
    pub latch: u8,
    pub irq: bool,
    /// Le Z80 a lu le latch : l'hôte retire la demande du mapper.
    pub ack: bool,
    /// Octet écrit par le Z80 vers le 68000 (`pwrite`), à recopier dans le mapper.
    pub reply: Option<u8>,
    /// Banque de 8 Ko visible en 0xA000.
    pub bank: u8,
    pcm_samples: u64,
    pcm_out: [i16; 2],
    out: Vec<f32>,
}

impl Sound18 {
    pub fn new(rom: Vec<u8>) -> Self {
        Self {
            rom,
            ram: vec![0; 0x2000],
            ym: [ClockedYm3438::new(), ClockedYm3438::new()],
            pcm: Rf5c68::new(),
            latch: 0,
            irq: false,
            ack: false,
            reply: None,
            bank: 0,
            pcm_samples: 0,
            pcm_out: [0, 0],
            out: Vec::new(),
        }
    }

    /// RESET de la carte.
    pub fn reset(&mut self) {
        *self = Self::new(std::mem::take(&mut self.rom));
    }

    fn advance_pcm(&mut self, now: Tick) {
        while (self.pcm_samples + 1) * PCM_PERIOD <= now {
            self.pcm_out = self.pcm.sample();
            self.pcm_samples += 1;
        }
    }

    /// Avance la carte jusqu'à `now` : RF5C68, les deux YM3438 et mixage.
    pub fn advance(&mut self, now: Tick) {
        let target = now / CLOCK_18.ym;
        while self.ym[0].next_sample_clock() <= target {
            let clock = self.ym[0].next_sample_clock();
            for chip in &mut self.ym {
                chip.advance_to(clock);
            }
            self.advance_pcm(clock * CLOCK_18.ym);
            self.mix();
        }
        for chip in &mut self.ym {
            chip.advance_to(target);
        }
        self.advance_pcm(now);
    }

    /// Un échantillon mono : les quatre sorties FM à 0,40, les deux du PCM à 1.
    fn mix(&mut self) {
        let fm: i32 = self
            .ym
            .iter_mut()
            .flat_map(|chip| chip.take_samples())
            .map(|[left, right]| left + right)
            .sum();
        let pcm = i32::from(self.pcm_out[0]) + i32::from(self.pcm_out[1]);
        let value = (0.40 * fm as f32 + pcm as f32) / 32768.0;
        self.out.push(value.clamp(-1.0, 1.0));
    }

    /// Échantillons mixés accumulés.
    pub fn take_audio(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.out)
    }

    /// Octet de la ROM, de la banque ou de la RAM, sans effet de bord ; 0xFF ailleurs.
    pub fn peek(&self, addr: u16) -> u8 {
        let rom = |i: usize| self.rom.get(i).copied().unwrap_or(0xFF);
        match addr {
            0x0000..=0x9FFF => rom(usize::from(addr)),
            0xA000..=0xBFFF => rom(usize::from(self.bank) * 0x2000 + usize::from(addr - 0xA000)),
            0xC000..=0xDFFF => self.pcm.read(addr - 0xC000),
            0xE000..=0xFFFF => self.ram[usize::from(addr - 0xE000)],
        }
    }

    pub fn save_state(&self) -> Sound18State {
        Sound18State {
            ym: self.ym.clone(),
            pcm: self.pcm.clone(),
            ram: self.ram.clone(),
            latch: self.latch,
            irq: self.irq,
            ack: self.ack,
            bank: self.bank,
            pcm_samples: self.pcm_samples,
            pcm_out: self.pcm_out,
            out: self.out.clone(),
        }
    }

    /// Applique un état vérifié par `Sound18State::is_coherent`.
    pub fn load_state(&mut self, state: Sound18State) {
        self.ym = state.ym;
        self.pcm = state.pcm;
        self.ram = state.ram;
        self.latch = state.latch;
        self.irq = state.irq;
        self.ack = state.ack;
        self.reply = None;
        self.bank = state.bank;
        self.pcm_samples = state.pcm_samples;
        self.pcm_out = state.pcm_out;
        self.out = state.out;
    }
}

impl SoundIo for Sound18 {
    fn mem_read(&mut self, addr: u16) -> u8 {
        self.peek(addr)
    }

    fn mem_write(&mut self, addr: u16, val: u8) {
        match addr {
            0xC000..=0xDFFF => self.pcm.write(addr - 0xC000, val),
            0xE000..=0xFFFF => self.ram[usize::from(addr - 0xE000)] = val,
            _ => {}
        }
    }

    fn io_read(&mut self, port: u16) -> u8 {
        match port & 0xFF {
            0x80..=0x8F => self.ym[0].read(port as u8 & 3),
            0x90..=0x9F => self.ym[1].read(port as u8 & 3),
            0xC0..=0xDF => {
                // `pread` : rend le latch et retire la demande
                self.irq = false;
                self.ack = true;
                self.latch
            }
            _ => 0xFF,
        }
    }

    fn io_write(&mut self, port: u16, val: u8) {
        match port & 0xFF {
            0x80..=0x8F => self.ym[0].write(port as u8 & 3, val),
            0x90..=0x9F => self.ym[1].write(port as u8 & 3, val),
            0xA0..=0xBF => self.bank = val,
            0xC0..=0xDF => self.reply = Some(val),
            _ => {}
        }
    }

    fn nmi_line(&mut self) -> bool {
        self.irq
    }

    /// Seul le premier YM3438 est câblé sur INT.
    fn int_line(&mut self) -> bool {
        self.ym[0].irq()
    }
}

#[cfg(test)]
#[path = "sound18_tests.rs"]
mod tests;
