//! MCS-48 data transfer operations: MOV, XCH, XCHD, MOVP, MOVP3, MOVX, SEL, CLR/CPL F0/F1.

use crate::state::Mcs48;

// PSW flag bits (used by ALU; kept here for reference)
const F_FLAG: u8 = 0x20; // bit 5 - user flag F0
const B_FLAG: u8 = 0x10; // bit 4 - register bank select

/// Get the base index for the current register bank.
fn regbank_base(cpu: &Mcs48) -> usize {
    if cpu.psw & B_FLAG != 0 {
        24 // Bank 1 at indices 24-31
    } else {
        0 // Bank 0 at indices 0-7
    }
}

/// Execute MOV A, #n (immediate).
pub fn execute_mov_a_imm(cpu: &mut Mcs48, dat: u8) {
    cpu.a = dat;
}

/// Execute MOV A, Rr.
pub fn execute_mov_a_r(cpu: &mut Mcs48, reg: u8) {
    let idx = regbank_base(cpu) + reg as usize;
    cpu.a = cpu.regbank[idx];
}

/// Execute MOV A, @R0 or @R1 (indirect).
pub fn execute_mov_a_indir(cpu: &mut Mcs48, reg: u8) {
    let idx = regbank_base(cpu) + reg as usize;
    let addr = cpu.regbank[idx] as usize;
    cpu.a = cpu.ram[addr];
}

/// Execute MOV Rr, A.
pub fn execute_mov_r_a(cpu: &mut Mcs48, reg: u8) {
    let idx = regbank_base(cpu) + reg as usize;
    cpu.regbank[idx] = cpu.a;
}

/// Execute MOV Rr, #n (immediate).
pub fn execute_mov_r_imm(cpu: &mut Mcs48, reg: u8, dat: u8) {
    let idx = regbank_base(cpu) + reg as usize;
    cpu.regbank[idx] = dat;
}

/// Execute MOV @R0/A or @R1/A (indirect store).
pub fn execute_mov_indir_a(cpu: &mut Mcs48, reg: u8) {
    let idx = regbank_base(cpu) + reg as usize;
    let addr = cpu.regbank[idx] as usize;
    cpu.ram[addr] = cpu.a;
}

/// Execute MOV @R0/#n or @R1/#n (indirect store immediate).
pub fn execute_mov_indir_imm(cpu: &mut Mcs48, reg: u8, dat: u8) {
    let idx = regbank_base(cpu) + reg as usize;
    let addr = cpu.regbank[idx] as usize;
    cpu.ram[addr] = dat;
}

/// Execute MOV A, T (timer).
pub fn execute_mov_a_t(cpu: &mut Mcs48) {
    cpu.a = cpu.timer;
}

/// Execute MOV T, A.
pub fn execute_mov_t_a(cpu: &mut Mcs48) {
    cpu.timer = cpu.a;
}

/// Execute MOV PSW, A (changes active register bank).
pub fn execute_mov_psw_a(cpu: &mut Mcs48) {
    // Per MAME: m_psw = m_a & ~0x08; update_regptr();
    // Only bit 3 is cleared; bits 4-7 from A are preserved.
    cpu.psw = cpu.a & !0x08;
}

/// Execute MOV A, PSW.
pub fn execute_mov_a_psw(cpu: &mut Mcs48) {
    // Return PSW with F0 bit forced to 1 (per MAME spec)
    cpu.a = cpu.psw | F_FLAG;
}

/// Execute XCH A, Rr.
pub fn execute_xch_a_r(cpu: &mut Mcs48, reg: u8) {
    let idx = regbank_base(cpu) + reg as usize;
    std::mem::swap(&mut cpu.a, &mut cpu.regbank[idx]);
}

/// Execute XCH A, @R0 or @R1.
pub fn execute_xch_a_indir(cpu: &mut Mcs48, reg: u8) {
    let idx = regbank_base(cpu) + reg as usize;
    let addr = cpu.regbank[idx] as usize;
    std::mem::swap(&mut cpu.a, &mut cpu.ram[addr]);
}

/// Execute XCHD A, @R0 or @R1 (exchange low nibbles).
pub fn execute_xchd_a_indir(cpu: &mut Mcs48, reg: u8) {
    let idx = regbank_base(cpu) + reg as usize;
    let addr = cpu.regbank[idx] as usize;
    let oldram = cpu.ram[addr];
    cpu.ram[addr] = (oldram & 0xf0) | (cpu.a & 0x0f);
    cpu.a = (cpu.a & 0xf0) | (oldram & 0x0f);
}

/// Execute MOVP A, @A (page of PC).
pub fn execute_movp_a(cpu: &mut Mcs48) {
    // Read from ROM at address formed by PC page + A
    let addr = ((cpu.prevpc as usize & 0xf00) | cpu.a as usize) % cpu.rom.len();
    cpu.a = cpu.rom[addr];
}

/// Execute MOVP3 A, @A (page 0x300).
pub fn execute_movp3_a(cpu: &mut Mcs48) {
    // Read from ROM at address 0x300 + A
    let addr = (0x300 | cpu.a as usize) % cpu.rom.len();
    cpu.a = cpu.rom[addr];
}

/// Execute MOVX A, @R0 or @R1 (external read via bus).
pub fn execute_movx_a_indir<B: crate::state::Mcs48Bus>(cpu: &mut Mcs48, reg: u8, bus: &mut B) {
    let idx = regbank_base(cpu) + reg as usize;
    let addr = cpu.regbank[idx];
    // Use P2 for high address bits (via a11), P0/P1 for data/address
    bus.p2_out(addr);
    cpu.a = bus.bus_in();
}

/// Execute MOVX @R0/A or @R1/A (external write via bus).
pub fn execute_movx_indir_a<B: crate::state::Mcs48Bus>(cpu: &mut Mcs48, reg: u8, bus: &mut B) {
    let idx = regbank_base(cpu) + reg as usize;
    let addr = cpu.regbank[idx];
    bus.p2_out(addr);
    bus.bus_out(cpu.a);
}

/// Execute SEL RB0 (select register bank 0).
pub fn execute_sel_rb0(cpu: &mut Mcs48) {
    cpu.psw &= !B_FLAG;
}

/// Execute SEL RB1 (select register bank 1).
pub fn execute_sel_rb1(cpu: &mut Mcs48) {
    cpu.psw |= B_FLAG;
}

/// Execute SEL MB0 (select memory bank 0).
pub fn execute_sel_mb0(cpu: &mut Mcs48) {
    cpu.a11 = 0x000;
}

/// Execute SEL MB1 (select memory bank 1).
pub fn execute_sel_mb1(cpu: &mut Mcs48) {
    cpu.a11 = 0x800;
}

/// Execute CLR F0.
pub fn execute_clr_f0(cpu: &mut Mcs48) {
    cpu.psw &= !F_FLAG;
}

/// Execute CPL F0.
pub fn execute_cpl_f0(cpu: &mut Mcs48) {
    cpu.psw ^= F_FLAG;
}

/// Execute CLR F1.
pub fn execute_clr_f1(cpu: &mut Mcs48) {
    cpu.f1 = false;
}

/// Execute CPL F1.
pub fn execute_cpl_f1(cpu: &mut Mcs48) {
    cpu.f1 = !cpu.f1;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_cpu() -> Mcs48 {
        let rom = vec![0x00u8; 1024];
        Mcs48::new(&rom)
    }

    #[test]
    fn test_mov_a_imm() {
        let mut cpu = make_cpu();
        execute_mov_a_imm(&mut cpu, 0xAB);
        assert_eq!(cpu.a, 0xAB);
    }

    #[test]
    fn test_mov_r_a_and_back() {
        let mut cpu = make_cpu();
        cpu.a = 0x42;
        execute_mov_r_a(&mut cpu, 3);
        assert_eq!(cpu.regbank[3], 0x42);

        cpu.a = 0xFF;
        execute_mov_a_r(&mut cpu, 3);
        assert_eq!(cpu.a, 0x42);
    }

    #[test]
    fn test_sel_rb1_then_mov() {
        // Task spec: SEL RB1 puis MOV R0,#5 -> ram[24] == 5
        let mut cpu = make_cpu();
        execute_sel_rb1(&mut cpu);
        assert_ne!(cpu.psw & B_FLAG, 0);

        execute_mov_r_imm(&mut cpu, 0, 5);
        // Bank 1 is at index 24, so R0 in bank 1 is regbank[24]
        assert_eq!(cpu.regbank[24], 5);
    }

    #[test]
    fn test_sel_rb0_restores_bank() {
        let mut cpu = make_cpu();
        execute_sel_rb1(&mut cpu);
        execute_mov_r_imm(&mut cpu, 0, 0xAA);

        execute_sel_rb0(&mut cpu);
        assert_eq!(cpu.psw & B_FLAG, 0);
        execute_mov_r_imm(&mut cpu, 0, 0xBB);
        // Bank 0 R0 should be at index 0
        assert_eq!(cpu.regbank[0], 0xBB);
        // Bank 1 R0 should still be at index 24
        assert_eq!(cpu.regbank[24], 0xAA);
    }

    #[test]
    fn test_mov_psw_a_changes_bank() {
        let mut cpu = make_cpu();
        cpu.a = B_FLAG; // Set bit 4 to select bank 1
        execute_mov_psw_a(&mut cpu);
        assert_ne!(cpu.psw & B_FLAG, 0);

        // Now write to R0 - should go to bank 1 (index 24)
        execute_mov_r_imm(&mut cpu, 0, 0x77);
        assert_eq!(cpu.regbank[24], 0x77);
    }

    #[test]
    fn test_xch_a_r() {
        let mut cpu = make_cpu();
        cpu.a = 0x11;
        cpu.regbank[2] = 0x22;
        execute_xch_a_r(&mut cpu, 2);
        assert_eq!(cpu.a, 0x22);
        assert_eq!(cpu.regbank[2], 0x11);
    }

    #[test]
    fn test_mov_indir() {
        let mut cpu = make_cpu();
        // Set R0 to point to RAM address 10
        execute_mov_r_imm(&mut cpu, 0, 10);
        // Store A at [R0]
        cpu.a = 0xDE;
        execute_mov_indir_a(&mut cpu, 0);
        assert_eq!(cpu.ram[10], 0xDE);

        // Load from [R0] into A
        cpu.a = 0x00;
        execute_mov_a_indir(&mut cpu, 0);
        assert_eq!(cpu.a, 0xDE);
    }

    #[test]
    fn test_xchd_a_indir() {
        let mut cpu = make_cpu();
        // Set R0 to point to RAM address 5
        execute_mov_r_imm(&mut cpu, 0, 5);
        cpu.ram[5] = 0xAB;
        cpu.a = 0xCD;

        execute_xchd_a_indir(&mut cpu, 0);

        // Low nibbles exchanged: A was CD (low D), RAM was AB (low B)
        assert_eq!(cpu.a, 0xCB); // High C from original A, low B from RAM
        assert_eq!(cpu.ram[5], 0xAD); // High A from original RAM, low D from A
    }

    #[test]
    fn test_movp_a() {
        let mut cpu = make_cpu();
        // Fill ROM page with known values
        for i in 0..256 {
            cpu.rom[0x100 + i] = (i * 2) as u8;
        }

        cpu.prevpc = 0x1FF; // PC is in page 0x100
        cpu.a = 0x3F;
        execute_movp_a(&mut cpu);
        // Should read from ROM[0x100 + 0x3F] = 0x7E
        assert_eq!(cpu.a, 0x7E);
    }

    #[test]
    fn test_movp3_a() {
        let mut cpu = make_cpu();
        // Fill ROM page 0x300 with known values
        for i in 0..256 {
            cpu.rom[0x300 + i] = (i.wrapping_sub(10)) as u8;
        }

        cpu.a = 0x40;
        execute_movp3_a(&mut cpu);
        // Reads ROM[0x340]; that slot was filled with (64 - 10) = 54
        assert_eq!(cpu.a, 54);
    }

    #[test]
    fn test_clr_cpl_f0() {
        let mut cpu = make_cpu();
        execute_cpl_f0(&mut cpu);
        assert_ne!(cpu.psw & F_FLAG, 0);

        execute_clr_f0(&mut cpu);
        assert_eq!(cpu.psw & F_FLAG, 0);
    }

    #[test]
    fn test_clr_cpl_f1() {
        let mut cpu = make_cpu();
        execute_cpl_f1(&mut cpu);
        assert!(cpu.f1);

        execute_clr_f1(&mut cpu);
        assert!(!cpu.f1);
    }

    #[test]
    fn test_sel_mb0_mb1() {
        let mut cpu = make_cpu();
        execute_sel_mb1(&mut cpu);
        assert_eq!(cpu.a11, 0x800);

        execute_sel_mb0(&mut cpu);
        assert_eq!(cpu.a11, 0x000);
    }

    #[test]
    fn test_mov_t_a_and_back() {
        let mut cpu = make_cpu();
        cpu.a = 0x55;
        execute_mov_t_a(&mut cpu);
        assert_eq!(cpu.timer, 0x55);

        cpu.a = 0xFF;
        execute_mov_a_t(&mut cpu);
        assert_eq!(cpu.a, 0x55);
    }
}
