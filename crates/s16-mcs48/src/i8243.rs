//! Intel 8243 I/O expander — port of MAME's i8243.cpp (p2_w, prog_w).
//! CS is always active; only the data and PROG lines are modeled.

use crate::ops_io::{EXPANDER_AND, EXPANDER_OR, EXPANDER_READ, EXPANDER_WRITE};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct I8243 {
    p: [u8; 4],
    p2: u8,
    p2out: u8,
    opcode: u8,
    prog: bool,
}

impl Default for I8243 {
    fn default() -> Self {
        Self {
            p: [0; 4],
            p2: 0,
            p2out: 0x0f,
            opcode: 0,
            prog: true,
        }
    }
}

impl I8243 {
    pub fn new() -> Self {
        Self::default()
    }

    /// Write to P2 (command/data bus). Only lower nibble is used.
    pub fn p2_w(&mut self, data: u8) {
        self.p2 = data & 0x0f;
    }

    /// Read from P2 output (expander's response on the data bus).
    pub fn p2_r(&self) -> u8 {
        self.p2out
    }

    /// PROG line transition. Returns Some((port, value)) when an output port changes.
    pub fn prog_w(&mut self, level: bool) -> Option<(usize, u8)> {
        // On high->low transition, latch opcode/port from P2
        if self.prog && !level {
            self.opcode = self.p2;

            // If this is a read operation, prepare to output the result
            let op_type = self.opcode >> 2;
            if op_type == EXPANDER_READ {
                let which = (self.opcode & 3) as usize;
                self.p2out = self.p[which] & 0x0f;
            } else {
                self.p2out = 0x0f;
            }
        }

        // On low->high transition, act on the latched opcode
        let result = if !self.prog && level {
            match self.opcode >> 2 {
                EXPANDER_READ => {
                    // Release expander bus after read completes
                    self.p2out = 0x0f;
                    None
                }
                EXPANDER_WRITE => {
                    let which = (self.opcode & 3) as usize;
                    let val = self.p2 & 0x0f;
                    self.p[which] = val;
                    Some((which, val))
                }
                EXPANDER_OR => {
                    let which = (self.opcode & 3) as usize;
                    let val = self.p[which] | (self.p2 & 0x0f);
                    self.p[which] = val;
                    Some((which, val))
                }
                EXPANDER_AND => {
                    let which = (self.opcode & 3) as usize;
                    let val = self.p[which] & (self.p2 & 0x0f);
                    self.p[which] = val;
                    Some((which, val))
                }
                _ => None,
            }
        } else {
            None
        };

        // Remember the state
        self.prog = level;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_port_via_expander() {
        let mut exp = I8243::new();

        // Write to port 0 (P4): opcode = EXPANDER_WRITE << 2 | 0 = 0x04
        exp.p2_w(0x04);
        exp.prog_w(false);
        exp.p2_w(0x0a);
        let result = exp.prog_w(true);

        assert_eq!(result, Some((0, 0x0a)));
    }

    #[test]
    fn read_port_via_expander() {
        let mut exp = I8243::new();

        // First write a value to port 1 (P5)
        exp.p2_w(0x05);
        exp.prog_w(false);
        exp.p2_w(0x0b);
        exp.prog_w(true);

        // Now read it back: opcode = EXPANDER_READ << 2 | 1 = 0x01
        exp.p2_w(0x01);
        exp.prog_w(false);
        let data = exp.p2_r();
        assert_eq!(data, 0x0b);
        exp.prog_w(true);

        // After read completes, bus is released (p2out = 0x0f)
        assert_eq!(exp.p2_r(), 0x0f);
    }

    #[test]
    fn or_port_via_expander() {
        let mut exp = I8243::new();

        // Write initial value to port 2 (P6)
        exp.p2_w(0x06);
        exp.prog_w(false);
        exp.p2_w(0x03);
        exp.prog_w(true);

        // OR with 0x0c: opcode = EXPANDER_OR << 2 | 2 = 0x0a
        exp.p2_w(0x0a);
        exp.prog_w(false);
        exp.p2_w(0x0c);
        let result = exp.prog_w(true);

        assert_eq!(result, Some((2, 0x0f))); // 0x03 | 0x0c = 0x0f
    }

    #[test]
    fn and_port_via_expander() {
        let mut exp = I8243::new();

        // Write initial value to port 3 (P7)
        exp.p2_w(0x07);
        exp.prog_w(false);
        exp.p2_w(0x0f);
        exp.prog_w(true);

        // AND with 0x09: opcode = EXPANDER_AND << 2 | 3 = 0x0f
        exp.p2_w(0x0f);
        exp.prog_w(false);
        exp.p2_w(0x09);
        let result = exp.prog_w(true);

        assert_eq!(result, Some((3, 0x09))); // 0x0f & 0x09 = 0x09
    }

    #[test]
    fn initial_state() {
        let exp = I8243::new();
        assert_eq!(exp.p2_r(), 0x0f);
    }
}
