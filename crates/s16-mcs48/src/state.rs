//! MCS-48 CPU state (uPD7751 / 8048 variant).
//! ROM: 1024 bytes, RAM: 64 bytes.

/// Bus interface for the MCS-48 CPU.
pub trait Mcs48Bus {
    fn bus_in(&mut self) -> u8;
    fn p1_out(&mut self, val: u8);
    fn p2_in(&mut self) -> u8;
    fn p2_out(&mut self, val: u8);
    fn prog_out(&mut self, active: bool);
    fn t0_in(&mut self) -> bool {
        false
    }
    fn t1_in(&mut self) -> bool {
        false
    }
    fn bus_out(&mut self, _val: u8) {}
}

/// CPU state.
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
    pub flags: u8,
    pub regbank: [u8; 32],
    pub ram: Vec<u8>,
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
            flags: 0,
            regbank: [0; 32],
            ram: vec![0; 64],
            rom: rom.to_vec(),
        };
        cpu.reset();
        cpu
    }

    /// Reset the CPU (per device_reset in mcs48.cpp).
    pub fn reset(&mut self) {
        // pc = 0, preserve C and A flags in psw
        self.pc = 0;
        self.psw &= 0xc0; // keep bits 7 (C) and 6 (A)
        self.f1 = false;
        self.a11 = 0;
        self.timecount_enabled = 0;
        self.timer = 0;
        self.prescaler = 0;
        self.t1_history = 0;
        // psw bits: clear F, B (regbank select)
        self.psw &= !0x30;
        // ports to input mode
        self.p1 = 0xff;
        self.p2 = 0xff;
    }

    /// Fetch an opcode byte from ROM at PC.
    pub fn fetch(&mut self) -> u8 {
        let addr = self.pc as usize % self.rom.len();
        let byte = self.rom[addr];
        // Increment PC with wraparound at 0x7ff/0x800 boundary (2KB program space)
        self.prevpc = self.pc;
        self.pc = ((self.pc + 1) & 0x7ff) | (self.pc & 0x800);
        byte
    }

    /// Execute one instruction, return machine cycles consumed.
    pub fn step<B: Mcs48Bus>(&mut self, _bus: &mut B) -> u8 {
        let opcode = self.fetch();
        // Decode and execute (only NOP and illegal for this card)
        match opcode {
            0x00 => {
                // NOP - 1 machine cycle
                1
            }
            _ => {
                // Illegal opcode - 1 machine cycle
                1
            }
        }
    }
}
