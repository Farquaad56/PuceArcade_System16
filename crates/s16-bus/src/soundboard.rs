//! Generic Z80 pin server for System 16 sound boards.
//! Drives one T-state per tick, routing bus signals through a SoundIo trait.

use puce_z80::{Cpu, Pins};
use s16_common::clock::Tick;

/// Interface that the pin server uses to access memory and I/O ports.
/// Implementations provide the actual sound board hardware (YM2151, etc.).
pub trait SoundIo {
    fn mem_read(&mut self, addr: u16) -> u8;
    /// Lecture d'une instruction (cycle M1), distincte des données sur un Z80 chiffré.
    fn opcode_read(&mut self, addr: u16) -> u8 {
        self.mem_read(addr)
    }
    fn mem_write(&mut self, addr: u16, val: u8);
    fn io_read(&mut self, port: u16) -> u8;
    fn io_write(&mut self, port: u16, val: u8);
    fn nmi_line(&mut self) -> bool;
    fn int_line(&mut self) -> bool;
}

/// Generic Z80 pin server. Advances one T-state per tick() call.
pub struct SoundBoard<I: SoundIo> {
    pub io: I,
    pub time: Tick,
    /// Ticks per Z80 T-state (e.g., 3.58 MHz or 8 MHz depending on board).
    pub z80_ticks: Tick,
    /// Pin-server state for save states.
    last_pins: Pins,
    read_data: Option<u8>,
    write_done: bool,
}

impl<I: SoundIo> SoundBoard<I> {
    pub fn new(io: I, z80_ticks: Tick) -> Self {
        Self {
            io,
            time: 0,
            z80_ticks,
            last_pins: Pins(0),
            read_data: None,
            write_done: false,
        }
    }

    /// Save state for the pin server (last pins, pending read data, write done).
    pub fn port_state(&self) -> (u64, Option<u8>, bool) {
        (self.last_pins.0, self.read_data, self.write_done)
    }

    /// Restore pin server state from save.
    pub fn set_port_state(&mut self, st: (u64, Option<u8>, bool)) {
        self.last_pins = Pins(st.0);
        self.read_data = st.1;
        self.write_done = st.2;
    }

    /// Forget pending bus cycles and restart the time base (board reset).
    pub fn reset(&mut self) {
        self.time = 0;
        self.set_port_state((0, None, false));
    }

    /// Advance one T-state. Routes Z80 bus signals through the SoundIo trait.
    pub fn tick(&mut self, cpu: &mut Cpu) {
        // Build input pins for this tick based on previous outputs.
        let mut pins_in = Pins(0);

        let last = self.last_pins;
        let mem_rd = last.has(Pins::MREQ) && last.has(Pins::RD);
        let io_rd = last.has(Pins::IORQ) && last.has(Pins::RD) && !last.has(Pins::M1);
        let ack = last.is_int_ack();

        // Handle read requests from previous tick's outputs.
        if mem_rd || io_rd || ack {
            let data = match self.read_data.take() {
                Some(d) => d,
                None => {
                    let d = if last.is_fetch() {
                        self.io.opcode_read(last.addr())
                    } else if mem_rd {
                        self.io.mem_read(last.addr())
                    } else if io_rd {
                        self.io.io_read(last.addr() & 0xFF)
                    } else {
                        0xFF // INT ACK returns opcode (not used in System 16)
                    };
                    self.read_data = Some(d);
                    d
                }
            };
            pins_in = pins_in.set_data(data);
        } else {
            self.read_data = None;
        }

        // Handle write requests from previous tick's outputs.
        let mem_wr = last.has(Pins::MREQ) && last.has(Pins::WR);
        let io_wr = last.has(Pins::IORQ) && last.has(Pins::WR);
        if mem_wr || io_wr {
            if !self.write_done {
                if mem_wr {
                    self.io.mem_write(last.addr(), last.data());
                } else {
                    self.io.io_write(last.addr() & 0xFF, last.data());
                }
                self.write_done = true;
            }
        } else {
            self.write_done = false;
        }

        // Forward interrupt lines.
        if self.io.int_line() {
            pins_in = pins_in.with(Pins::INT);
        }
        if self.io.nmi_line() {
            pins_in = pins_in.with(Pins::NMI);
        }

        // Execute one T-state.
        let out = cpu.tick(pins_in);
        self.last_pins = out;
        self.time += self.z80_ticks;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test SoundIo implementation backed by a 64K RAM array.
    struct TestIo {
        ram: Vec<u8>,
        last_io_port: Option<u16>,
        last_io_val: Option<u8>,
        int_active: bool,
        /// Instructions distinctes des données (Z80 chiffré) ; vide sinon.
        opcodes: Vec<u8>,
        fetched: Vec<u16>,
    }

    impl TestIo {
        fn new() -> Self {
            Self {
                ram: vec![0; 0x10000],
                last_io_port: None,
                last_io_val: None,
                int_active: false,
                opcodes: Vec::new(),
                fetched: Vec::new(),
            }
        }
    }

    impl SoundIo for TestIo {
        fn mem_read(&mut self, addr: u16) -> u8 {
            self.ram[usize::from(addr)]
        }

        fn opcode_read(&mut self, addr: u16) -> u8 {
            if self.fetched.last() != Some(&addr) {
                self.fetched.push(addr);
            }
            let from_opcodes = self.opcodes.get(usize::from(addr)).copied();
            from_opcodes.unwrap_or_else(|| self.mem_read(addr))
        }

        fn mem_write(&mut self, addr: u16, val: u8) {
            self.ram[usize::from(addr)] = val;
        }

        fn io_read(&mut self, _port: u16) -> u8 {
            0xFF
        }

        fn io_write(&mut self, port: u16, val: u8) {
            self.last_io_port = Some(port);
            self.last_io_val = Some(val);
        }

        fn nmi_line(&mut self) -> bool {
            false
        }

        fn int_line(&mut self) -> bool {
            self.int_active
        }
    }

    #[test]
    fn test_z80_mem_write_executes() {
        let io = TestIo::new();
        let mut board = SoundBoard::new(io, 1);
        let mut cpu = Cpu::new();
        cpu.reset();

        // Write program at 0x0000: LD A,0x5A ; LD (0xF800),A ; HALT
        board.io.mem_write(0x0000, 0x3E); // LD A, imm
        board.io.mem_write(0x0001, 0x5A); //   0x5A
        board.io.mem_write(0x0002, 0x32); // LD (addr), A
        board.io.mem_write(0x0003, 0x00); //   addr low = 0x00
        board.io.mem_write(0x0004, 0xF8); //   addr high = 0xF8 -> 0xF800
        board.io.mem_write(0x0005, 0x76); // HALT

        // Run for enough ticks to execute the program.
        for _ in 0..100 {
            board.tick(&mut cpu);
        }

        assert_eq!(board.io.ram[0xF800], 0x5A);
    }

    #[test]
    fn test_z80_io_write_executes() {
        let io = TestIo::new();
        let mut board = SoundBoard::new(io, 1);
        let mut cpu = Cpu::new();
        cpu.reset();

        // Write program at 0x0000: LD A,0xAB ; OUT (0x40),A ; HALT
        board.io.mem_write(0x0000, 0x3E); // LD A, imm
        board.io.mem_write(0x0001, 0xAB); //   0xAB
        board.io.mem_write(0x0002, 0xD3); // OUT (port), A
        board.io.mem_write(0x0003, 0x40); //   port = 0x40
        board.io.mem_write(0x0004, 0x76); // HALT

        for _ in 0..100 {
            board.tick(&mut cpu);
        }

        assert_eq!(board.io.last_io_port, Some(0x40));
        assert_eq!(board.io.last_io_val, Some(0xAB));
    }

    /// Préfixes CB et DD CB : seuls les cycles M1 lisent les instructions ; opérandes,
    /// déplacement et dernier octet de DD CB sont des lectures de données.
    #[test]
    fn only_m1_cycles_read_the_opcode_space() {
        let mut board = SoundBoard::new(TestIo::new(), 1);
        let mut cpu = Cpu::new();
        cpu.reset();
        // RLC A ; RLC (IX+0) ; LD A,0x5A ; LD (0xF800),A ; HALT
        let program = [
            0xCB, 0x07, 0xDD, 0xCB, 0, 6, 0x3E, 0x5A, 0x32, 0, 0xF8, 0x76,
        ];
        let mut opcodes = vec![0x76; program.len()];
        for i in [0, 1, 2, 3, 6, 8, 11] {
            opcodes[i] = program[i];
        }
        // côté données, les positions d'instructions contiennent HALT
        for (i, &byte) in program.iter().enumerate() {
            let data = if [0, 1, 2, 3, 6, 8, 11].contains(&i) {
                0x76
            } else {
                byte
            };
            board.io.ram[i] = data;
        }
        board.io.opcodes = opcodes;
        for _ in 0..200 {
            board.tick(&mut cpu);
        }
        assert_eq!(board.io.ram[0xF800], 0x5A);
        assert_eq!(board.io.fetched[..7], [0, 1, 2, 3, 6, 8, 11]);
    }

    #[test]
    fn test_time_advances_by_z80_ticks() {
        let io = TestIo::new();
        let mut board = SoundBoard::new(io, 3); // 3 ticks per T-state
        let mut cpu = Cpu::new();
        cpu.reset();

        for _ in 0..10 {
            board.tick(&mut cpu);
        }

        assert_eq!(board.time, 30); // 10 ticks * 3 z80_ticks each
    }
}
