//! Valeurs de la carte T916.
use super::*;

/// Chaque octet vaut le numéro de son bloc de 8 Ko ; la région fait 0x200000 octets.
fn sound() -> Sound18 {
    Sound18::new((0..SOUND_ROM_LEN).map(|i| (i >> 13) as u8).collect())
}

#[test]
fn memory_map_and_bank() {
    let mut s = sound();
    assert_eq!(s.mem_read(0x0000), 0);
    assert_eq!(s.mem_read(0x8000), 4);
    s.io_write(0xA0, 0x40);
    assert_eq!(s.mem_read(0xA000), 0x40);
    s.rom.truncate(0x4_0000);
    assert_eq!(s.mem_read(0xA000), 0xFF, "banque hors région");
}

#[test]
fn ram_and_pcm_window() {
    let mut s = sound();
    for (address, value) in [(0xE000, 1), (0xFFFF, 2), (0xD000, 0x55)] {
        s.mem_write(address, value);
        assert_eq!(s.mem_read(address), value);
    }
    assert_eq!(s.pcm.ram[0], 0x55);
}

#[test]
fn ports_select_the_two_chips_and_the_latch() {
    let mut s = sound();
    s.io_write(0x80, 0x30);
    s.io_write(0x81, 0x00);
    assert_eq!(s.io_read(0x80) & 0x80, 0x80);
    assert_eq!(s.io_read(0x90) & 0x80, 0x00);
    s.latch = 0x42;
    s.irq = true;
    assert!(s.nmi_line());
    assert_eq!(s.io_read(0xC0), 0x42);
    assert!(!s.nmi_line() && s.ack);
    assert_eq!(s.io_read(0x00), 0xFF);
    s.io_write(0xC0, 0x24);
    assert_eq!(s.reply, Some(0x24));
}

/// Minuterie A du circuit choisi, au plus court.
fn start_timer(s: &mut Sound18, base: u16) {
    for (register, data) in [(0x24, 0xFF), (0x25, 0x03), (0x27, 0x05)] {
        s.io_write(base, register);
        s.io_write(base + 1, data);
    }
}

#[test]
fn only_the_first_chip_drives_int() {
    let mut s = sound();
    start_timer(&mut s, 0x90);
    s.advance(2000 * CLOCK_18.ym);
    assert!(s.ym[1].irq() && !s.int_line());
    start_timer(&mut s, 0x80);
    s.advance(4000 * CLOCK_18.ym);
    assert!(s.int_line());
}

#[test]
fn one_second_of_silence() {
    let mut s = sound();
    s.advance(CLOCK_18.tick_hz);
    let audio = s.take_audio();
    assert!((55_555..=55_556).contains(&audio.len()), "{}", audio.len());
    assert!(audio.iter().all(|&v| v == 0.0));
}

#[test]
fn state_round_trip_and_coherence() {
    let mut s = sound();
    s.mem_write(0xE000, 7);
    s.advance(100 * PCM_PERIOD);
    let state = s.save_state();
    assert!(state.is_coherent(100 * PCM_PERIOD));
    assert!(!state.is_coherent(10_000 * PCM_PERIOD));
    let mut other = sound();
    other.load_state(state);
    assert_eq!(other.mem_read(0xE000), 7);
}
