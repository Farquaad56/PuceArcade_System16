//! Machine System 16B sur jeu synthétique (T711) : latch de ligne 261, commande son,
//! IRQ du mapper, reset tenu et savestate.

use s16_core::machine::Machine;
use s16_core::testutil::synthetic_game_16b;

/// `MOVE.W #value,addr`
fn poke(addr: u32, value: u16) -> Vec<u8> {
    let mut code = vec![0x33, 0xFC];
    code.extend(value.to_be_bytes());
    code.extend(addr.to_be_bytes());
    code
}

/// Place la RAM de travail en 0xFF0000 et la RAM texte/tuiles en 0x400000/0x410000.
fn mapper_setup() -> Vec<u8> {
    [
        (0xFE_002C, 0x0000),
        (0xFE_002E, 0x00FF),
        (0xFE_0034, 0x0001),
        (0xFE_0036, 0x0040),
    ]
    .iter()
    .flat_map(|&(a, v)| poke(a, v))
    .collect()
}

fn machine(extra: &[u8]) -> Machine {
    let mut program = mapper_setup();
    program.extend(extra);
    program.extend([0x60, 0xFE]); // BRA.S *
    Machine::new(synthetic_game_16b(&program))
}

#[test]
fn frame_rate_and_latch_once_per_frame() {
    // page du plan 0 (mot 0x740 de la RAM texte, octet 0x410E80)
    let mut m = machine(&poke(0x41_0E80, 0x1234));
    assert!((m.frame_hz() - 60.054).abs() < 0.001, "{}", m.frame_hz());
    m.run_frame();
    let h = m.hw16b().expect("16B");
    assert_eq!(h.latch.page[0], 0x1234);
    assert_eq!(m.frame_count(), 1);
    assert!(m.now >= m.clock().frame() && m.now < m.clock().frame() + 100 * m.clock().m68k);
    // une valeur modifiée n'est prise qu'à la ligne 261 de la trame suivante
    m.hw16b_mut().expect("16B").bus.video.textram[0x740] = 0x4321;
    assert_eq!(m.hw16b().expect("16B").latch.page[0], 0x1234);
    m.run_frame();
    assert_eq!(m.hw16b().expect("16B").latch.page[0], 0x4321);
}

#[test]
fn sound_command_reaches_the_z80() {
    // registre 3 du mapper : latch 0x42 + INT
    let mut game_program = mapper_setup();
    game_program.extend(poke(0xFE_0006, 0x0042));
    game_program.extend([0x60, 0xFE]);
    let mut game = synthetic_game_16b(&game_program);
    // Z80 : LD SP,$FFFF ; IM 1 ; EI ; HALT. En 0x38 : LD A,($E800) ; LD ($F800),A ; HALT
    game.soundcpu[..7].copy_from_slice(&[0x31, 0xFF, 0xFF, 0xED, 0x56, 0xFB, 0x76]);
    game.soundcpu[0x38..0x3F].copy_from_slice(&[0x3A, 0x00, 0xE8, 0x32, 0x00, 0xF8, 0x76]);
    let mut m = Machine::new(game);
    m.run_frame();
    let h = m.hw16b().expect("16B");
    assert_eq!(h.sound.io.ram[0], 0x42);
    assert!(!h.sound.io.irq && !h.bus.mapper.sound_irq);
    m.run_frame();
    assert!((1040..=1042).contains(&{
        m.take_audio();
        m.run_frame();
        m.take_audio().len()
    }));
}

#[test]
fn mapper_irq_is_taken_once() {
    // MOVE #$2000,SR puis registre 4 = 0x0D (IRQ 2) ; vecteur 26 -> ADDQ.W #1,$FF0000 ; RTE
    let mut program = vec![0x46, 0xFC, 0x20, 0x00];
    program.extend(poke(0xFE_0008, 0x000D));
    let mut all = mapper_setup();
    all.extend(program);
    all.extend([0x60, 0xFE]);
    let mut game = synthetic_game_16b(&all);
    game.maincpu[0x68..0x6C].copy_from_slice(&0x600u32.to_be_bytes());
    game.maincpu[0x70..0x74].copy_from_slice(&0x700u32.to_be_bytes());
    game.maincpu[0x600..0x608].copy_from_slice(&[0x52, 0x79, 0x00, 0xFF, 0x00, 0x00, 0x4E, 0x73]);
    game.maincpu[0x700..0x708].copy_from_slice(&[0x52, 0x79, 0x00, 0xFF, 0x00, 0x02, 0x4E, 0x73]);
    let mut m = Machine::new(game);
    for _ in 0..5 {
        m.run_frame();
    }
    assert_eq!(m.hw.workram()[0], 1, "IRQ du mapper");
    assert!((4..=6).contains(&m.hw.workram()[1]), "VBLANK");
}

#[test]
fn cpu_held_in_reset_does_not_hang() {
    let mut m = machine(&poke(0xFE_0004, 0x0003));
    for _ in 0..3 {
        m.run_frame();
    }
    assert_eq!(m.frame_count(), 3);
    assert!(m.hw16b().expect("16B").cpu_held);
    // la carte son et le savestate continuent de fonctionner
    let state = m.save_state().unwrap();
    m.run_frame();
    m.load_state(&state).unwrap();
    assert_eq!(m.frame_count(), 3);
    // relâche (comme par le matériel) : le 68000 repart de son vecteur de reset
    m.hw.write16(0xFE_0004, true, true, 0);
    assert!(!m.hw16b().expect("16B").cpu_held);
    // son programme repart du début et se remet lui-même en reset
    m.run_frame();
    assert!(m.hw16b().expect("16B").cpu_held);
}

#[test]
fn savestate_is_deterministic_and_board_checked() {
    let mut m = machine(&poke(0x41_0E80, 0x1234));
    m.run_frame();
    let state = m.save_state().unwrap();
    for _ in 0..3 {
        m.run_frame();
    }
    let end = m.save_state().unwrap();
    m.load_state(&state).unwrap();
    for _ in 0..3 {
        m.run_frame();
    }
    assert!(m.save_state().unwrap() == end);
    let mut a = Machine::new(s16_core::testutil::synthetic_game(&[0x60, 0xFE]));
    a.game = m.game;
    assert!(a.load_state(&state).unwrap_err().contains("carte"));
}
