//! Valeurs de la carte T903.
use crate::{Dma68k, DmaTarget, Vdp};

fn writes(v: &mut Vdp, words: &[u16]) -> Option<Dma68k> {
    words.iter().fold(None, |_, &w| v.write_ctrl(w))
}

fn setup() -> Vdp {
    let mut v = Vdp::new();
    writes(&mut v, &[0x8104, 0x8114, 0x8F02]);
    v
}

const FOUR_WORDS: [u16; 5] = [0x9304, 0x9400, 0x9500, 0x9608, 0x9700];

#[test]
fn transfer_to_vram() {
    let mut v = setup();
    writes(&mut v, &FOUR_WORDS);
    let dma = writes(&mut v, &[0x4000, 0x0083]).unwrap();
    let expected = Dma68k {
        source: 0x1000,
        length: 8,
        target: DmaTarget::Vram,
    };
    assert_eq!(dma, expected);
    assert_eq!(
        (dma.words(), dma.address(3), dma.stall_ns()),
        (4, 0x1006, 2)
    );
    v.dma_apply(&dma, &[1, 2, 3, 4]);
    assert_eq!(v.vram[0x6000..0x6004], [1, 2, 3, 4]);
    assert_eq!(v.regs[0x13..0x18], [0, 0, 4, 8, 0]);
}

#[test]
fn a_command_without_the_dma_bit_starts_nothing() {
    let mut v = setup();
    writes(&mut v, &FOUR_WORDS);
    assert_eq!(writes(&mut v, &[0x4000, 0x0003]), None);
}

#[test]
fn disabled_and_zero_length() {
    let mut v = Vdp::new();
    writes(&mut v, &[0x8104, 0x8F02]);
    writes(&mut v, &FOUR_WORDS);
    assert_eq!(writes(&mut v, &[0x4000, 0x0083]), None);
    for high in [0x9400, 0x9440] {
        let mut v = setup();
        writes(&mut v, &[0x9300, high]);
        let dma = writes(&mut v, &[0x4000, 0x0083]).unwrap();
        // 0x4000 mots font 0x8000 octets ; seule la longueur 0 vaut 0xFFFF
        if high == 0x9400 {
            assert_eq!((dma.length, dma.stall_ns()), (0xFFFF, 18724));
        } else {
            assert_eq!(dma.length, 0x8000);
        }
    }
    let mut v = setup();
    writes(&mut v, &[0x9300, 0x9480]);
    assert_eq!(writes(&mut v, &[0x4000, 0x0083]).unwrap().length, 0xFFFF);
}

#[test]
fn source_wraps_to_work_ram() {
    let mut v = setup();
    writes(&mut v, &[0x9304, 0x9400, 0x95FF, 0x96FF, 0x977F]);
    let dma = writes(&mut v, &[0x4000, 0x0083]).unwrap();
    assert_eq!((dma.address(0), dma.address(1)), (0xFF_FFFE, 0xE0_0000));
}

#[test]
fn cram_and_vsram_transfers() {
    let mut v = setup();
    writes(&mut v, &FOUR_WORDS);
    let dma = writes(&mut v, &[0xC000, 0x0080]).unwrap();
    assert_eq!((dma.target, dma.stall_ns()), (DmaTarget::Cram, 0));
    v.dma_apply(&dma, &[5, 6, 7, 8]);
    assert_eq!(v.cram[..4], [5, 6, 7, 8]);
    // VSRAM : arrêt à l'adresse 0x80 sans toucher aux registres
    writes(&mut v, &FOUR_WORDS);
    let dma = writes(&mut v, &[0x407C, 0x0090]).unwrap();
    assert_eq!(dma.target, DmaTarget::Vsram);
    v.dma_apply(&dma, &[1, 2, 3, 4]);
    assert_eq!(v.vsram[62..], [1, 2]);
    assert_eq!(v.regs[0x13], 4);
}

#[test]
fn fill() {
    let mut v = setup();
    writes(&mut v, &[0x8F01, 0x9303, 0x9400, 0x9780, 0x4000, 0x0080]);
    v.write_data(0xABCD);
    assert_eq!(v.vram[..3], [0xABAB, 0xABAB, 0]);
    assert_eq!((v.address, v.regs[0x13]), (4, 0));
}

#[test]
fn copy() {
    let mut v = setup();
    v.vram[..2].copy_from_slice(&[0x1122, 0x3344]);
    writes(&mut v, &[0x8F01, 0x9304, 0x9400, 0x9500, 0x9600, 0x97C0]);
    assert_eq!(writes(&mut v, &[0x4100, 0x00C0]), None);
    assert_eq!(v.vram[0x80..0x82], [0x1122, 0x3344]);
}
