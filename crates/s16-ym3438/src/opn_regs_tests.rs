//! Valeurs de la carte T913.
use super::*;

fn regs() -> OpnRegisters {
    let mut r = OpnRegisters::new();
    r.reset();
    r
}

#[test]
fn constants_and_offsets() {
    assert_eq!((OpnRegisters::CHANNELS, OpnRegisters::OPERATORS), (6, 24));
    assert_eq!((OpnRegisters::OUTPUTS, OpnRegisters::REGISTERS), (2, 0x200));
    let prescale = OpnRegisters::DEFAULT_PRESCALE;
    assert_eq!((prescale, OpnRegisters::EG_CLOCK_DIVIDER), (6, 3));
    let channels: Vec<u32> = (0..6).map(OpnRegisters::channel_offset).collect();
    assert_eq!(channels, [0, 1, 2, 0x100, 0x101, 0x102]);
    assert_eq!(OpnRegisters::operator_offset(3), 4);
    assert_eq!(OpnRegisters::operator_offset(12), 0x100);
}

#[test]
fn reset_enables_both_outputs() {
    let r = regs();
    for index in [0xB4, 0xB5, 0xB6, 0x1B4, 0x1B5, 0x1B6] {
        assert_eq!(r.read(index), 0xC0);
    }
}

#[test]
fn key_on_register() {
    let mut r = regs();
    assert_eq!(r.write(0x28, 0xF0), (true, 0, 0xF));
    assert_eq!(r.write(0x28, 0xF4), (true, 3, 0xF));
    assert!(!r.write(0x28, 0xF3).0);
}

#[test]
fn block_frequency_goes_through_the_latch() {
    let mut r = regs();
    r.write(0xA4, 0x22);
    r.write(0xA0, 0x69);
    assert_eq!(r.ch_block_freq(0), 0x2269);
}
