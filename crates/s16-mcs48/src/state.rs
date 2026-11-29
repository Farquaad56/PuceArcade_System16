// license:BSD-3-Clause
// copyright-holders:Mirko Buffoni, Aaron Giles, Couriersud
//! MCS-48 CPU state (uPD7751 = 8048 : ROM 1024 octets, RAM 64 octets).

pub const C_FLAG: u8 = 0x80;
pub const A_FLAG: u8 = 0x40;
pub const F_FLAG: u8 = 0x20;
pub const B_FLAG: u8 = 0x10;

pub const TIMER_ENABLED: u8 = 0x01;
pub const COUNTER_ENABLED: u8 = 0x02;

/// Everything outside the CPU.
pub trait Mcs48Bus {
    fn bus_in(&mut self) -> u8;
    fn p1_out(&mut self, val: u8);
    fn p2_in(&mut self) -> u8;
    fn p2_out(&mut self, val: u8);
    /// Level of the PROG line (idle high).
    fn prog_out(&mut self, level: bool);
    fn p1_in(&mut self) -> u8 {
        0xff
    }
    fn t0_in(&mut self) -> bool {
        false
    }
    fn t1_in(&mut self) -> bool {
        false
    }
    fn bus_out(&mut self, _val: u8) {}
    /// MOVX read (unmapped on the uPD7751 board).
    fn ext_in(&mut self, _addr: u8) -> u8 {
        0
    }
    fn ext_out(&mut self, _addr: u8, _val: u8) {}
}

/// serde ne sait pas dériver les tableaux de plus de 32 éléments.
mod ram64 {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(ram: &[u8; 64], s: S) -> Result<S::Ok, S::Error> {
        ram.as_slice().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 64], D::Error> {
        let bytes = Vec::<u8>::deserialize(d)?;
        <[u8; 64]>::try_from(bytes).map_err(|_| D::Error::custom("RAM MCS-48 : 64 octets"))
    }
}

/// CPU state. R0-R7 live in `ram` (0-7 or 24-31, selected by PSW bit 4).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Mcs48 {
    pub pc: u16,
    pub prevpc: u16,
    pub a: u8,
    pub psw: u8,
    pub f1: bool,
    pub a11: u16,
    pub p1: u8,
    pub p2: u8,
    pub timer: u8,
    pub prescaler: u8,
    pub t1_history: u8,
    pub timecount_enabled: u8,
    /// External interrupt enabled (EN I / DIS I).
    pub xirq_enabled: bool,
    /// Timer/counter interrupt enabled (EN TCNTI / DIS TCNTI).
    pub tirq_enabled: bool,
    /// Currently servicing an interrupt (cleared by RETR).
    pub irq_in_progress: bool,
    /// External interrupt line asserted.
    pub irq_state: bool,
    /// JNI just sampled an inactive line (see check_irqs).
    pub irq_polled: bool,
    /// Timer overflow flag (TF), read by JTF.
    pub timer_flag: bool,
    /// Timer overflow pending for interrupt.
    pub timer_overflow: bool,
    #[serde(with = "ram64")]
    pub ram: [u8; 64],
    /// Not part of a save state.
    #[serde(skip)]
    pub rom: Vec<u8>,
}

impl Mcs48 {
    /// Create a new MCS-48 CPU with the given ROM image.
    pub fn new(rom: &[u8]) -> Self {
        let mut cpu = Self {
            pc: 0,
            prevpc: 0,
            a: 0,
            psw: 0,
            f1: false,
            a11: 0,
            p1: 0xff,
            p2: 0xff,
            timer: 0,
            prescaler: 0,
            t1_history: 0,
            timecount_enabled: 0,
            xirq_enabled: false,
            tirq_enabled: false,
            irq_in_progress: false,
            irq_state: false,
            irq_polled: false,
            timer_flag: false,
            timer_overflow: false,
            ram: [0; 64],
            rom: rom.to_vec(),
        };
        cpu.reset();
        cpu
    }

    /// Reset (device_reset). RAM, A, timer and the IRQ line are kept.
    // PORT-NOTE: MAME also drives BUS/P1/P2 high here; reset() has no bus, the board must
    // initialise its own latches to 0xFF.
    pub fn reset(&mut self) {
        self.pc = 0;
        self.psw &= C_FLAG | A_FLAG;
        self.f1 = false;
        self.a11 = 0;
        self.tirq_enabled = false;
        self.xirq_enabled = false;
        self.timecount_enabled = 0;
        self.timer_flag = false;
        self.irq_in_progress = false;
        self.timer_overflow = false;
        self.irq_polled = false;
        self.p1 = 0xff;
        self.p2 = 0xff;
    }

    /// Execute one instruction (interrupt entry included) and return machine cycles.
    pub fn step<B: Mcs48Bus>(&mut self, bus: &mut B) -> u8 {
        crate::exec::step(self, bus)
    }

    /// External interrupt line (true = asserted).
    pub fn set_irq(&mut self, active: bool) {
        self.irq_state = active;
    }

    /// Program read; addresses outside the ROM image read 0.
    pub(crate) fn program(&self, addr: u16) -> u8 {
        self.rom
            .get(usize::from(addr & 0x0fff))
            .copied()
            .unwrap_or(0)
    }

    /// Fetch an opcode or operand byte at PC (PC wraps inside its 2 KB bank).
    pub(crate) fn fetch(&mut self) -> u8 {
        let byte = self.program(self.pc);
        self.pc = ((self.pc + 1) & 0x7ff) | (self.pc & 0x800);
        byte
    }

    pub(crate) fn ram_r(&self, addr: u8) -> u8 {
        self.ram[usize::from(addr & 0x3f)]
    }

    pub(crate) fn ram_w(&mut self, addr: u8, val: u8) {
        self.ram[usize::from(addr & 0x3f)] = val;
    }

    /// Register Rn of the active bank.
    pub(crate) fn reg(&mut self, n: u8) -> &mut u8 {
        let base = if self.psw & B_FLAG != 0 { 24 } else { 0 };
        &mut self.ram[base + usize::from(n & 7)]
    }

    /// Content of @R0 / @R1.
    pub(crate) fn indirect_addr(&mut self, opcode: u8) -> u8 {
        *self.reg(opcode & 1)
    }
}
