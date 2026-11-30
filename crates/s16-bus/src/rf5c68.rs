// license:BSD-3-Clause
// copyright-holders:Olivier Galibert,Aaron Giles
//! PCM Ricoh RF5C68 : 8 voies, un échantillon toutes les 384 horloges.
//! Port de ref/mame-sound/rf5c68.cpp.
//!
//! PORT-NOTE : sans le signal de fin d'échantillon (non branché sur System 18).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Channel {
    enable: bool,
    env: u8,
    pan: u8,
    start: u8,
    /// Adresse en virgule fixe, 11 bits de fraction.
    addr: u32,
    step: u16,
    loopst: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rf5c68 {
    channels: [Channel; 8],
    cbank: u8,
    wbank: u16,
    enable: bool,
    /// RAM d'ondes, 64 Ko.
    pub ram: Vec<u8>,
}

impl Default for Rf5c68 {
    fn default() -> Self {
        Self::new()
    }
}

impl Rf5c68 {
    pub fn new() -> Self {
        Self {
            channels: [Channel::default(); 8],
            cbank: 0,
            wbank: 0,
            enable: false,
            ram: vec![0; 0x1_0000],
        }
    }

    fn ram_address(&self, offset: u16) -> usize {
        usize::from(self.wbank | (offset & 0x0FFF))
    }

    /// Lecture dans la fenêtre 0x0000-0x1FFF : seuls les échantillons sont lisibles.
    pub fn read(&self, offset: u16) -> u8 {
        if offset & 0x1000 == 0 {
            return 0xFF;
        }
        let address = self.ram_address(offset);
        self.ram.get(address).copied().unwrap_or(0xFF)
    }

    pub fn write(&mut self, offset: u16, data: u8) {
        if offset & 0x1000 != 0 {
            let address = self.ram_address(offset);
            if let Some(byte) = self.ram.get_mut(address) {
                *byte = data;
            }
        } else {
            self.register(offset & 0x0F, data);
        }
    }

    fn register(&mut self, register: u16, data: u8) {
        let chan = &mut self.channels[usize::from(self.cbank & 7)];
        let low = |old: u16| (old & 0xFF00) | u16::from(data);
        let high = |old: u16| (old & 0x00FF) | (u16::from(data) << 8);
        match register {
            0 => chan.env = data,
            1 => chan.pan = data,
            2 => chan.step = low(chan.step),
            3 => chan.step = high(chan.step),
            4 => chan.loopst = low(chan.loopst),
            5 => chan.loopst = high(chan.loopst),
            6 => {
                chan.start = data;
                if !chan.enable {
                    chan.addr = u32::from(data) << 19;
                }
            }
            7 => {
                self.enable = data & 0x80 != 0;
                if data & 0x40 != 0 {
                    self.cbank = data & 7;
                } else {
                    self.wbank = u16::from(data & 0x0F) << 12;
                }
            }
            8 => {
                for (i, chan) in self.channels.iter_mut().enumerate() {
                    chan.enable = data & (1 << i) == 0;
                    if !chan.enable {
                        chan.addr = u32::from(chan.start) << 19;
                    }
                }
            }
            _ => {}
        }
    }

    /// Un échantillon stéréo (gauche, droite). Puce coupée : silence et voies figées.
    pub fn sample(&mut self) -> [i16; 2] {
        if !self.enable {
            return [0, 0];
        }
        let mut mix = [0i32; 2];
        for chan in self.channels.iter_mut().filter(|c| c.enable) {
            let fetch = |addr: u32| self.ram.get(((addr >> 11) & 0xFFFF) as usize).copied();
            let mut value = fetch(chan.addr).unwrap_or(0xFF);
            if value == 0xFF {
                chan.addr = u32::from(chan.loopst) << 11;
                value = fetch(chan.addr).unwrap_or(0xFF);
                if value == 0xFF {
                    continue; // boucle sur la marque de fin : voie muette
                }
            }
            chan.addr = chan.addr.wrapping_add(u32::from(chan.step));
            let volumes = [chan.pan & 0x0F, chan.pan >> 4];
            for (total, volume) in mix.iter_mut().zip(volumes) {
                let level = i32::from(volume) * i32::from(chan.env);
                let amount = (i32::from(value & 0x7F) * level) >> 5;
                if value & 0x80 != 0 {
                    *total += amount;
                } else {
                    *total -= amount;
                }
            }
        }
        // sortie sur 10 bits, puis bornage
        mix.map(|v| (v & !0x3F).clamp(-32768, 32767) as i16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started() -> Rf5c68 {
        let mut chip = Rf5c68::new();
        let setup = [
            (7, 0xC0),
            (0, 0xFF),
            (1, 0x0F),
            (2, 0x00),
            (3, 0x08),
            (4, 0),
            (5, 0),
            (6, 0),
            (7, 0x80),
        ];
        for (register, data) in setup {
            chip.write(register, data);
        }
        for (i, byte) in [0x81, 0xFE, 0x7F, 0xFF].into_iter().enumerate() {
            chip.write(0x1000 + i as u16, byte);
        }
        chip.write(8, 0xFE);
        chip
    }

    #[test]
    fn samples_loop_and_keep_their_sign() {
        let mut chip = started();
        let out: Vec<[i16; 2]> = (0..4).map(|_| chip.sample()).collect();
        assert_eq!(out, [[64, 0], [15040, 0], [-15232, 0], [64, 0]]);
    }

    #[test]
    fn disabled_chip_reads_and_mirrors() {
        let mut chip = started();
        chip.write(7, 0x00);
        let before = chip.clone();
        assert_eq!(chip.sample(), [0, 0]);
        assert_eq!(chip, before);
        assert_eq!((chip.read(0), chip.read(0x1000)), (0xFF, 0x81));
        chip.write(0x0FF1, 0xF0);
        assert_eq!(chip.channels[0].pan, 0xF0);
    }

    #[test]
    fn looping_on_the_end_mark_is_silent() {
        let mut chip = started();
        chip.write(7, 0xC0);
        chip.write(4, 3);
        let out: Vec<[i16; 2]> = (0..5).map(|_| chip.sample()).collect();
        assert_eq!(out[3..], [[0, 0], [0, 0]]);
    }
}
