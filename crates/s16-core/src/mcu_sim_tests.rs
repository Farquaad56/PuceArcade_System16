//! Tests des i8751 simulés.

use super::*;
use crate::machine::Machine;
use crate::testutil;
use s16_cart::romset::find_set;

fn ram() -> Vec<u16> {
    vec![0; 0x2000]
}

fn inputs() -> InputState {
    InputState {
        service: 0xFE,
        p1: 0x7F,
        p2: 0xBF,
    }
}

#[test]
fn tough_turf_sends_the_low_byte_and_copies_the_inputs() {
    let mut r = ram();
    r[0xE8] = 0x0142;
    assert_eq!(
        mcu_sim_frame(McuSim::ToughTurf, &mut r, &inputs()),
        Some(0x42)
    );
    assert_eq!(r[0xE8], 0x0042);
    assert_eq!(r[0xF3..0xF6], [0xFE00, 0x7F00, 0xBF00]);
    assert_eq!(mcu_sim_frame(McuSim::ToughTurf, &mut r, &inputs()), None);
}

#[test]
fn wonder_boy_3_sends_the_high_byte_once() {
    let mut r = ram();
    r[4] = 0x9501;
    assert_eq!(
        mcu_sim_frame(McuSim::WonderBoy3, &mut r, &inputs()),
        Some(0x95)
    );
    assert_eq!(r[4], 0x9500);
    assert_eq!(mcu_sim_frame(McuSim::WonderBoy3, &mut r, &inputs()), None);
}

/// (drapeau et 64e, secondes et minutes) après une trame.
fn timer(before: [u16; 2]) -> [u16; 2] {
    let mut r = ram();
    r[0x100..0x102].copy_from_slice(&before);
    mcu_sim_frame(McuSim::DumpMatsumoto, &mut r, &inputs());
    [r[0x100], r[0x101]]
}

#[test]
fn dump_matsumoto_counts_down_in_bcd() {
    assert_eq!(timer([0x0005, 0x3002]), [0x0004, 0x3002]);
    assert_eq!(timer([0x0000, 0x3002]), [0x0040, 0x2902]);
    assert_eq!(timer([0x0000, 0x3102]), [0x0040, 0x3002]);
    assert_eq!(timer([0x0000, 0x0002]), [0x0040, 0x5901]);
    assert_eq!(timer([0x0000, 0x0000]), [0x0100, 0x0000]);
}

#[test]
fn the_simulation_runs_once_per_frame_and_keeps_irq4() {
    let mut game = testutil::synthetic_game(&[0x60, 0xFE]);
    game.set = find_set("wb3").expect("jeu simulé");
    let mut m = Machine::new(game);
    m.hw16b_mut().expect("carte 16B").bus.workram[4] = 0x9501;
    m.run_frame();
    let h = m.hw16b_mut().expect("carte 16B");
    assert_eq!((h.bus.workram[4], h.sound.io.latch), (0x9500, 0x95));
    // le 68000 de test masque les interruptions : la demande du VBLANK reste en attente
    assert!(m.irq4);
}
