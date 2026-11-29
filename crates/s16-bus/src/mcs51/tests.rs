//! Tests du cœur MCS-51 (jeu d'instructions Intel).

use super::*;

#[derive(Default)]
struct Board {
    xdata: Vec<(u8, u8)>,
    ports_out: Vec<(usize, u8)>,
    p1_in: u8,
}

impl Mcs51Io for Board {
    fn port_in(&mut self, port: usize) -> u8 {
        if port == 1 {
            self.p1_in
        } else {
            0xFF
        }
    }
    fn port_out(&mut self, port: usize, value: u8) {
        self.ports_out.push((port, value));
    }
    fn xdata_read(&mut self, addr: u16) -> u8 {
        (addr as u8) ^ 0x5A
    }
    fn xdata_write(&mut self, addr: u16, value: u8) {
        self.xdata.push((addr as u8, value));
    }
}

/// Exécute `program` jusqu'à sa dernière adresse ; rend la puce, la carte et les cycles.
fn run(program: &[u8]) -> (Mcs51, Board, u32) {
    let mut chip = Mcs51::new(program.to_vec());
    let mut board = Board {
        p1_in: 0xFF,
        ..Board::default()
    };
    let mut cycles = 0;
    for _ in 0..10_000 {
        if usize::from(chip.state.pc) >= program.len() {
            return (chip, board, cycles);
        }
        cycles += chip.step(&mut board);
    }
    panic!("le programme ne se termine pas");
}

fn flags(chip: &Mcs51) -> (bool, bool, bool) {
    let psw = chip.psw();
    (psw & 0x80 != 0, psw & 0x40 != 0, psw & 0x04 != 0)
}

#[test]
fn reset_state() {
    let chip = Mcs51::new(vec![0]);
    assert_eq!((chip.state.pc, chip.sfr(SP), chip.sfr(P1)), (0, 7, 0xFF));
}

#[test]
fn moves_cover_registers_indirect_and_direct() {
    // MOV R0,#30 ; MOV @R0,#11 ; MOV A,30 ; MOV R7,A ; MOV 31,R7 ; MOV 32,31 ; MOV 33,@R0
    let (c, ..) = run(&[
        0x78, 0x30, 0x76, 0x11, 0xE5, 0x30, 0xFF, 0x8F, 0x31, 0x85, 0x31, 0x32, 0x86, 0x33,
    ]);
    assert_eq!(&c.state.iram[0x30..0x34], &[0x11; 4]);
    assert_eq!(c.acc(), 0x11);
}

#[test]
fn register_banks_follow_psw() {
    // SETB RS0 (PSW.3) ; MOV R0,#42
    let (c, ..) = run(&[0xD2, 0xD3, 0x78, 0x42]);
    assert_eq!((c.state.iram[0x08], c.state.iram[0x00]), (0x42, 0));
}

#[test]
fn add_and_subtract_set_the_three_flags() {
    let (c, ..) = run(&[0x74, 0x7F, 0x24, 0x01]); // 7F + 01
    assert_eq!((c.acc(), flags(&c)), (0x80, (false, true, true)));
    let (c, ..) = run(&[0x74, 0xFF, 0x24, 0x01, 0x34, 0x00]); // FF + 01, puis ADDC 0
    assert_eq!(c.acc(), 0x01);
    let (c, ..) = run(&[0xC3, 0x74, 0x10, 0x94, 0x20]); // CLR C ; 10 - 20
    assert_eq!((c.acc(), flags(&c)), (0xF0, (true, false, false)));
}

#[test]
fn multiply_divide_decimal_adjust_and_rotates() {
    let (c, ..) = run(&[0x74, 0x40, 0x75, 0xF0, 0x05, 0xA4]); // 40h * 5
    assert_eq!((c.acc(), c.sfr(B), c.psw() & 0x04), (0x40, 0x01, 0x04));
    let (c, ..) = run(&[0x74, 0xFB, 0x75, 0xF0, 0x12, 0x84]); // 251 / 18
    assert_eq!((c.acc(), c.sfr(B)), (13, 17));
    let (c, ..) = run(&[0x74, 0x56, 0x24, 0x67, 0xD4]); // 56 + 67 en BCD
    assert_eq!((c.acc(), flags(&c).0), (0x23, true));
    let (c, ..) = run(&[0x74, 0x81, 0xC3, 0x33, 0x23, 0xC4]); // RLC ; RL ; SWAP
    assert_eq!(c.acc(), 0x40);
}

#[test]
fn parity_follows_the_accumulator() {
    let (c, ..) = run(&[0x74, 0x03]);
    assert_eq!(c.psw() & 1, 0);
    let (c, ..) = run(&[0x74, 0x07]);
    assert_eq!(c.psw() & 1, 1);
}

#[test]
fn bit_operations() {
    // SETB 20h.1 ; MOV C,01 ; CPL C ; MOV 02,C ; ORL C,/02 ; MOV 03,C
    let (c, ..) = run(&[
        0xD2, 0x01, 0xA2, 0x01, 0xB3, 0x92, 0x02, 0xA0, 0x02, 0x92, 0x03,
    ]);
    assert_eq!(c.state.iram[0x20], 0b1010);
}

#[test]
fn calls_returns_stack_and_loops() {
    // MOV R2,#5 ; CLR A ; LCALL sous-programme ; DJNZ R2,-5 ; SJMP fin ; INC A ; RET
    let program = [
        0x7A, 0x05, 0xE4, 0x12, 0x00, 0x0A, 0xDA, 0xFB, 0x80, 0x02, 0x04, 0x22,
    ];
    let (c, ..) = run(&program);
    assert_eq!((c.acc(), c.sfr(SP)), (5, 7));
}

#[test]
fn compare_and_jump_sets_carry() {
    // MOV A,#1 ; CJNE A,#2,+0
    let (c, ..) = run(&[0x74, 0x01, 0xB4, 0x02, 0x00]);
    assert!(flags(&c).0);
}

#[test]
fn indexed_jump_and_code_reads() {
    // MOV DPTR,#table ; MOV A,#1 ; MOVC A,@A+DPTR ; SJMP fin ; table : 10 20
    let (c, ..) = run(&[0x90, 0x00, 0x08, 0x74, 0x01, 0x93, 0x80, 0x02, 0x10, 0x20]);
    assert_eq!(c.acc(), 0x20);
}

#[test]
fn external_data_and_ports_reach_the_board() {
    // MOV R1,#04 ; MOVX A,@R1 ; MOVX @R1,A ; MOV DPTR,#1234 ; MOVX @DPTR,A ; MOV P1,#0F
    let (c, board, cycles) = run(&[
        0x79, 0x04, 0xE3, 0xF3, 0x90, 0x12, 0x34, 0xF0, 0x75, 0x90, 0x0F,
    ]);
    assert_eq!(c.acc(), 0x04 ^ 0x5A);
    assert_eq!(board.xdata, vec![(0x04, 0x5E), (0x34, 0x5E)]);
    assert_eq!(board.ports_out, vec![(1, 0x0F)]);
    assert_eq!(cycles, 1 + 2 + 2 + 2 + 2 + 2);
}

#[test]
fn port_reads_see_the_pins_but_read_modify_write_sees_the_latch() {
    let mut chip = Mcs51::new(vec![0xE5, 0x90, 0x43, 0x90, 0x00]); // MOV A,P1 ; ORL P1,#0
    let mut board = Board {
        p1_in: 0x3C,
        ..Board::default()
    };
    chip.step(&mut board);
    chip.step(&mut board);
    assert_eq!((chip.acc(), chip.sfr(P1)), (0x3C, 0xFF));
}

#[test]
fn external_interrupt_on_edge_then_return() {
    // 0 : SJMP 8 ; 3 : INC R7 ; RETI ; 8 : SETB IT0 ; MOV IE,#81 ; boucle
    let mut chip = Mcs51::new(vec![
        0x80, 0x06, 0x00, 0x0F, 0x32, 0x00, 0x00, 0x00, 0xD2, 0x88, 0x75, 0xA8, 0x81, 0x80, 0xFE,
    ]);
    let mut board = Board::default();
    for _ in 0..8 {
        chip.step(&mut board);
    }
    assert_eq!(chip.state.iram[7], 0);
    chip.set_int0(true);
    for _ in 0..20 {
        chip.step(&mut board);
    }
    assert_eq!(
        chip.state.iram[7], 1,
        "une fois tant que la ligne reste active"
    );
    chip.set_int0(false);
    chip.set_int0(true);
    for _ in 0..20 {
        chip.step(&mut board);
    }
    assert_eq!((chip.state.iram[7], chip.sfr(SP)), (2, 7));
}

#[test]
fn timer0_overflow_interrupts() {
    // 0 : SJMP 0x10 ; 0B : INC R6 ; RETI ; 10 : TMOD=2 ; TH0=TL0=F0 ; IE=82 ; SETB TR0 ; boucle
    let mut program = vec![0x80, 0x0E];
    program.resize(0x0B, 0);
    program.extend([0x0E, 0x32, 0, 0, 0]);
    program.extend([0x75, 0x89, 0x02, 0x75, 0x8C, 0xF0, 0x75, 0x8A, 0xF0]);
    program.extend([0x75, 0xA8, 0x82, 0xD2, 0x8C, 0x80, 0xFE]);
    let mut chip = Mcs51::new(program);
    let mut board = Board::default();
    let mut cycles = 0;
    while cycles < 170 {
        cycles += chip.step(&mut board);
    }
    // débordement toutes les 16 cycles environ
    let count = chip.state.iram[6];
    assert!((8..=11).contains(&count), "{count}");
}

/// Durées en cycles machine de la table Intel.
#[test]
fn every_opcode_has_its_documented_duration() {
    let two = [
        0x02, 0x12, 0x22, 0x32, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0xA0, 0xB0,
        0xC0, 0xD0, 0xE0, 0xF0, 0xE2, 0xE3, 0xF2, 0xF3, 0x43, 0x53, 0x63, 0x72, 0x82, 0x92, 0x73,
        0x83, 0x93, 0xA3, 0x75, 0xA6, 0xA7, 0xD5,
    ];
    for op in 0..=255u8 {
        let long = two.contains(&op)
            || op & 0x0F == 1
            || (0x85..=0x8F).contains(&op)
            || (0xA8..=0xAF).contains(&op)
            || (0xB4..=0xBF).contains(&op)
            || (0xD8..=0xDF).contains(&op);
        let expected = match op {
            0x84 | 0xA4 => 4,
            _ => 1 + u32::from(long),
        };
        let mut chip = Mcs51::new(vec![op, 0x30, 0x30]);
        let cycles = chip.step(&mut Board::default());
        assert_eq!(cycles, expected, "opcode {op:02X}");
    }
}

#[test]
fn movx_through_a_register_puts_p2_on_the_high_address_byte() {
    #[derive(Default)]
    struct Wide(Vec<u16>);
    impl Mcs51Io for Wide {
        fn port_in(&mut self, _port: usize) -> u8 {
            0xFF
        }
        fn port_out(&mut self, _port: usize, _value: u8) {}
        fn xdata_read(&mut self, addr: u16) -> u8 {
            self.0.push(addr);
            0
        }
        fn xdata_write(&mut self, addr: u16, _value: u8) {
            self.0.push(addr);
        }
    }
    // MOV P2,#42 ; MOV R0,#10 ; MOV R1,#20 ; MOVX A,@R0 ; MOVX A,@R1 ; MOVX @R0,A ; MOVX @R1,A
    let program = [
        0x75, 0xA0, 0x42, 0x78, 0x10, 0x79, 0x20, 0xE2, 0xE3, 0xF2, 0xF3,
    ];
    let mut chip = Mcs51::new(program.to_vec());
    let mut board = Wide::default();
    while usize::from(chip.state.pc) < program.len() {
        chip.step(&mut board);
    }
    assert_eq!(board.0, [0x4210, 0x4220, 0x4210, 0x4220]);
}

#[test]
fn port_3_shows_the_interrupt_pins() {
    // MOV A,P3
    let mut board = Board::default();
    let mut read = |int0: bool, int1: bool| {
        let mut chip = Mcs51::new(vec![0xE5, 0xB0]);
        chip.set_int0(int0);
        chip.set_int1(int1);
        chip.step(&mut board);
        chip.acc()
    };
    // une ligne demandée tire sa broche à 0 : INT0 = P3.2, INT1 = P3.3
    assert_eq!(read(false, false), 0xFF);
    assert_eq!(read(true, false), 0xFB);
    assert_eq!(read(false, true), 0xF7);
}
