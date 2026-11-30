//! Oracle : les fonctions de ref/mame-sega/mc8123.cpp compilées en C++ (empreintes FNV-1a).

use super::*;

const FNV_START: u64 = 14_695_981_039_346_656_037;

fn fnv(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(1_099_511_628_211)
}

fn synthetic_key() -> Vec<u8> {
    (0..0x2000usize)
        .map(|i| ((i * 37 + (i >> 5)) & 0xFF) as u8)
        .collect()
}

#[test]
fn every_byte_key_and_mode_matches_mame() {
    let mut hash = FNV_START;
    for opcode in [false, true] {
        for key in 0..=255u8 {
            for val in 0..=255u8 {
                hash = fnv(hash, decrypt_byte(val, key, opcode));
            }
        }
    }
    assert_eq!(hash, 0xFBE0_DB80_38AC_9CA5);
}

#[test]
fn the_address_selects_the_same_key_byte_as_mame() {
    let key = synthetic_key();
    let mut hash = FNV_START;
    for addr in 0..0x8000u16 {
        let src = ((usize::from(addr) * 11 + usize::from(addr >> 8)) & 0xFF) as u8;
        hash = fnv(hash, decrypt(&key, addr, src, true));
        hash = fnv(hash, decrypt(&key, addr, src, false));
    }
    assert_eq!(hash, 0x3458_8E73_E971_22A9);
    assert_eq!(decrypt(&key, 0, 0, true), 0xDE);
    assert_eq!(decrypt(&key, 0, 0, false), 0xFF);
    assert_eq!(decrypt(&key, 0x1234, 0xA5, true), 0x1B);
    assert_eq!(decrypt(&key, 0x7FFF, 0x3C, false), 0xB3);
}

#[test]
fn a_key_byte_of_ff_leaves_the_byte_alone() {
    assert!((0..=255u8).all(|v| decrypt_byte(v, 0xFF, true) == v));
    assert!((0..=255u8).all(|v| decrypt_byte(v, 0xFF, false) == v));
}

#[test]
fn decode_rewrites_the_fixed_rom_only_and_returns_the_opcodes() {
    let key = synthetic_key();
    let mut rom: Vec<u8> = (0..0x9000usize).map(|i| (i * 7) as u8).collect();
    let clear = rom.clone();
    let opcodes = decode(&mut rom, &key);
    assert_eq!(opcodes.len(), FIXED_ROM);
    assert_eq!(opcodes[0x1234], decrypt(&key, 0x1234, clear[0x1234], true));
    assert_eq!(rom[0x1234], decrypt(&key, 0x1234, clear[0x1234], false));
    assert_eq!(rom[FIXED_ROM..], clear[FIXED_ROM..]);
}
