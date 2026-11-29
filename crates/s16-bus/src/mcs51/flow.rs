//! Colonnes 0 à 3 du décodage MCS-51 : sauts, appels, pile, bits, rotations, MOVX et MOVC.

use super::{Mcs51, Mcs51Io};

impl Mcs51 {
    /// AJMP et ACALL : 11 bits dans la page de 2 Ko courante.
    pub(super) fn page_jump(&mut self, op: u8) -> u32 {
        let low = self.fetch();
        if op & 0x10 != 0 {
            self.push_pc();
        }
        let page = self.state.pc & 0xF800;
        self.state.pc = page | (u16::from(op & 0xE0) << 3) | u16::from(low);
        2
    }

    pub(super) fn column0<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        match op {
            0x00 => return 1,
            0x10 | 0x20 | 0x30 => self.bit_jump(io, op),
            0x40..=0x80 => self.relative_jump(op),
            0x90 => {
                let high = self.fetch();
                let low = self.fetch();
                self.set_dptr(u16::from_be_bytes([high, low]));
            }
            0xA0 | 0xB0 => {
                let bit = self.fetch();
                let other = !self.read_bit(io, bit);
                let carry = self.carry();
                self.set_carry(if op == 0xA0 {
                    carry | other
                } else {
                    carry & other
                });
            }
            0xC0 => {
                let addr = self.fetch();
                let value = self.read_direct(io, addr);
                self.push(value);
            }
            0xD0 => {
                let addr = self.fetch();
                let value = self.pop();
                self.write_direct(io, addr, value);
            }
            0xE0 => {
                let value = io.xdata_read(self.dptr());
                self.set_acc(value);
            }
            _ => io.xdata_write(self.dptr(), self.acc()),
        }
        2
    }

    /// JBC, JB, JNB.
    fn bit_jump<I: Mcs51Io>(&mut self, io: &mut I, op: u8) {
        let bit = self.fetch();
        let offset = self.fetch();
        let set = if op == 0x10 {
            let (addr, mask) = Self::bit_place(bit);
            self.read_latch(addr) & mask != 0
        } else {
            self.read_bit(io, bit)
        };
        if op == 0x10 && set {
            self.write_bit(io, bit, false);
        }
        self.jump_if(set == (op != 0x30), offset);
    }

    /// JC, JNC, JZ, JNZ, SJMP.
    fn relative_jump(&mut self, op: u8) {
        let offset = self.fetch();
        let taken = match op {
            0x40 => self.carry(),
            0x50 => !self.carry(),
            0x60 => self.acc() == 0,
            0x70 => self.acc() != 0,
            _ => true,
        };
        self.jump_if(taken, offset);
    }

    pub(super) fn column2<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        match op {
            0x02 | 0x12 => {
                let high = self.fetch();
                let low = self.fetch();
                if op == 0x12 {
                    self.push_pc();
                }
                self.state.pc = u16::from_be_bytes([high, low]);
            }
            0x22 => self.pop_pc(),
            0x32 => {
                self.pop_pc();
                self.end_interrupt();
            }
            0x42 | 0x52 | 0x62 => {
                let addr = self.fetch();
                let value = Self::combine(op, self.read_latch(addr), self.acc());
                self.write_direct(io, addr, value);
                return 1;
            }
            0xE2 => {
                let value = io.xdata_read(self.paged(0));
                self.set_acc(value);
            }
            0xF2 => io.xdata_write(self.paged(0), self.acc()),
            _ => return self.carry_bit(io, op),
        }
        2
    }

    /// 72, 82 (ORL / ANL C,bit), 92, A2, B2, C2, D2.
    fn carry_bit<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        let bit = self.fetch();
        match op {
            0x72 | 0x82 => {
                let other = self.read_bit(io, bit);
                let carry = self.carry();
                self.set_carry(if op == 0x72 {
                    carry | other
                } else {
                    carry & other
                });
                2
            }
            0x92 => {
                self.write_bit(io, bit, self.carry());
                2
            }
            0xA2 => {
                let value = self.read_bit(io, bit);
                self.set_carry(value);
                1
            }
            0xB2 => {
                let (addr, mask) = Self::bit_place(bit);
                let on = self.read_latch(addr) & mask == 0;
                self.write_bit(io, bit, on);
                1
            }
            _ => {
                self.write_bit(io, bit, op == 0xD2);
                1
            }
        }
    }

    pub(super) fn column3<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        let acc = self.acc();
        match op {
            0x03 => self.set_acc(acc.rotate_right(1)),
            0x13 => {
                let carry = u8::from(self.carry());
                self.set_carry(acc & 1 != 0);
                self.set_acc((acc >> 1) | (carry << 7));
            }
            0x23 => self.set_acc(acc.rotate_left(1)),
            0x33 => {
                let carry = u8::from(self.carry());
                self.set_carry(acc & 0x80 != 0);
                self.set_acc((acc << 1) | carry);
            }
            0x43 | 0x53 | 0x63 => {
                let addr = self.fetch();
                let other = self.fetch();
                let value = Self::combine(op, self.read_latch(addr), other);
                self.write_direct(io, addr, value);
                return 2;
            }
            0xB3 => self.set_carry(!self.carry()),
            0xC3 => self.set_carry(false),
            0xD3 => self.set_carry(true),
            _ => return self.column3_wide(io, op),
        }
        1
    }

    /// 73, 83, 93, A3, E3, F3 : deux cycles.
    fn column3_wide<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        let acc = u16::from(self.acc());
        match op {
            0x73 => self.state.pc = self.dptr().wrapping_add(acc),
            0x83 => {
                let value = self.code(self.state.pc.wrapping_add(acc));
                self.set_acc(value);
            }
            0x93 => {
                let value = self.code(self.dptr().wrapping_add(acc));
                self.set_acc(value);
            }
            0xA3 => self.set_dptr(self.dptr().wrapping_add(1)),
            0xE3 => {
                let value = io.xdata_read(self.paged(1));
                self.set_acc(value);
            }
            _ => io.xdata_write(self.paged(1), self.acc()),
        }
        2
    }
}
