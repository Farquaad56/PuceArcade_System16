//! Décodage et exécution des instructions MCS-51.

use super::{Mcs51, Mcs51Io, B, PSW};

/// Opérande des colonnes 4 à F : immédiat, direct, @Ri ou Rn.
#[derive(Clone, Copy)]
enum Operand {
    Immediate(u8),
    Direct(u8),
    Indirect(u8),
    Register(u8),
}

impl Mcs51 {
    fn operand(&mut self, op: u8) -> Operand {
        match op & 0x0F {
            4 => Operand::Immediate(self.fetch()),
            5 => Operand::Direct(self.fetch()),
            n @ (6 | 7) => Operand::Indirect(self.reg(n & 1)),
            n => Operand::Register(n & 7),
        }
    }

    fn load<I: Mcs51Io>(&mut self, io: &mut I, from: Operand) -> u8 {
        match from {
            Operand::Direct(a) => self.read_direct(io, a),
            other => self.load_latch(other),
        }
    }

    /// Valeur avant modification (un port donne son registre).
    fn load_latch(&self, from: Operand) -> u8 {
        match from {
            Operand::Immediate(v) => v,
            Operand::Direct(a) => self.read_latch(a),
            Operand::Indirect(a) => self.indirect(a),
            Operand::Register(n) => self.reg(n),
        }
    }

    fn store<I: Mcs51Io>(&mut self, io: &mut I, to: Operand, value: u8) {
        match to {
            Operand::Immediate(_) => {}
            Operand::Direct(a) => self.write_direct(io, a, value),
            Operand::Indirect(a) => self.set_indirect(a, value),
            Operand::Register(n) => self.set_reg(n, value),
        }
    }

    pub(super) fn jump_if(&mut self, taken: bool, offset: u8) {
        if taken {
            let delta = i16::from(offset as i8);
            self.state.pc = self.state.pc.wrapping_add_signed(delta);
        }
    }

    pub(super) fn execute<I: Mcs51Io>(&mut self, io: &mut I) -> u32 {
        let op = self.fetch();
        if op & 0x0F == 1 {
            return self.page_jump(op);
        }
        match op & 0x0F {
            0 => return self.column0(io, op),
            2 => return self.column2(io, op),
            3 => return self.column3(io, op),
            _ => {}
        }
        match op >> 4 {
            0x0 | 0x1 => self.increment(io, op),
            0x2 | 0x3 | 0x9 => self.arithmetic(io, op),
            0x4..=0x6 => self.logic_acc(io, op),
            0x7 | 0x8 | 0xA => self.moves(io, op),
            0xB => self.compare_jump(io, op),
            0xC | 0xD => self.exchange_group(io, op),
            _ => self.move_acc(io, op),
        }
    }

    /// ORL (4x), ANL (5x), XRL (6x).
    pub(super) fn combine(op: u8, a: u8, b: u8) -> u8 {
        match op >> 4 {
            4 => a | b,
            5 => a & b,
            _ => a ^ b,
        }
    }

    fn increment<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        let delta = if op < 0x10 { 1 } else { 0xFF };
        if op & 0x0F == 4 {
            self.set_acc(self.acc().wrapping_add(delta));
        } else {
            let target = self.operand(op);
            let value = self.load_latch(target).wrapping_add(delta);
            self.store(io, target, value);
        }
        1
    }

    /// ADD (2x), ADDC (3x), SUBB (9x).
    fn arithmetic<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        let from = self.operand(op);
        let value = self.load(io, from);
        let a = self.acc();
        let carry = i16::from(op >> 4 != 2 && self.carry());
        let sign: i16 = if op >> 4 == 9 { -1 } else { 1 };
        let sum = |x: i16, y: i16| x + sign * (y + carry);
        let full = sum(i16::from(a), i16::from(value));
        let nibble = sum(i16::from(a & 0x0F), i16::from(value & 0x0F));
        let signed = sum(i16::from(a as i8), i16::from(value as i8));
        self.set_carry(!(0..=0xFF).contains(&full));
        self.set_flag(0x40, !(0..=0x0F).contains(&nibble));
        self.set_flag(0x04, !(-128..=127).contains(&signed));
        self.set_acc(full as u8);
        1
    }

    fn logic_acc<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        let from = self.operand(op);
        let value = self.load(io, from);
        self.set_acc(Self::combine(op, self.acc(), value));
        1
    }

    /// 74-7F (MOV x,#), 84-8F (DIV, MOV dir,x), A4-AF (MUL, MOV x,dir).
    fn moves<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        match op {
            0x74 => {
                let value = self.fetch();
                self.set_acc(value);
                1
            }
            0x75..=0x7F => {
                let target = self.operand(op);
                let value = self.fetch();
                self.store(io, target, value);
                1 + u32::from(op == 0x75)
            }
            0x84 => self.divide(),
            0x85..=0x8F => {
                // MOV dir,dir : la source vient avant la destination
                let from = self.operand(op);
                let value = self.load(io, from);
                let to = self.fetch();
                self.write_direct(io, to, value);
                2
            }
            0xA4 => self.multiply(),
            0xA5 => 1,
            _ => {
                let target = self.operand(op);
                let from = self.fetch();
                let value = self.read_direct(io, from);
                self.store(io, target, value);
                2
            }
        }
    }

    fn multiply(&mut self) -> u32 {
        let product = u16::from(self.acc()) * u16::from(self.sfr(B));
        let [high, low] = product.to_be_bytes();
        self.set_acc(low);
        self.set_sfr(B, high);
        self.set_carry(false);
        self.set_flag(0x04, high != 0);
        4
    }

    fn divide(&mut self) -> u32 {
        let (a, b) = (self.acc(), self.sfr(B));
        if let (Some(q), Some(r)) = (a.checked_div(b), a.checked_rem(b)) {
            self.set_acc(q);
            self.set_sfr(B, r);
        }
        self.set_carry(false);
        self.set_flag(0x04, b == 0);
        4
    }

    /// CJNE : A,# (B4) ; A,dir (B5) ; @Ri,# et Rn,#.
    fn compare_jump<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        let (left, right) = if op & 0x0F < 6 {
            let from = self.operand(op);
            (self.acc(), self.load(io, from))
        } else {
            let target = self.operand(op);
            let left = self.load(io, target);
            (left, self.fetch())
        };
        let offset = self.fetch();
        self.set_carry(left < right);
        self.jump_if(left != right, offset);
        2
    }

    /// C4-CF (SWAP, XCH) et D4-DF (DA, DJNZ, XCHD).
    fn exchange_group<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        match op {
            0xC4 => self.set_acc(self.acc().rotate_left(4)),
            0xC5..=0xCF => {
                let target = self.operand(op);
                let value = self.load(io, target);
                let acc = self.acc();
                self.store(io, target, acc);
                self.set_acc(value);
            }
            0xD4 => self.decimal_adjust(),
            0xD6 | 0xD7 => {
                let addr = self.reg(op & 1);
                let (a, m) = (self.acc(), self.indirect(addr));
                self.set_acc((a & 0xF0) | (m & 0x0F));
                self.set_indirect(addr, (m & 0xF0) | (a & 0x0F));
            }
            _ => return self.decrement_jump(io, op),
        }
        1
    }

    /// DJNZ dir (D5) et DJNZ Rn (D8-DF).
    fn decrement_jump<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        let target = self.operand(op);
        let value = self.load_latch(target).wrapping_sub(1);
        self.store(io, target, value);
        let offset = self.fetch();
        self.jump_if(value != 0, offset);
        2
    }

    fn decimal_adjust(&mut self) {
        let mut value = u16::from(self.acc());
        if value & 0x0F > 9 || self.sfr(PSW) & 0x40 != 0 {
            value += 0x06;
        }
        if value & 0x1F0 > 0x90 || self.carry() {
            value += 0x60;
        }
        if value > 0xFF {
            self.set_carry(true);
        }
        self.set_acc(value as u8);
    }

    /// E4-EF (CLR A, MOV A,x) et F4-FF (CPL A, MOV x,A).
    fn move_acc<I: Mcs51Io>(&mut self, io: &mut I, op: u8) -> u32 {
        match op {
            0xE4 => self.set_acc(0),
            0xF4 => self.set_acc(!self.acc()),
            0xE5..=0xEF => {
                let from = self.operand(op);
                let value = self.load(io, from);
                self.set_acc(value);
            }
            _ => {
                let target = self.operand(op);
                let acc = self.acc();
                self.store(io, target, acc);
            }
        }
        1
    }
}
