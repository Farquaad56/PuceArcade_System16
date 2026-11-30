//! Valeurs de la carte T915 (minuteries, occupation, cadence).
use super::*;

fn reg(chip: &mut ClockedYm3438, register: u8, data: u8) {
    chip.write(0, register);
    chip.write(1, data);
}

#[test]
fn timer_a_fires_after_144_clocks() {
    let mut chip = ClockedYm3438::new();
    reg(&mut chip, 0x24, 0xFF);
    reg(&mut chip, 0x25, 0x03);
    reg(&mut chip, 0x27, 0x05);
    chip.advance_to(143);
    assert!(!chip.irq());
    chip.advance_to(144);
    assert!(chip.irq());
    assert_eq!(chip.read(0) & 1, 1);
}

#[test]
fn timer_b_fires_after_2304_clocks() {
    let mut chip = ClockedYm3438::new();
    reg(&mut chip, 0x26, 0xFF);
    reg(&mut chip, 0x27, 0x0A);
    chip.advance_to(2303);
    assert!(!chip.irq());
    chip.advance_to(2304);
    assert!(chip.irq());
    assert_eq!(chip.read(0) & 2, 2);
}

#[test]
fn busy_lasts_192_clocks_and_samples_follow_the_clock() {
    let mut chip = ClockedYm3438::new();
    reg(&mut chip, 0x30, 0);
    chip.advance_to(191);
    assert_eq!(chip.read(0) & 0x80, 0x80);
    chip.advance_to(192);
    assert_eq!(chip.read(0) & 0x80, 0);
    assert_eq!(chip.next_sample_clock(), 288);
    chip.advance_to(144 * 1000);
    let samples = chip.take_samples();
    assert_eq!(samples.len(), 1000);
    assert!(samples.iter().all(|s| *s == [0, 0]));
}
