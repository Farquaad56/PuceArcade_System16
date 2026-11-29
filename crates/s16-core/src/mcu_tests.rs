//! Tests du branchement du i8751.

use super::*;
use crate::machine::Machine;
use crate::state_hw::HwState;
use crate::testutil;
use s16_cart::romset::find_set;

/// Machine « Altered Beast » : 68000 en boucle sur place, `program` dans le microcontrôleur.
fn machine(program: &[u8]) -> Machine {
    let mut game = testutil::synthetic_game(&[0x60, 0xFE]);
    game.set = find_set("altbeast").expect("jeu i8751");
    game.mcu = program.to_vec();
    Machine::new(game)
}

fn hw(m: &mut Machine) -> &mut Hw16B {
    m.hw16b_mut().expect("carte 16B")
}

/// MOV R0,#reg ; MOV A,#value ; MOVX @R0,A
fn write_reg(reg: u8, value: u8) -> [u8; 5] {
    [0x78, reg, 0x74, value, 0xF2]
}

const LOOP: [u8; 2] = [0x80, 0xFE];

#[test]
fn the_mcu_writes_the_mapper_and_reaches_the_sound_board() {
    let mut program = write_reg(3, 0x42).to_vec();
    program.extend(LOOP);
    let mut m = machine(&program);
    m.run_frame();
    let h = hw(&mut m);
    assert_eq!((h.sound.io.latch, h.bus.mapper.to_sound), (0x42, 0x42));
}

#[test]
fn vblank_does_not_interrupt_the_68000_by_itself() {
    let mut m = machine(&LOOP);
    m.run_frame();
    assert!(!m.irq4);
    assert_eq!(hw(&mut m).mapper_irq, 0);
}

#[test]
fn int0_follows_vblank_and_the_mcu_requests_irq4() {
    // 0 : SJMP 8 ; 3 : écrit 0B dans le registre 4 ; RETI ; 8 : IT0 ; IE=81 ; boucle
    let mut program = vec![0x80, 0x0E, 0x00];
    program.extend(write_reg(4, 0x0B));
    program.push(0x32);
    program.resize(0x10, 0);
    program.extend([0xD2, 0x88, 0x75, 0xA8, 0x81]);
    program.extend(LOOP);
    let mut m = machine(&program);
    m.run_frame();
    // le 68000 de test masque les interruptions : la demande reste en attente
    assert_eq!(hw(&mut m).mapper_irq, 4);
}

#[test]
fn port_1_reads_the_service_switches() {
    // MOV A,P1 ; MOV 30,A
    let mut program = vec![0xE5, 0x90, 0xF5, 0x30];
    program.extend(LOOP);
    let mut m = machine(&program);
    let mut inputs = m.hw.inputs();
    inputs.service = 0xFE;
    m.hw.set_inputs(inputs);
    m.run_frame();
    let mcu = hw(&mut m).mcu.as_ref().expect("puce");
    assert_eq!(mcu.chip.state.iram[0x30], 0xFE);
}

#[test]
fn writing_port_1_stalls_the_68000() {
    let mut m = machine(&LOOP);
    assert!(!m.hw.cpu_stalled());
    let mut stalling = machine(&[0x75, 0x90, 0xFF, 0x80, 0xFB]);
    stalling.run_frame();
    assert!(
        stalling.hw.cpu_stalled(),
        "réécrit sans cesse : reste arrêté"
    );
    m.run_frame();
    assert!(!m.hw.cpu_stalled());
}

#[test]
fn the_mcu_runs_at_two_thirds_of_a_megahertz() {
    // boucle : INC 30 (1 cycle) ; SJMP (2 cycles)
    let mut m = machine(&[0x05, 0x30, 0x80, 0xFC]);
    m.run_frame();
    let now = m.now;
    let mcu = hw(&mut m).mcu.as_ref().expect("puce");
    assert!(now - mcu.time < 4 * MCU_CYCLE_16B);
    // trame 16B : 83 840 000 000 ticks = 11 101 cycles machine ; un tour en prend 3
    let cycles = s16_common::clock::CLOCK_16B.frame() / MCU_CYCLE_16B;
    assert_eq!(cycles, 11_101);
    let turns = cycles.div_ceil(3) % 256;
    assert_eq!(u64::from(mcu.chip.state.iram[0x30]), turns);
}

#[test]
fn the_mcu_state_is_saved_and_restored() {
    let mut m = machine(&[0x05, 0x30, 0x80, 0xFC]);
    m.run_frame();
    let saved = HwState::capture(&m.hw);
    saved
        .validate(&m.hw, m.hw.sound_time())
        .expect("état valide");
    let count = hw(&mut m).mcu.as_ref().expect("puce").chip.state.iram[0x30];
    m.run_frame();
    saved.apply(&mut m.hw);
    let mcu = hw(&mut m).mcu.as_ref().expect("puce");
    assert_eq!(mcu.chip.state.iram[0x30], count);
}
