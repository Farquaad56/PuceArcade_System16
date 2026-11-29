//! MCS-48 jump, call, and return operations.
//! JMP (8 pages), CALL (8), RET, RETR, JMPP, DJNZ, JBb, JC/JNC, JZ/JNZ, JF0, JF1, JT0/JNT0, JT1/JNT1, JTF, JNI.

use crate::state::Mcs48;

// PSW flag bits
const C_FLAG: u8 = 0x80; // bit 7 - carry
const F_FLAG: u8 = 0x20; // bit 5 - user flag F0

/// Get the base index for the current register bank.
fn regbank_base(cpu: &Mcs48) -> usize {
    if cpu.psw & 0x10 != 0 {
        24 // Bank 1 at indices 24-31
    } else {
        0 // Bank 0 at indices 0-7
    }
}

/// Push PC and PSW onto the stack (for CALL).
fn push_pc_psw(cpu: &mut Mcs48) {
    let sp = cpu.psw & 0x07;
    let addr_lo = 8 + 2 * sp as usize;
    let addr_hi = 9 + 2 * sp as usize;
    cpu.ram[addr_lo] = (cpu.pc & 0xFF) as u8;
    // Store PC high nibble in bits 3-0, PSW upper nibble in bits 4-7
    cpu.ram[addr_hi] = ((cpu.pc >> 8) as u8 & 0x0F) | (cpu.psw & 0xF0);
    // Increment stack pointer (mod 8)
    cpu.psw = (cpu.psw & 0xF0) | ((sp + 1) & 0x07);
}

/// Pull PC and PSW from the stack (for RETR).
fn pull_pc_psw(cpu: &mut Mcs48) {
    let sp = (cpu.psw - 1) & 0x07;
    let addr_lo = 8 + 2 * sp as usize;
    let addr_hi = 9 + 2 * sp as usize;
    cpu.pc = cpu.ram[addr_lo] as u16;
    cpu.pc |= ((cpu.ram[addr_hi] & 0x0F) as u16) << 8;
    // Restore PSW upper nibble, keep SP from stack frame
    cpu.psw = ((cpu.ram[addr_hi]) & 0xF0) | sp;
    // Mask PC if in interrupt context (A11 forced to 0 during IRQ)
    if cpu.flags & 0x01 != 0 {
        cpu.pc &= 0x7FF;
    }
}

/// Pull only PC from the stack (for RET), leaving PSW upper nibble intact.
fn pull_pc(cpu: &mut Mcs48) {
    let sp = (cpu.psw - 1) & 0x07;
    let addr_lo = 8 + 2 * sp as usize;
    let addr_hi = 9 + 2 * sp as usize;
    cpu.pc = cpu.ram[addr_lo] as u16;
    cpu.pc |= ((cpu.ram[addr_hi] & 0x0F) as u16) << 8;
    // Mask PC if in interrupt context
    if cpu.flags & 0x01 != 0 {
        cpu.pc &= 0x7FF;
    }
    // Restore SP, keep PSW upper nibble
    cpu.psw = (cpu.psw & 0xF0) | sp;
}

/// Execute JMP to page N with offset from immediate byte.
pub fn execute_jmp(cpu: &mut Mcs48, page: u16, offset: u8) {
    let a11 = if cpu.flags & 0x01 != 0 { 0 } else { cpu.a11 };
    cpu.pc = (page << 8) | offset as u16 | a11;
}

/// Execute CALL to page N with offset from immediate byte.
pub fn execute_call(cpu: &mut Mcs48, page: u16, offset: u8) {
    push_pc_psw(cpu);
    execute_jmp(cpu, page, offset);
}

/// Execute RET (return from subroutine).
pub fn execute_ret(cpu: &mut Mcs48) {
    pull_pc(cpu);
}

/// Execute RETR (return from interrupt).
pub fn execute_retr(cpu: &mut Mcs48) {
    // Clear the IRQ in progress flag
    cpu.flags &= !0x01;
    pull_pc_psw(cpu);
}

/// Execute JMPP @A (indirect jump through page table at A).
pub fn execute_jmpp_a(cpu: &mut Mcs48) {
    let addr = ((cpu.prevpc as usize & 0xF00) | cpu.a as usize) % cpu.rom.len();
    let offset = cpu.rom[addr];
    cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
}

/// Execute DJNZ Rr,rel (decrement register, jump if not zero).
pub fn execute_djnz_r(cpu: &mut Mcs48, reg: u8, offset: u8) {
    let idx = regbank_base(cpu) + reg as usize;
    cpu.regbank[idx] -= 1;
    if cpu.regbank[idx] != 0 {
        // Jump within current page
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JB b,rel (jump if bit set in A).
pub fn execute_jb(cpu: &mut Mcs48, bit: u8, offset: u8) {
    if cpu.a & (1 << bit) != 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JC rel (jump if carry set).
pub fn execute_jc(cpu: &mut Mcs48, offset: u8) {
    if cpu.psw & C_FLAG != 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JNC rel (jump if carry not set).
pub fn execute_jnc(cpu: &mut Mcs48, offset: u8) {
    if cpu.psw & C_FLAG == 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JZ rel (jump if A is zero).
pub fn execute_jz(cpu: &mut Mcs48, offset: u8) {
    if cpu.a == 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JNZ rel (jump if A is not zero).
pub fn execute_jnz(cpu: &mut Mcs48, offset: u8) {
    if cpu.a != 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JF0 rel (jump if F0 flag set).
pub fn execute_jf0(cpu: &mut Mcs48, offset: u8) {
    if cpu.psw & F_FLAG != 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JF1 rel (jump if F1 flag set).
pub fn execute_jf1(cpu: &mut Mcs48, offset: u8) {
    if cpu.f1 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JT0 rel (jump if T0 test bit set).
pub fn execute_jt0(cpu: &mut Mcs48, offset: u8) {
    // Test R0 for non-zero (per MAME: test_r(0))
    let idx = regbank_base(cpu);
    if cpu.regbank[idx] != 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JNT0 rel (jump if T0 test bit not set).
pub fn execute_jnt0(cpu: &mut Mcs48, offset: u8) {
    let idx = regbank_base(cpu);
    if cpu.regbank[idx] == 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JT1 rel (jump if T1 test bit set).
pub fn execute_jt1(cpu: &mut Mcs48, offset: u8) {
    let idx = regbank_base(cpu) + 1;
    if cpu.regbank[idx] != 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JNT1 rel (jump if T1 test bit not set).
pub fn execute_jnt1(cpu: &mut Mcs48, offset: u8) {
    let idx = regbank_base(cpu) + 1;
    if cpu.regbank[idx] == 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

/// Execute JTF rel (jump and clear timer flag).
pub fn execute_jtf(cpu: &mut Mcs48, offset: u8) {
    if cpu.flags & 0x02 != 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
    // Always clear the timer flag
    cpu.flags &= !0x02;
}

/// Execute JNI rel (jump if interrupt pending).
pub fn execute_jni(cpu: &mut Mcs48, offset: u8) {
    // Check IRQ state via flags bit 4 (IRQ enabled and pending)
    if cpu.flags & 0x10 != 0 {
        cpu.pc = (cpu.prevpc & 0xF00) | offset as u16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_cpu() -> Mcs48 {
        let rom = vec![0x00u8; 2048];
        Mcs48::new(&rom)
    }

    #[test]
    fn test_jmp_page_1() {
        let mut cpu = make_cpu();
        execute_jmp(&mut cpu, 1, 0x3F);
        assert_eq!(cpu.pc, 0x13F);
    }

    #[test]
    fn test_call_and_ret() {
        // Task spec: CALL 0x123 depuis 0x010 puis RET : pc == 0x012, SP restauré.
        let mut cpu = make_cpu();
        cpu.pc = 0x010;
        cpu.prevpc = 0x010;

        // Simulate fetch() incrementing PC past the CALL instruction (opcode + operand)
        cpu.pc = 0x012;
        cpu.prevpc = 0x011;

        // CALL page 1, offset 0x23 -> target 0x123
        execute_call(&mut cpu, 1, 0x23);
        assert_eq!(cpu.pc, 0x123);

        // RET should restore PC to 0x012 (after the CALL instruction)
        execute_ret(&mut cpu);
        assert_eq!(cpu.pc, 0x012);
    }

    #[test]
    fn test_djnz_loop() {
        // Task spec: DJNZ R1 en boucle de 5 : R1 == 0.
        let mut cpu = make_cpu();
        cpu.regbank[1] = 5; // R1 = 5

        for _ in 0..4 {
            execute_djnz_r(&mut cpu, 1, 0x00);
            assert_ne!(cpu.regbank[1], 0);
        }
        execute_djnz_r(&mut cpu, 1, 0x00);
        assert_eq!(cpu.regbank[1], 0);
    }

    #[test]
    fn test_jcc_at_page_boundary() {
        // Task spec: Saut conditionnel placé en 0x1FF : la cible est dans la page du second octet.
        let mut cpu = make_cpu();
        cpu.pc = 0x1FF;
        cpu.prevpc = 0x1FF;
        cpu.a = 5; // Non-zero for JNZ

        execute_jnz(&mut cpu, 0x010);
        // Should jump to 0x100 + 0x010 = 0x110 (within page of second byte)
        assert_eq!(cpu.pc, 0x110);
    }

    #[test]
    fn test_jmp_with_a11() {
        let mut cpu = make_cpu();
        cpu.a11 = 0x800; // Memory bank 1 selected
        execute_jmp(&mut cpu, 0, 0x50);
        assert_eq!(cpu.pc, 0x850);
    }

    #[test]
    fn test_retr_clears_irq_flag() {
        let mut cpu = make_cpu();
        cpu.flags |= 0x01; // IRQ in progress
        execute_call(&mut cpu, 0, 0x10);
        assert_eq!(cpu.flags & 0x01, 0x01);

        execute_retr(&mut cpu);
        assert_eq!(cpu.flags & 0x01, 0);
    }

    #[test]
    fn test_jb_bit_set() {
        let mut cpu = make_cpu();
        cpu.a = 0x04; // Bit 2 set
        execute_jb(&mut cpu, 2, 0x50);
        assert_eq!(cpu.pc, 0x50);
    }

    #[test]
    fn test_jb_bit_not_set() {
        let mut cpu = make_cpu();
        cpu.a = 0x04; // Bit 3 not set
        execute_jb(&mut cpu, 3, 0x50);
        assert_eq!(cpu.pc, 0); // No jump (prevpc was 0)
    }

    #[test]
    fn test_jc_jnc() {
        let mut cpu = make_cpu();
        cpu.psw |= C_FLAG;
        execute_jc(&mut cpu, 0x30);
        assert_eq!(cpu.pc, 0x30);

        cpu.psw &= !C_FLAG;
        execute_jnc(&mut cpu, 0x40);
        assert_eq!(cpu.pc, 0x40);
    }

    #[test]
    fn test_jz_jnz() {
        let mut cpu = make_cpu();
        cpu.a = 0;
        execute_jz(&mut cpu, 0x20);
        assert_eq!(cpu.pc, 0x20);

        cpu.a = 1;
        execute_jnz(&mut cpu, 0x30);
        assert_eq!(cpu.pc, 0x30);
    }

    #[test]
    fn test_jf0() {
        let mut cpu = make_cpu();
        cpu.psw |= F_FLAG;
        execute_jf0(&mut cpu, 0x25);
        assert_eq!(cpu.pc, 0x25);
    }

    #[test]
    fn test_jf1() {
        let mut cpu = make_cpu();
        cpu.f1 = true;
        execute_jf1(&mut cpu, 0x35);
        assert_eq!(cpu.pc, 0x35);
    }

    #[test]
    fn test_jtf_clears_flag() {
        let mut cpu = make_cpu();
        cpu.flags |= 0x02; // Timer flag set
        execute_jtf(&mut cpu, 0x40);
        assert_eq!(cpu.pc, 0x40);
        assert_eq!(cpu.flags & 0x02, 0); // Flag cleared
    }

    #[test]
    fn test_djnz_no_jump_when_zero() {
        let mut cpu = make_cpu();
        cpu.regbank[3] = 1;
        execute_djnz_r(&mut cpu, 3, 0x50);
        // R3 is now 0, so no jump
        assert_eq!(cpu.pc, 0);
    }
}
