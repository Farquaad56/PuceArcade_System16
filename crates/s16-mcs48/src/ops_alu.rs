//! MCS-48 ALU operations: ADD, ADC, ANL, ORL, XRL, INC, DEC, CLR, CPL, SWAP, DA, rotations.

use crate::state::Mcs48;

// Flag bits in PSW
const C_FLAG: u8 = 0x80; // bit 7 - carry
const A_FLAG: u8 = 0x40; // bit 6 - auxiliary carry (half-carry)

/// Execute ADD A, src. Sets C and AC flags.
pub fn execute_add(cpu: &mut Mcs48, dat: u8) {
    let temp = cpu.a as u16 + dat as u16;
    let temp4 = (cpu.a & 0x0f) as u16 + (dat & 0x0f) as u16;

    cpu.psw &= !(C_FLAG | A_FLAG);
    if temp4 > 0x0f {
        cpu.psw |= A_FLAG;
    }
    if temp > 0xff {
        cpu.psw |= C_FLAG;
    }
    cpu.a = (temp & 0xff) as u8;
}

/// Execute ADDC A, src. Sets C and AC flags.
pub fn execute_addc(cpu: &mut Mcs48, dat: u8) {
    let carryin = if cpu.psw & C_FLAG != 0 { 1 } else { 0 };
    let temp = cpu.a as u16 + dat as u16 + carryin;
    let temp4 = (cpu.a & 0x0f) as u16 + (dat & 0x0f) as u16 + carryin;

    cpu.psw &= !(C_FLAG | A_FLAG);
    if temp4 > 0x0f {
        cpu.psw |= A_FLAG;
    }
    if temp > 0xff {
        cpu.psw |= C_FLAG;
    }
    cpu.a = (temp & 0xff) as u8;
}

/// Execute ANL A, src.
pub fn execute_anl(cpu: &mut Mcs48, dat: u8) {
    cpu.a &= dat;
}

/// Execute ORL A, src.
pub fn execute_orl(cpu: &mut Mcs48, dat: u8) {
    cpu.a |= dat;
}

/// Execute XRL A, src.
pub fn execute_xrl(cpu: &mut Mcs48, dat: u8) {
    cpu.a ^= dat;
}

/// Execute INC A. Does not affect flags.
pub fn execute_inc_a(cpu: &mut Mcs48) {
    cpu.a = cpu.a.wrapping_add(1);
}

/// Execute DEC A. Does not affect flags.
pub fn execute_dec_a(cpu: &mut Mcs48) {
    cpu.a = cpu.a.wrapping_sub(1);
}

/// Execute INC Rr. Does not affect flags.
pub fn execute_inc_r(cpu: &mut Mcs48, reg: u8) {
    let idx = (cpu.psw >> 4) as usize * 8 + reg as usize;
    cpu.regbank[idx] = cpu.regbank[idx].wrapping_add(1);
}

/// Execute DEC Rr. Does not affect flags.
pub fn execute_dec_r(cpu: &mut Mcs48, reg: u8) {
    let idx = (cpu.psw >> 4) as usize * 8 + reg as usize;
    cpu.regbank[idx] = cpu.regbank[idx].wrapping_sub(1);
}

/// Execute CLR A.
pub fn execute_clr_a(cpu: &mut Mcs48) {
    cpu.a = 0;
}

/// Execute CPL A.
pub fn execute_cpl_a(cpu: &mut Mcs48) {
    cpu.a ^= 0xff;
}

/// Execute SWAP A (swap nibbles).
pub fn execute_swap_a(cpu: &mut Mcs48) {
    cpu.a = cpu.a.rotate_right(4);
}

/// Execute DA A (decimal adjust after addition).
pub fn execute_da_a(cpu: &mut Mcs48) {
    if (cpu.a & 0x0f) > 0x09 || cpu.psw & A_FLAG != 0 {
        if cpu.a > 0xf9 {
            cpu.psw |= C_FLAG;
        }
        cpu.a = cpu.a.wrapping_add(0x06);
    }
    if (cpu.a & 0xf0) > 0x90 || cpu.psw & C_FLAG != 0 {
        cpu.a = cpu.a.wrapping_add(0x60);
        cpu.psw |= C_FLAG;
    }
}

/// Execute RL A (rotate left).
pub fn execute_rl_a(cpu: &mut Mcs48) {
    cpu.a = cpu.a.rotate_left(1);
}

/// Execute RLC A (rotate left through carry).
pub fn execute_rlc_a(cpu: &mut Mcs48) {
    let newc = cpu.a & 0x80;
    let old_carry = if cpu.psw & C_FLAG != 0 { 1 } else { 0 };
    cpu.a = (cpu.a << 1) | old_carry;
    cpu.psw &= !C_FLAG;
    if newc != 0 {
        cpu.psw |= C_FLAG;
    }
}

/// Execute RR A (rotate right).
pub fn execute_rr_a(cpu: &mut Mcs48) {
    cpu.a = cpu.a.rotate_right(1);
}

/// Execute RRC A (rotate right through carry).
pub fn execute_rrc_a(cpu: &mut Mcs48) {
    let newc = (cpu.a << 7) & 0x80;
    let old_carry = if cpu.psw & C_FLAG != 0 { 1 } else { 0 };
    cpu.a = (cpu.a >> 1) | (old_carry << 7);
    cpu.psw &= !C_FLAG;
    if newc != 0 {
        cpu.psw |= C_FLAG;
    }
}

/// Execute CLR C.
pub fn execute_clr_c(cpu: &mut Mcs48) {
    cpu.psw &= !C_FLAG;
}

/// Execute CPL C.
pub fn execute_cpl_c(cpu: &mut Mcs48) {
    cpu.psw ^= C_FLAG;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_cpu() -> Mcs48 {
        let rom = vec![0x00u8; 1024];
        Mcs48::new(&rom)
    }

    #[test]
    fn test_add_no_carry() {
        let mut cpu = make_cpu();
        cpu.a = 0x3A;
        execute_add(&mut cpu, 0xC6);
        assert_eq!(cpu.a, 0x00);
        assert_ne!(cpu.psw & C_FLAG, 0); // carry set
        assert_ne!(cpu.psw & A_FLAG, 0); // aux carry set (0xA + 0x6 = 0x10)
    }

    #[test]
    fn test_add_aux_carry_only() {
        let mut cpu = make_cpu();
        cpu.a = 0x01;
        execute_add(&mut cpu, 0x0F);
        assert_eq!(cpu.a, 0x10);
        assert_ne!(cpu.psw & A_FLAG, 0); // aux carry set (0x1 + 0xF = 0x10)
        assert_eq!(cpu.psw & C_FLAG, 0); // no full carry
    }

    #[test]
    fn test_addc_with_carry() {
        let mut cpu = make_cpu();
        cpu.a = 0xFF;
        cpu.psw |= C_FLAG;
        execute_addc(&mut cpu, 0x01);
        assert_eq!(cpu.a, 0x01); // 255 + 1 + carry(1) = 257 -> low byte 1
        assert_ne!(cpu.psw & C_FLAG, 0);
    }

    #[test]
    fn test_anl() {
        let mut cpu = make_cpu();
        cpu.a = 0xFF;
        execute_anl(&mut cpu, 0xF0);
        assert_eq!(cpu.a, 0xF0);
    }

    #[test]
    fn test_orl() {
        let mut cpu = make_cpu();
        cpu.a = 0x0F;
        execute_orl(&mut cpu, 0xF0);
        assert_eq!(cpu.a, 0xFF);
    }

    #[test]
    fn test_xrl() {
        let mut cpu = make_cpu();
        cpu.a = 0xFF;
        execute_xrl(&mut cpu, 0x55);
        assert_eq!(cpu.a, 0xAA);
    }

    #[test]
    fn test_inc_a() {
        let mut cpu = make_cpu();
        cpu.a = 0xFF;
        execute_inc_a(&mut cpu);
        assert_eq!(cpu.a, 0x00);
    }

    #[test]
    fn test_dec_a() {
        let mut cpu = make_cpu();
        cpu.a = 0x00;
        execute_dec_a(&mut cpu);
        assert_eq!(cpu.a, 0xFF);
    }

    #[test]
    fn test_clr_a() {
        let mut cpu = make_cpu();
        cpu.a = 0xAB;
        execute_clr_a(&mut cpu);
        assert_eq!(cpu.a, 0x00);
    }

    #[test]
    fn test_cpl_a() {
        let mut cpu = make_cpu();
        cpu.a = 0x55;
        execute_cpl_a(&mut cpu);
        assert_eq!(cpu.a, 0xAA);
    }

    #[test]
    fn test_swap_a() {
        let mut cpu = make_cpu();
        cpu.a = 0xAB;
        execute_swap_a(&mut cpu);
        assert_eq!(cpu.a, 0xBA);
    }

    #[test]
    fn test_da_a_basic() {
        // After adding 9 + 1 in BCD, DA should produce 10 (0x10)
        let mut cpu = make_cpu();
        cpu.a = 0x0A; // result of 9+1 without adjustment
        execute_da_a(&mut cpu);
        assert_eq!(cpu.a, 0x10);
    }

    #[test]
    fn test_rl_a() {
        let mut cpu = make_cpu();
        cpu.a = 0x80;
        execute_rl_a(&mut cpu);
        assert_eq!(cpu.a, 0x01);
    }

    #[test]
    fn test_rlc_a_carry_out() {
        let mut cpu = make_cpu();
        cpu.a = 0x80;
        cpu.psw &= !C_FLAG; // clear carry first
        execute_rlc_a(&mut cpu);
        assert_eq!(cpu.a, 0x00);
        assert_ne!(cpu.psw & C_FLAG, 0); // bit 7 went to carry
    }

    #[test]
    fn test_rr_a() {
        let mut cpu = make_cpu();
        cpu.a = 0x01;
        execute_rr_a(&mut cpu);
        assert_eq!(cpu.a, 0x80);
    }

    #[test]
    fn test_clr_c() {
        let mut cpu = make_cpu();
        cpu.psw |= C_FLAG;
        execute_clr_c(&mut cpu);
        assert_eq!(cpu.psw & C_FLAG, 0);
    }

    #[test]
    fn test_cpl_c() {
        let mut cpu = make_cpu();
        execute_cpl_c(&mut cpu);
        assert_ne!(cpu.psw & C_FLAG, 0);
        execute_cpl_c(&mut cpu);
        assert_eq!(cpu.psw & C_FLAG, 0);
    }

    #[test]
    fn test_inc_r() {
        let mut cpu = make_cpu();
        cpu.regbank[0] = 0x3F;
        execute_inc_r(&mut cpu, 0);
        assert_eq!(cpu.regbank[0], 0x40);
    }

    #[test]
    fn test_dec_r() {
        let mut cpu = make_cpu();
        cpu.regbank[1] = 0x40;
        execute_dec_r(&mut cpu, 1);
        assert_eq!(cpu.regbank[1], 0x3F);
    }
}
