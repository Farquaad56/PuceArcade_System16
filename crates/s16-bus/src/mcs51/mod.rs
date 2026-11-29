//! Cœur Intel MCS-51, variante 8751 (4 Ko de programme, 128 octets de RAM), exécuté instruction
//! par instruction ; les durées sont en cycles machine (12 périodes du quartz).
//! Écrit d'après le jeu d'instructions Intel. Non émulés : port série, comptage sur broches.

mod exec;
mod flow;
mod irq;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub const SP: u8 = 0x81;
pub const DPL: u8 = 0x82;
pub const DPH: u8 = 0x83;
pub const TCON: u8 = 0x88;
pub const TMOD: u8 = 0x89;
pub const TL0: u8 = 0x8A;
pub const TL1: u8 = 0x8B;
pub const TH0: u8 = 0x8C;
pub const TH1: u8 = 0x8D;
pub const P0: u8 = 0x80;
pub const P1: u8 = 0x90;
pub const P2: u8 = 0xA0;
pub const IE: u8 = 0xA8;
pub const P3: u8 = 0xB0;
pub const IP: u8 = 0xB8;
pub const PSW: u8 = 0xD0;
pub const ACC: u8 = 0xE0;
pub const B: u8 = 0xF0;

/// Ce que la carte câble autour de la puce.
pub trait Mcs51Io {
    /// État des broches d'un port (1 si rien ne les tire à 0).
    fn port_in(&mut self, port: usize) -> u8;
    fn port_out(&mut self, port: usize, value: u8);
    fn xdata_read(&mut self, addr: u16) -> u8;
    fn xdata_write(&mut self, addr: u16, value: u8);
}

/// État sauvegardable de la puce.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mcs51State {
    pub pc: u16,
    /// 128 octets.
    pub iram: Vec<u8>,
    /// Registres spéciaux, adresses 0x80 à 0xFF.
    pub sfr: Vec<u8>,
    /// Niveau d'interruption en cours : bas, haut.
    in_service: [bool; 2],
    /// Lignes INT0 et INT1 actives (broche à 0).
    int_lines: [bool; 2],
    /// Après RETI ou une écriture de IE / IP : une instruction passe avant toute interruption.
    delay_irq: bool,
}

#[derive(Clone, Debug)]
pub struct Mcs51 {
    rom: Vec<u8>,
    pub state: Mcs51State,
}

impl Mcs51State {
    fn reset_value() -> Self {
        let mut sfr = vec![0; 128];
        for port in [P0, P1, P2, P3] {
            sfr[usize::from(port - 0x80)] = 0xFF;
        }
        sfr[usize::from(SP - 0x80)] = 7;
        Self {
            pc: 0,
            iram: vec![0; 128],
            sfr,
            in_service: [false; 2],
            int_lines: [false; 2],
            delay_irq: false,
        }
    }

    /// Tailles attendues (contrôle d'un savestate).
    pub fn is_coherent(&self) -> bool {
        self.iram.len() == 128 && self.sfr.len() == 128
    }
}

impl Mcs51 {
    pub fn new(rom: Vec<u8>) -> Self {
        Self {
            rom,
            state: Mcs51State::reset_value(),
        }
    }

    pub fn reset(&mut self) {
        self.state = Mcs51State::reset_value();
    }

    /// Exécute une instruction (ou la prise d'une interruption) ; rend sa durée en cycles.
    pub fn step<I: Mcs51Io>(&mut self, io: &mut I) -> u32 {
        let delayed = std::mem::take(&mut self.state.delay_irq);
        if !delayed {
            if let Some(cycles) = self.take_interrupt() {
                self.run_timers(cycles);
                return cycles;
            }
        }
        let cycles = self.execute(io);
        self.run_timers(cycles);
        cycles
    }

    pub fn sfr(&self, addr: u8) -> u8 {
        self.state.sfr[usize::from(addr & 0x7F)]
    }

    fn set_sfr(&mut self, addr: u8, value: u8) {
        self.state.sfr[usize::from(addr & 0x7F)] = value;
    }

    pub fn acc(&self) -> u8 {
        self.sfr(ACC)
    }

    /// PSW avec la parité de l'accumulateur (bit 0).
    pub fn psw(&self) -> u8 {
        (self.sfr(PSW) & 0xFE) | (self.acc().count_ones() & 1) as u8
    }

    fn code(&self, addr: u16) -> u8 {
        self.rom.get(usize::from(addr)).copied().unwrap_or(0xFF)
    }

    fn fetch(&mut self) -> u8 {
        let byte = self.code(self.state.pc);
        self.state.pc = self.state.pc.wrapping_add(1);
        byte
    }

    /// Adresse en RAM interne du registre Rn de la banque courante.
    fn reg_addr(&self, n: u8) -> u8 {
        (self.sfr(PSW) & 0x18) | (n & 7)
    }

    /// Adresse d'un MOVX @Ri : le registre en bas, le registre du port 2 en haut.
    fn paged(&self, n: u8) -> u16 {
        u16::from_be_bytes([self.sfr(P2), self.reg(n)])
    }

    pub fn reg(&self, n: u8) -> u8 {
        self.state.iram[usize::from(self.reg_addr(n))]
    }

    fn set_reg(&mut self, n: u8, value: u8) {
        let addr = usize::from(self.reg_addr(n));
        self.state.iram[addr] = value;
    }

    /// Accès indirect : seuls 128 octets existent sur le 8751.
    fn indirect(&self, addr: u8) -> u8 {
        let cell = self.state.iram.get(usize::from(addr));
        cell.copied().unwrap_or(0xFF)
    }

    fn set_indirect(&mut self, addr: u8, value: u8) {
        if let Some(cell) = self.state.iram.get_mut(usize::from(addr)) {
            *cell = value;
        }
    }

    fn port_index(addr: u8) -> Option<usize> {
        match addr {
            P0 => Some(0),
            P1 => Some(1),
            P2 => Some(2),
            P3 => Some(3),
            _ => None,
        }
    }

    /// Broches que la puce reçoit elle-même : INT0 (P3.2) et INT1 (P3.3), actives à 0.
    fn input_pins(&self, port: usize) -> u8 {
        let [int0, int1] = self.state.int_lines;
        if port == 3 {
            !(u8::from(int0) << 2 | u8::from(int1) << 3)
        } else {
            0xFF
        }
    }

    /// Lecture directe ; un port donne l'état de ses broches.
    fn read_direct<I: Mcs51Io>(&mut self, io: &mut I, addr: u8) -> u8 {
        match Self::port_index(addr) {
            Some(port) => self.sfr(addr) & io.port_in(port) & self.input_pins(port),
            None => self.read_latch(addr),
        }
    }

    /// Lecture d'une instruction « lire, modifier, écrire » : un port donne son registre.
    fn read_latch(&self, addr: u8) -> u8 {
        if addr < 0x80 {
            self.state.iram[usize::from(addr)]
        } else if addr == PSW {
            self.psw()
        } else {
            self.sfr(addr)
        }
    }

    fn write_direct<I: Mcs51Io>(&mut self, io: &mut I, addr: u8, value: u8) {
        if addr < 0x80 {
            self.state.iram[usize::from(addr)] = value;
            return;
        }
        self.set_sfr(addr, value);
        if let Some(port) = Self::port_index(addr) {
            io.port_out(port, value);
        }
        if addr == IE || addr == IP {
            self.state.delay_irq = true;
        }
    }

    /// Octet qui contient le bit d'adresse `bit`, et son masque.
    fn bit_place(bit: u8) -> (u8, u8) {
        let addr = if bit < 0x80 {
            0x20 + bit / 8
        } else {
            bit & 0xF8
        };
        (addr, 1 << (bit & 7))
    }

    fn read_bit<I: Mcs51Io>(&mut self, io: &mut I, bit: u8) -> bool {
        let (addr, mask) = Self::bit_place(bit);
        self.read_direct(io, addr) & mask != 0
    }

    fn write_bit<I: Mcs51Io>(&mut self, io: &mut I, bit: u8, on: bool) {
        let (addr, mask) = Self::bit_place(bit);
        let old = self.read_latch(addr);
        let new = if on { old | mask } else { old & !mask };
        self.write_direct(io, addr, new);
    }

    fn carry(&self) -> bool {
        self.sfr(PSW) & 0x80 != 0
    }

    fn set_flag(&mut self, mask: u8, on: bool) {
        let old = self.sfr(PSW);
        self.set_sfr(PSW, if on { old | mask } else { old & !mask });
    }

    fn set_carry(&mut self, on: bool) {
        self.set_flag(0x80, on);
    }

    fn set_acc(&mut self, value: u8) {
        self.set_sfr(ACC, value);
    }

    fn dptr(&self) -> u16 {
        u16::from_be_bytes([self.sfr(DPH), self.sfr(DPL)])
    }

    fn set_dptr(&mut self, value: u16) {
        let [high, low] = value.to_be_bytes();
        self.set_sfr(DPH, high);
        self.set_sfr(DPL, low);
    }

    fn push(&mut self, value: u8) {
        let sp = self.sfr(SP).wrapping_add(1);
        self.set_sfr(SP, sp);
        self.set_indirect(sp, value);
    }

    fn pop(&mut self) -> u8 {
        let sp = self.sfr(SP);
        let value = self.indirect(sp);
        self.set_sfr(SP, sp.wrapping_sub(1));
        value
    }

    fn push_pc(&mut self) {
        let [high, low] = self.state.pc.to_be_bytes();
        self.push(low);
        self.push(high);
    }

    fn pop_pc(&mut self) {
        let high = self.pop();
        let low = self.pop();
        self.state.pc = u16::from_be_bytes([high, low]);
    }
}
