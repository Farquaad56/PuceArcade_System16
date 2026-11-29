//! Tests du i8751 des cartes System 16A.

use super::*;
use crate::machine::Machine;
use crate::state_hw::HwState;
use crate::testutil;
use s16_cart::romset::find_set;

/// Machine « Body Slam » : 68000 en boucle sur place, `program` dans le microcontrôleur.
fn machine(program: &[u8]) -> Machine {
    let mut game = testutil::synthetic_game(&[0x60, 0xFE]);
    game.set = find_set("bodyslam").expect("jeu i8751 16A");
    game.mcu = program.to_vec();
    Machine::new(game)
}

fn hw(m: &mut Machine) -> &mut Hw16A {
    m.hw16a_mut().expect("carte 16A")
}

/// MOV P1,#control ; MOV DPTR,#addr ; MOV A,#value ; MOVX @DPTR,A
fn poke(control: u8, addr: u16, value: u8) -> Vec<u8> {
    let [h, l] = addr.to_be_bytes();
    vec![0x75, 0x90, control, 0x90, h, l, 0x74, value, 0xF0]
}

const LOOP: [u8; 2] = [0x80, 0xFE];

#[test]
fn the_control_port_picks_the_target_of_external_memory() {
    assert_eq!(target(0x07, 0x4000), Target::Bus(0xC7_0001));
    assert_eq!(target(0x07, 0x8003), Target::Bus(0xC4_0002));
    assert_eq!(target(0x07, 0x1000), Target::Open);
    assert_eq!(target(0x0F, 0x0010), Target::Bus(0x40_0011));
    assert_eq!(target(0x0F, 0x8002), Target::Bus(0x41_0003));
    assert_eq!(target(0x1F, 0x0005), Target::Bus(0x84_0004));
    assert_eq!(target(0x37, 0x0000), Target::Rom(0x1_0001));
    assert_eq!(target(0x17, 0x4000), Target::Open);
}

#[test]
fn bit_6_holds_the_68000_and_low_bits_set_its_irq_level() {
    let mut lines = McuLines::default();
    lines.write_control(0xC7);
    assert_eq!(
        (lines.cpu_held, lines.cpu_release, lines.irq),
        (true, false, 0)
    );
    lines.write_control(0x83);
    assert_eq!(
        (lines.cpu_held, lines.cpu_release, lines.irq),
        (false, true, 4)
    );
}

#[test]
fn the_mcu_writes_both_halves_of_a_work_ram_word() {
    let mut program = poke(0x07, 0x4000, 0x12);
    program.extend(poke(0x07, 0x4001, 0x34));
    program.extend(LOOP);
    let mut m = machine(&program);
    m.run_frame();
    // décalage pair : octet bas du mot ; impair : octet haut
    assert_eq!(hw(&mut m).bus.workram[0], 0x3412);
}

#[test]
fn only_the_mcu_interrupts_the_68000() {
    let mut program = vec![0x75, 0x90, 0x83];
    program.extend(LOOP);
    let mut m = machine(&program);
    m.run_frame();
    assert!(!m.irq4);
    assert_eq!(m.hw.mapper_irq(), 4);
    // le niveau reste tenu tant que le microcontrôleur ne le change pas
    m.hw.ack_mapper_irq(4);
    assert_eq!(m.hw.mapper_irq(), 4);
}

#[test]
fn the_mcu_and_its_lines_are_saved() {
    let mut program = vec![0x75, 0x90, 0xC5];
    program.extend(LOOP);
    let mut m = machine(&program);
    m.run_frame();
    let saved = HwState::capture(&m.hw);
    assert!(saved.validate(&m.hw, m.hw.sound_time()).is_ok());
    let lines = hw(&mut m).lines;
    hw(&mut m).lines = McuLines::default();
    saved.apply(&mut m.hw);
    assert_eq!(hw(&mut m).lines, lines);
    assert!(m.hw.cpu_held());
}
