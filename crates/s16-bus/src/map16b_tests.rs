//! Tests du bus 16B (séparés de map16b.rs pour la taille des fichiers).
use super::*;

/// ROM dont chaque mot contient son indice (modulo 65536).
fn numbered_rom(len: usize) -> Vec<u8> {
    (0..len / 2)
        .flat_map(|i| (i as u16).to_be_bytes())
        .collect()
}

pub(crate) fn bus(board: RomBoard16B) -> Bus16B {
    Bus16B::new(numbered_rom(0x8_0000), board)
}

/// Place la région `index` par les registres, vus à 0xFE0000 au reset.
pub(crate) fn place(b: &mut Bus16B, index: u32, size: u8, base: u8) {
    let reg = 0xFE_0021 + 4 * index;
    b.write16(reg, false, true, u16::from(size));
    b.write16(reg + 2, false, true, u16::from(base));
}

#[test]
fn at_reset_rom_is_at_zero_and_writes_do_not_reach_registers() {
    let mut b = bus(RomBoard16B::B5358);
    assert_eq!(b.read16(0), 0);
    assert_eq!(b.read16(0x1234), 0x091A);
    b.write16(0x00_0020, false, true, 0x55);
    assert_eq!(b.mapper.regs, [0; 32]);
    assert_eq!(b.read16(0xFE_0005), 0xFF0F, "registre 2");
}

#[test]
fn palette_placed_by_the_registers() {
    let mut b = bus(RomBoard16B::B5358);
    place(&mut b, 6, 0, 0x84);
    b.write16(0x84_0002, true, true, 0xBEEF);
    assert_eq!(b.video.paletteram[1], 0xBEEF);
    assert_eq!(b.read16(0x84_0002), 0xBEEF);
    // miroir dans la fenêtre de 64 Ko, et écriture d'un seul octet
    b.write16(0x84_F002, true, false, 0x1200);
    assert_eq!(b.read16(0x84_0002), 0x12EF);
    assert_eq!(b.peek_word(0x84_0002), Some(0x12EF));
}

#[test]
fn all_ram_regions() {
    let mut b = bus(RomBoard16B::B5358);
    // régions 1 et 2 hors du passage : 0x200000 et 0x280000
    place(&mut b, 1, 0, 0x20);
    place(&mut b, 2, 0, 0x28);
    place(&mut b, 3, 0, 0xFF);
    place(&mut b, 4, 0, 0x44);
    place(&mut b, 5, 1, 0x40);
    for (addr, value) in [
        (0xFF_0000, 1),
        (0x44_0000, 2),
        (0x40_0000, 3),
        (0x41_0000, 4),
    ] {
        b.write16(addr, true, true, value);
    }
    assert_eq!((b.workram[0], b.video.spriteram[0]), (1, 2));
    assert_eq!((b.video.tileram[0], b.video.textram[0]), (3, 4));
    // miroir interne de la RAM de travail (16 Ko)
    assert_eq!(b.read16(0xFF_C000), 1);
}

#[test]
fn second_rom_window() {
    let mut b = bus(RomBoard16B::B5358);
    place(&mut b, 1, 1, 0x20);
    assert_eq!(b.read16(0x20_0002), 0x0001, "rom+0x20000, mot 0x10001");
    assert_eq!(b.peek_word(0x20_0004), Some(2));
    let mut b = bus(RomBoard16B::B5521);
    place(&mut b, 1, 2, 0x20);
    assert_eq!(b.read16(0x20_0002), 0x0001, "rom+0x40000, mot 0x20001");
}

#[test]
fn lowest_region_index_wins() {
    let mut b = bus(RomBoard16B::B5358);
    place(&mut b, 4, 0, 0x44);
    place(&mut b, 6, 0, 0x44);
    b.write16(0x44_0000, true, true, 7);
    assert_eq!((b.video.spriteram[0], b.video.paletteram[0]), (7, 0));
}

#[test]
fn windows_of_the_5797() {
    let mut b = bus(RomBoard16B::B5797);
    place(&mut b, 1, 0, 0x3E);
    place(&mut b, 2, 0, 0x3C);
    b.write16(0x3E_0000, true, true, 300);
    b.write16(0x3E_0002, true, true, 500);
    // 300 x 500 = 150000 = 0x0002_49F0
    assert_eq!((b.read16(0x3E_0004), b.read16(0x3E_0006)), (2, 0x49F0));
    b.write16(0x3E_2002, false, true, 6);
    assert_eq!(b.ctl.tile_bank, [0, 6]);
    // la séquence d'ESWAT : bornes, valeur, puis lecture de la valeur bornée
    for (addr, value) in [
        (0x3E_1000, 0x4E75),
        (0x3E_1002, 0x41F9),
        (0x3E_100C, 0x4E71),
    ] {
        b.write16(addr, true, true, value);
    }
    assert_eq!(b.read16(0x3E_100E), 0x4E71);
    // le second comparateur est indépendant
    assert_eq!(b.read16(0x3C_000E), 0);
    b.write16(0x3C_0002, true, true, 9);
    b.write16(0x3C_000C, true, true, 20);
    assert_eq!((b.read16(0x3C_000E), b.read16(0x3E_100E)), (9, 0x4E71));
}

#[test]
fn tile_banks_of_the_5521() {
    let mut b = bus(RomBoard16B::B5521);
    place(&mut b, 2, 0, 0x3E);
    assert_eq!(b.ctl.tile_bank, [0, 1]);
    b.write16(0x3E_0002, false, true, 5);
    assert_eq!(b.ctl.tile_bank, [0, 5]);
    b.write16(0x3E_0000, false, true, 0x0A);
    assert_eq!(b.ctl.tile_bank, [2, 5]);
    b.write16(0x3E_0000, true, false, 0x0700);
    assert_eq!(b.ctl.tile_bank, [2, 5], "octet haut seul : ignoré");
}

#[test]
fn encrypted_rom_decodes_by_cpu_address_and_access_kind() {
    use crate::fd1089::{Fd1089, KEY_LEN};
    use s16_cart::romset::Fd1089Kind;

    let key: Vec<u8> = (0..KEY_LEN).map(|i| (i % 251 + 1) as u8).collect();
    let chip = Fd1089::new(Fd1089Kind::B, key).unwrap();
    let mut b = bus(RomBoard16B::B5358);
    b.cipher = Some(crate::cipher::Cipher::Fd1089(chip.clone()));
    assert_eq!(b.read16(0x1234), chip.decrypt(0x1234, 0x091A, false));
    assert_eq!(b.fetch16(0x1234), chip.decrypt(0x1234, 0x091A, true));
    // fenêtre déplacée : l'adresse du processeur compte, pas la position dans la ROM
    place(&mut b, 1, 1, 0x20);
    assert_eq!(b.fetch16(0x20_0002), chip.decrypt(0x20_0002, 0x0001, true));
}
