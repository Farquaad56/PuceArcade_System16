//! Valeurs de la carte T911.
use super::*;

/// Mapper des tests : (région, taille, base), registres vus à 0xFE0000 au reset.
const LAYOUT: [(u32, u16, u16); 7] = [
    (0, 2, 0x00),
    (1, 0, 0xC0),
    (3, 0, 0xFF),
    (4, 0, 0x44),
    (5, 1, 0x40),
    (6, 0, 0x84),
    (7, 0, 0xE4),
];

fn bus() -> Bus18 {
    let mut rom = vec![0u8; 0x8_0000];
    rom[0x1000..0x1008].copy_from_slice(&[0, 1, 0, 2, 0, 3, 0, 4]);
    let mut b = Bus18::new(rom);
    // les registres restent écrits directement : la région 3 recouvrirait 0xFE0000
    for (index, size, base) in LAYOUT {
        let reg = 0x10 + 2 * index as usize;
        b.mapper.regs[reg] = size as u8;
        b.mapper.regs[reg + 1] = base as u8;
    }
    b
}

fn low(b: &mut Bus18, addr: u32, value: u16) {
    b.write16(addr, false, true, value);
}

#[test]
fn rom_and_ram_regions() {
    let mut b = bus();
    assert_eq!(b.read16(0x1002), 2);
    b.write16(0xFF_0000, true, true, 0x1234);
    assert_eq!(b.read16(0xFF_0000), 0x1234);
    assert_eq!(b.read16(0xFF_4000), 0x1234);
    for (i, addr) in [0x40_0000, 0x41_0000, 0x44_0000, 0x84_0000]
        .into_iter()
        .enumerate()
    {
        b.write16(addr, true, true, 10 + i as u16);
    }
    let v = &b.video;
    assert_eq!(
        [v.tileram[0], v.textram[0], v.spriteram[0], v.paletteram[0]],
        [10, 11, 12, 13]
    );
}

#[test]
fn io_chip_outputs_drive_the_video() {
    let mut b = bus();
    assert_eq!(b.read16(0xE4_0010), 0xFF53);
    low(&mut b, 0xE4_001F, 0x88);
    low(&mut b, 0xE4_000F, 0x21);
    assert_eq!(b.tile_bank, [4, 5, 6, 7, 8, 9, 10, 11]);
    low(&mut b, 0xE4_0007, 0x20);
    assert!(b.ctl.flip);
    low(&mut b, 0xE4_001D, 0x06);
    assert!(b.ctl.display && b.vdp_enabled());
}

#[test]
fn service_coinage_mixing_and_switches() {
    let mut b = bus();
    b.inputs.service = 0xFE;
    b.dips.dsw1 = 0x5A;
    b.dips.dsw2 = 0xA5;
    assert_eq!(b.read16(0xE4_2000), 0xFFFE);
    assert_eq!(b.read16(0xE4_2002), 0xFF5A);
    assert_eq!(b.read16(0xE4_000C), 0xFFA5, "port G");
    assert_eq!(b.read16(0xE4_3000), 0xFFFF);
    low(&mut b, 0xE4_2001, 0x07);
    assert_eq!(b.vdp_mixing, 7);
}

#[test]
fn buttons_are_reordered() {
    let mut b = bus();
    for (raw, seen) in [(0xFE, 0xFB), (0xFD, 0xFE), (0xFB, 0xFD), (0xEF, 0xEF)] {
        b.inputs.p1 = raw;
        assert_eq!(b.read16(0xE4_0000), 0xFF00 | seen);
    }
}

#[test]
fn dma_from_rom_through_the_vdp_window() {
    let mut b = bus();
    let words = [
        0x8104, 0x8114, 0x8F02, 0x9304, 0x9400, 0x9500, 0x9608, 0x9700, 0x4000, 0x0083,
    ];
    for word in words {
        b.write16(0xC0_0004, true, true, word);
    }
    assert_eq!(b.vdp.vram[0x6000..0x6004], [1, 2, 3, 4]);
    assert_eq!(b.dma_stall_ns, 2);
}

#[test]
fn byte_writes_are_doubled_on_the_vdp_bus() {
    let mut b = bus();
    for word in [0x8104, 0x8F02, 0x4000, 0x0000] {
        b.write16(0xC0_0004, true, true, word);
    }
    b.write16(0xC0_0001, false, true, 0x0042);
    b.write16(0xC0_0000, true, false, 0x7700);
    assert_eq!(b.vdp.vram[..2], [0x4242, 0x7777]);
}

#[test]
fn mapper_registers_where_no_region_answers() {
    let mut b = bus();
    assert_eq!(
        b.write16(0x20_0007, false, true, 0x55),
        BusEffect::SoundCmd(0x55)
    );
    assert_eq!(b.read16(0x20_0005), 0xFF0F);
}
