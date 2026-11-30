#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

pub mod color;
pub mod ports;

#[cfg(test)]
mod tests_ports;

/// Sega 315-5313 VDP (System 18 variant)
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Vdp {
    // Public fields per spec
    pub regs: Vec<u8>,   // 32 registers
    pub vram: Vec<u16>,  // 0x8000 words (32KB)
    pub cram: Vec<u16>,  // 64 color RAM entries
    pub vsram: Vec<u16>, // 64 VSRAM entries
    pub sat: Vec<u16>,   // 0x200 sprite attribute table copy

    // Internal state
    command_pending: bool,
    command: [u16; 2],
    code: u8,
    address: u16,
    fill_pending: bool,
    fill_length: u16,
    vblank: bool,
    irq6_pending: bool,
    odd_frame: bool,
    sprite_collision: bool,
    pub line: u16,
}

impl Vdp {
    /// Create a new VDP instance
    pub fn new() -> Self {
        let mut v = Self::default();
        v.reset();
        v
    }

    /// Reset the VDP to power-on state
    pub fn reset(&mut self) {
        self.regs = vec![0; 32];
        self.vram = vec![0; 0x8000];
        self.cram = vec![0; 64];
        self.vsram = vec![0; 64];
        self.sat = vec![0; 0x200];

        self.command_pending = false;
        self.command = [0; 2];
        self.code = 0;
        self.address = 0;
        self.fill_pending = false;
        self.fill_length = 0;
        self.vblank = false;
        self.irq6_pending = false;
        self.odd_frame = false;
        self.sprite_collision = false;
        self.line = 0;
    }

    /// Write to control port (returns None in this card - DMA is T903)
    pub fn write_ctrl(&mut self, data: u16) -> Option<ports::Dma68k> {
        ports::ctrl_port_w(self, data)
    }

    /// Write to data port
    pub fn write_data(&mut self, data: u16) {
        ports::data_port_w(self, data);
    }

    /// Read from data port
    pub fn read_data(&mut self) -> u16 {
        ports::data_port_r(self)
    }

    /// Apply DMA transfer (T903 - stub for now)
    pub fn dma_apply(&mut self, _dma: &ports::Dma68k, _words: &[u16]) {
        // T903 will implement this
    }

    /// Start a new scanline
    pub fn start_line(&mut self, line: u16) {
        self.line = line;
    }

    /// Read status register (T904 - stub)
    pub fn read_status(&self, _hpos: u16) -> u16 {
        0xFFFF
    }

    /// Read H/V counters (T904 - stub)
    pub fn read_hv(&self, _hpos: u16) -> u16 {
        0xFFFF
    }

    /// Render a scanline (T905 - stub)
    pub fn render_line(&mut self, _line: u16, out: &mut [u8; 320]) {
        for i in out.iter_mut() {
            *i = 0;
        }
    }

    /// Get the 64-color palette as RGB values
    pub fn colors(&self) -> [u32; 64] {
        color::cram_to_colors(&self.cram)
    }
}
