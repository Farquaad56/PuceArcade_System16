// license:BSD-3-Clause
// copyright-holders:Juergen Buchmueller, Mike Balfour, Howie Cohen, Olivier Galibert, Aaron Giles
//! Machine d'états du uPD7759 en mode esclave (T708) — port de upd7759.cpp `advance_state`.
//!
//! PORT-NOTE : seul le mode esclave est porté ; chaque lecture de la ROM interne du mode
//! autonome est remplacée par le dernier octet écrit sur le port (`fifo_in`).

use serde::{Deserialize, Serialize};

use crate::Upd7759;

/// États, aux noms de upd7759.h (sans le préfixe STATE_).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    #[default]
    Idle,
    DropDrq,
    Start,
    FirstReq,
    LastSample,
    Dummy1,
    AddrMsb,
    AddrLsb,
    Dummy2,
    BlockHeader,
    NibbleCount,
    NibbleMsn,
    NibbleLsn,
}

/// Registres de la machine d'états.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regs {
    pub state: State,
    pub clocks_left: i32,
    pub nibbles_left: u16,
    pub repeat_count: u8,
    pub post_drq_state: State,
    pub post_drq_clocks: i32,
    pub req_sample: u8,
    pub last_sample: u8,
    pub block_header: u8,
    pub sample_rate: u8,
    pub first_valid_header: bool,
    pub offset: u32,
    pub repeat_offset: u32,
    pub adpcm_data: u8,
}

impl Upd7759 {
    /// Termine l'état courant : prépare le suivant et sa durée en horloges.
    pub(crate) fn advance_state(&mut self) {
        match self.regs.state {
            State::Idle => self.regs.clocks_left = 4,
            State::DropDrq => {
                self.drq = false;
                self.regs.clocks_left = self.regs.post_drq_clocks;
                self.regs.state = self.regs.post_drq_state;
            }
            State::Start
            | State::FirstReq
            | State::LastSample
            | State::Dummy1
            | State::AddrMsb
            | State::AddrLsb
            | State::Dummy2 => self.advance_preamble(),
            State::BlockHeader => self.block_header(),
            State::NibbleCount => {
                self.regs.nibbles_left = u16::from(self.fifo_in) + 1;
                self.request(36, State::NibbleMsn);
            }
            State::NibbleMsn => {
                self.regs.adpcm_data = self.fifo_in;
                self.adpcm.update(self.regs.adpcm_data >> 4);
                self.drq = true;
                self.next_nibble(State::NibbleLsn);
            }
            State::NibbleLsn => {
                self.adpcm.update(self.regs.adpcm_data & 15);
                self.next_nibble(State::NibbleMsn);
            }
        }
        // DRQ ne dure que 21 horloges avant l'état prévu
        if self.drq {
            self.regs.post_drq_state = self.regs.state;
            self.regs.post_drq_clocks = self.regs.clocks_left - 21;
            self.regs.state = State::DropDrq;
            self.regs.clocks_left = 21;
        }
    }

    /// Demande un octet puis passe à `next` après `clocks` horloges.
    fn request(&mut self, clocks: i32, next: State) {
        self.drq = true;
        self.regs.clocks_left = clocks;
        self.regs.state = next;
    }

    /// Début d'échantillon : les six demandes avant le premier en-tête de bloc.
    fn advance_preamble(&mut self) {
        match self.regs.state {
            State::Start => {
                self.regs.req_sample = 0x10;
                self.regs.clocks_left = 70;
                self.regs.state = State::FirstReq;
            }
            State::FirstReq => self.request(44, State::LastSample),
            State::LastSample => {
                self.regs.last_sample = self.fifo_in;
                let next = if self.regs.req_sample > self.regs.last_sample {
                    State::Idle
                } else {
                    State::Dummy1
                };
                self.request(28, next);
            }
            State::Dummy1 => self.request(32, State::AddrMsb),
            State::AddrMsb => {
                self.regs.offset = u32::from(self.fifo_in) << 9;
                self.request(44, State::AddrLsb);
            }
            State::AddrLsb => {
                self.regs.offset |= u32::from(self.fifo_in) << 1;
                self.request(36, State::Dummy2);
            }
            _ => {
                self.regs.offset = self.regs.offset.wrapping_add(1);
                self.regs.first_valid_header = false;
                self.request(36, State::BlockHeader);
            }
        }
    }

    fn block_header(&mut self) {
        if self.regs.repeat_count != 0 {
            self.regs.repeat_count -= 1;
            self.regs.offset = self.regs.repeat_offset;
        }
        let header = self.fifo_in;
        self.regs.block_header = header;
        self.drq = true;
        let low = header & 0x3F;
        let (clocks, next) = match header & 0xC0 {
            // silence ; un 0x00 après un en-tête valide termine l'échantillon
            0x00 => {
                let end = header == 0 && self.regs.first_valid_header;
                self.adpcm = Default::default();
                let next = if end { State::Idle } else { State::BlockHeader };
                (1024 * (i32::from(low) + 1), next)
            }
            // 256 quartets
            0x40 => {
                self.regs.sample_rate = low + 1;
                self.regs.nibbles_left = 256;
                (36, State::NibbleMsn)
            }
            // nombre de quartets donné par l'octet suivant
            0x80 => {
                self.regs.sample_rate = low + 1;
                (36, State::NibbleCount)
            }
            // boucle de répétition
            _ => {
                self.regs.repeat_count = (header & 7) + 1;
                self.regs.repeat_offset = self.regs.offset;
                (36, State::BlockHeader)
            }
        };
        self.regs.clocks_left = clocks;
        self.regs.state = next;
        if header != 0 {
            self.regs.first_valid_header = true;
        }
    }

    fn next_nibble(&mut self, same_block: State) {
        self.regs.clocks_left = i32::from(self.regs.sample_rate) * 4;
        self.regs.nibbles_left = self.regs.nibbles_left.wrapping_sub(1);
        self.regs.state = if self.regs.nibbles_left == 0 {
            State::BlockHeader
        } else {
            same_block
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chip(state: State) -> Upd7759 {
        let mut c = Upd7759::new();
        c.regs.state = state;
        c
    }

    fn snapshot(c: &Upd7759) -> (bool, State, i32) {
        (c.drq, c.regs.state, c.regs.clocks_left)
    }

    #[test]
    fn start_sequence() {
        let mut c = chip(State::Start);
        c.advance_state();
        assert_eq!(snapshot(&c), (false, State::FirstReq, 70));
        c.advance_state();
        assert_eq!(snapshot(&c), (true, State::DropDrq, 21));
        assert_eq!(
            (c.regs.post_drq_state, c.regs.post_drq_clocks),
            (State::LastSample, 23)
        );
        c.advance_state();
        assert_eq!(snapshot(&c), (false, State::LastSample, 23));
    }

    /// Avance d'un état qui demande un octet, puis passe la chute de DRQ.
    fn feed(c: &mut Upd7759, byte: u8) -> (State, i32) {
        c.fifo_in = byte;
        c.advance_state();
        assert_eq!(c.regs.state, State::DropDrq);
        let total = c.regs.post_drq_clocks + 21;
        c.advance_state();
        (c.regs.state, total)
    }

    #[test]
    fn preamble_loads_the_offset() {
        let mut c = chip(State::LastSample);
        c.regs.req_sample = 0x10;
        assert_eq!(feed(&mut c, 0x10), (State::Dummy1, 28));
        assert_eq!(feed(&mut c, 0), (State::AddrMsb, 32));
        assert_eq!(feed(&mut c, 0x12), (State::AddrLsb, 44));
        assert_eq!(feed(&mut c, 0x34), (State::Dummy2, 36));
        assert_eq!(c.regs.offset, 0x2468);
        assert_eq!(feed(&mut c, 0), (State::BlockHeader, 36));
        assert_eq!(c.regs.offset, 0x2469);
    }

    #[test]
    fn last_sample_below_request_stops() {
        let mut c = chip(State::LastSample);
        c.regs.req_sample = 0x10;
        assert_eq!(feed(&mut c, 0x0F), (State::Idle, 28));
    }

    #[test]
    fn silence_then_end_marker() {
        let mut c = chip(State::BlockHeader);
        c.adpcm.sample = 100;
        assert_eq!(feed(&mut c, 0x01), (State::BlockHeader, 2048));
        assert_eq!(c.adpcm.sample, 0);
        assert_eq!(feed(&mut c, 0x00), (State::Idle, 1024));
        // un 0x00 sans en-tête valide avant lui est un silence ordinaire
        let mut c = chip(State::BlockHeader);
        assert_eq!(feed(&mut c, 0x00), (State::BlockHeader, 1024));
    }

    #[test]
    fn counted_block_plays_two_nibbles_per_byte() {
        let mut c = chip(State::BlockHeader);
        assert_eq!(feed(&mut c, 0x84), (State::NibbleCount, 36));
        assert_eq!(c.regs.sample_rate, 5);
        assert_eq!(feed(&mut c, 1), (State::NibbleMsn, 36));
        assert_eq!(c.regs.nibbles_left, 2);
        assert_eq!(feed(&mut c, 0x77), (State::NibbleLsn, 20));
        assert_eq!(c.adpcm.sample, 10);
        c.advance_state();
        assert_eq!(snapshot(&c), (false, State::BlockHeader, 20));
        assert_eq!(c.adpcm.sample, 29);
    }

    #[test]
    fn long_block_and_repeat() {
        let mut c = chip(State::BlockHeader);
        assert_eq!(feed(&mut c, 0x40), (State::NibbleMsn, 36));
        assert_eq!(c.regs.nibbles_left, 256);
        let mut c = chip(State::BlockHeader);
        c.regs.offset = 77;
        assert_eq!(feed(&mut c, 0xC2), (State::BlockHeader, 36));
        assert_eq!((c.regs.repeat_count, c.regs.repeat_offset), (3, 77));
        c.regs.offset = 99;
        feed(&mut c, 0x01);
        assert_eq!((c.regs.repeat_count, c.regs.offset), (2, 77));
    }
}
