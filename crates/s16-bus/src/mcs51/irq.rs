//! Interruptions et temporisateurs du MCS-51.

use super::{Mcs51, IE, IP, TCON, TH0, TH1, TL0, TL1, TMOD};

/// (drapeau dans TCON, vecteur), dans l'ordre de priorité ; le bit de IE et IP est le rang.
const SOURCES: [(u8, u16); 4] = [(0x02, 0x03), (0x20, 0x0B), (0x08, 0x13), (0x80, 0x1B)];

impl Mcs51 {
    /// Ligne INT0 : `true` = active (broche à 0).
    pub fn set_int0(&mut self, active: bool) {
        self.set_int_line(0, active);
    }

    /// Ligne INT1 : `true` = active (broche à 0).
    pub fn set_int1(&mut self, active: bool) {
        self.set_int_line(1, active);
    }

    fn set_int_line(&mut self, line: usize, active: bool) {
        let (kind, flag) = if line == 0 {
            (0x01, 0x02)
        } else {
            (0x04, 0x08)
        };
        let was = std::mem::replace(&mut self.state.int_lines[line], active);
        let tcon = self.sfr(TCON);
        if tcon & kind != 0 {
            // sur front : le passage à l'état actif pose le drapeau
            if active && !was {
                self.set_sfr(TCON, tcon | flag);
            }
        } else {
            // sur niveau : le drapeau suit la ligne
            self.set_sfr(TCON, if active { tcon | flag } else { tcon & !flag });
        }
    }

    /// Source en attente la plus prioritaire parmi celles du niveau `level`.
    fn pending(&self, level: u8) -> Option<usize> {
        let (ie, ip, tcon) = (self.sfr(IE), self.sfr(IP), self.sfr(TCON));
        (0..SOURCES.len()).find(|&rank| {
            ip >> rank & 1 == level && ie >> rank & 1 != 0 && tcon & SOURCES[rank].0 != 0
        })
    }

    /// Prend l'interruption en attente la plus prioritaire, s'il y en a une.
    pub(super) fn take_interrupt(&mut self) -> Option<u32> {
        if self.sfr(IE) & 0x80 == 0 || self.state.in_service[1] {
            return None;
        }
        let (rank, level) = match self.pending(1) {
            Some(rank) => (rank, 1),
            None if !self.state.in_service[0] => (self.pending(0)?, 0),
            None => return None,
        };
        let (flag, vector) = SOURCES[rank];
        // les drapeaux des temporisateurs et des fronts retombent à la prise
        let edge = match rank {
            0 => self.sfr(TCON) & 0x01 != 0,
            2 => self.sfr(TCON) & 0x04 != 0,
            _ => true,
        };
        if edge {
            self.set_sfr(TCON, self.sfr(TCON) & !flag);
        }
        self.state.in_service[level] = true;
        self.push_pc();
        self.state.pc = vector;
        Some(2)
    }

    /// Fin d'interruption (RETI) : le niveau le plus haut en cours se termine.
    pub(super) fn end_interrupt(&mut self) {
        let level = usize::from(self.state.in_service[1]);
        self.state.in_service[level] = false;
        self.state.delay_irq = true;
    }

    pub(super) fn run_timers(&mut self, cycles: u32) {
        for _ in 0..cycles {
            self.timer0_cycle();
            self.timer1_cycle();
        }
    }

    fn timer0_cycle(&mut self) {
        let (tmod, tcon) = (self.sfr(TMOD), self.sfr(TCON));
        let mode = tmod & 3;
        // TR0 ; avec GATE, seulement tant que INT0 est au repos
        if tcon & 0x10 != 0 && self.gate_open(tmod, 0) {
            if mode == 3 {
                self.tick_byte(TL0, 0x20);
            } else {
                self.tick_timer(mode, TL0, TH0, 0x20);
            }
        }
        if mode == 3 && tcon & 0x40 != 0 {
            self.tick_byte(TH0, 0x80);
        }
    }

    fn timer1_cycle(&mut self) {
        let (tmod, tcon) = (self.sfr(TMOD), self.sfr(TCON));
        let mode = (tmod >> 4) & 3;
        if mode != 3 && tcon & 0x40 != 0 && self.gate_open(tmod >> 4, 1) {
            // en mode partagé, TH0 occupe déjà le drapeau du temporisateur 1
            let flag = if tmod & 3 == 3 { 0 } else { 0x80 };
            self.tick_timer(mode, TL1, TH1, flag);
        }
    }

    fn gate_open(&self, mode_bits: u8, line: usize) -> bool {
        // bit 2 : comptage sur broche (aucune impulsion n'est câblée)
        mode_bits & 0x04 == 0 && (mode_bits & 0x08 == 0 || !self.state.int_lines[line])
    }

    fn tick_byte(&mut self, reg: u8, flag: u8) {
        let value = self.sfr(reg).wrapping_add(1);
        self.set_sfr(reg, value);
        if value == 0 {
            self.set_sfr(TCON, self.sfr(TCON) | flag);
        }
    }

    fn tick_timer(&mut self, mode: u8, low: u8, high: u8, flag: u8) {
        if mode == 2 {
            // 8 bits rechargés depuis l'octet haut
            self.tick_byte(low, flag);
            if self.sfr(low) == 0 {
                self.set_sfr(low, self.sfr(high));
            }
            return;
        }
        // 0 : 13 bits (5 dans l'octet bas) ; 1 : 16 bits
        let mask: u16 = if mode == 0 { 0x1F } else { 0xFF };
        let value = (u16::from(self.sfr(low)) & mask) + 1;
        self.set_sfr(low, (value & mask) as u8);
        if value > mask {
            self.tick_byte(high, flag);
        }
    }
}
