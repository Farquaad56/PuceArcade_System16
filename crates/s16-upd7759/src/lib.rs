// license:BSD-3-Clause
// copyright-holders:Juergen Buchmueller, Mike Balfour, Howie Cohen, Olivier Galibert, Aaron Giles
//! uPD7759 en mode esclave (T707 à T709), tel qu'utilisé par la carte son System 16B.
//! Port de upd7759.cpp. Le temps est compté en horloges de la puce (640 kHz).
//!
//! PORT-NOTE : les écritures de lignes sont immédiates (MAME les synchronise) ; une durée
//! négative après la chute de DRQ (bloc très rapide) vaut zéro, comme le minuteur de MAME.
#![forbid(unsafe_code)]

pub mod adpcm;
pub mod state;

use serde::{Deserialize, Serialize};

use adpcm::Adpcm;
use state::{Regs, State};

/// La puce et ses lignes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Upd7759 {
    pub(crate) regs: Regs,
    pub(crate) adpcm: Adpcm,
    pub(crate) fifo_in: u8,
    pub(crate) drq: bool,
    /// Front montant de DRQ pas encore consommé.
    drq_edge: bool,
    /// Ligne /RESET (true : relâchée) et ligne MD (true : mode autonome).
    reset: bool,
    md: bool,
    /// Le « minuteur » de MAME est armé.
    running: bool,
}

impl Default for Upd7759 {
    fn default() -> Self {
        Self::new()
    }
}

impl Upd7759 {
    pub fn new() -> Self {
        Self {
            regs: Regs::default(),
            adpcm: Adpcm::default(),
            fifo_in: 0,
            drq: false,
            drq_edge: false,
            reset: true,
            md: true,
            running: false,
        }
    }

    /// Ligne /RESET : la puce est remise à zéro sur le front descendant.
    pub fn reset_w(&mut self, line: bool) {
        let falling = self.reset && !line;
        self.reset = line;
        if falling {
            *self = Self {
                fifo_in: self.fifo_in,
                reset: line,
                md: self.md,
                ..Self::new()
            };
        }
    }

    /// Ligne MD : au repos, le front descendant lance le mode esclave.
    pub fn md_w(&mut self, line: bool) {
        let old = std::mem::replace(&mut self.md, line);
        if self.regs.state == State::Idle && self.reset && old && !line {
            self.regs.state = State::Start;
            self.running = true;
            self.step();
        }
    }

    /// Octet présenté sur le port de données.
    pub fn port_w(&mut self, data: u8) {
        self.fifo_in = data;
    }

    /// /BUSY : 1 au repos.
    pub fn busy_r(&self) -> u8 {
        u8::from(self.regs.state == State::Idle)
    }

    /// Échantillon courant (0 au repos), avant la mise à l'échelle du mixage.
    pub fn output(&self) -> i32 {
        if self.regs.state == State::Idle {
            0
        } else {
            i32::from(self.adpcm.sample)
        }
    }

    /// Un front montant de DRQ a-t-il eu lieu depuis le dernier appel ?
    pub fn drq_rising(&mut self) -> bool {
        std::mem::take(&mut self.drq_edge)
    }

    pub fn drq(&self) -> bool {
        self.drq
    }

    /// Échéance du minuteur : un changement d'état.
    fn step(&mut self) {
        let was_idle = self.regs.state == State::Idle;
        let old_drq = self.drq;
        self.advance_state();
        self.drq_edge |= self.drq && !old_drq;
        self.running = self.regs.state != State::Idle || !was_idle;
    }

    /// Avance de `clocks` horloges de la puce.
    pub fn advance_clocks(&mut self, mut clocks: u32) {
        while self.running {
            let wait = self.regs.clocks_left.max(0) as u32;
            if wait > clocks {
                self.regs.clocks_left = (wait - clocks) as i32;
                return;
            }
            clocks -= wait;
            self.step();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_at_power_on() {
        let mut c = Upd7759::new();
        assert_eq!((c.busy_r(), c.output()), (1, 0));
        c.advance_clocks(100_000);
        assert!(!c.drq_rising());
    }

    #[test]
    fn first_drq_after_70_clocks() {
        let mut c = Upd7759::new();
        c.md_w(false);
        assert_eq!(c.busy_r(), 0);
        c.advance_clocks(69);
        assert!(!c.drq_rising());
        c.advance_clocks(1);
        assert!(c.drq_rising());
        assert!(!c.drq_rising(), "front consommé");
        assert!(c.drq());
        c.advance_clocks(21);
        assert!(!c.drq());
    }

    #[test]
    fn reset_line_stops_and_blocks_the_start() {
        let mut c = Upd7759::new();
        c.md_w(false);
        c.advance_clocks(80);
        c.reset_w(false);
        assert_eq!((c.busy_r(), c.drq()), (1, false));
        c.md_w(true);
        c.md_w(false);
        assert_eq!(c.busy_r(), 1, "reset tenu : pas de départ");
        c.reset_w(true);
        c.md_w(true);
        c.md_w(false);
        assert_eq!(c.busy_r(), 0);
    }

    /// Une demande refusée (dernier échantillon < 0x10) ramène au repos et arrête le minuteur.
    #[test]
    fn short_sample_table_returns_to_idle() {
        let mut c = Upd7759::new();
        c.md_w(false);
        c.advance_clocks(70);
        c.port_w(0);
        c.advance_clocks(1000);
        assert_eq!(c.busy_r(), 1);
        assert!(!c.running);
    }

    /// Un échantillon complet, un octet fourni à chaque demande.
    #[test]
    fn full_sample_by_drq_requests() {
        let mut c = Upd7759::new();
        c.md_w(false);
        // un octet par demande : dernier n°, ignoré, adresse (2), ignoré, bloc compté,
        // nombre, données, marque de fin
        let mut bytes = [0x20, 0xFF, 0, 0, 0, 0x80, 1, 0x77, 0x00].into_iter();
        let (mut requests, mut peak) = (0, 0);
        for _ in 0..20_000 {
            c.advance_clocks(1);
            peak = peak.max(c.output());
            if c.drq_rising() {
                requests += 1;
                if let Some(b) = bytes.next() {
                    c.port_w(b);
                }
            }
        }
        assert_eq!(requests, 10);
        assert_eq!(peak, 29);
        assert_eq!(c.busy_r(), 1);
    }
}
