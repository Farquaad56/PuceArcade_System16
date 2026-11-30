use crate::ports::{Dma68k, DmaTarget};
use crate::Vdp;

/// Test DMA setup and detection (68000 to VRAM)
#[test]
fn test_dma_vram_detection() {
    let mut vdp = Vdp::new();

    // Preparation: enable DMA mode
    vdp.write_ctrl(0x8104); // reg 1 = 4
    vdp.write_ctrl(0x8114); // reg 1 = 20 (DMA enable bit set)
    vdp.write_ctrl(0x8F02); // reg 15 = 2 (auto-increment by 4 bytes)

    // Set length: 4 words (8 bytes) -> r13=4, r14=0
    vdp.write_ctrl(0x9304); // write to m_regs[0x13] with value 4
    vdp.write_ctrl(0x9400); // write to m_regs[0x14] with value 0

    // Set source: 0x1000 -> r15=0, r16=8, r17=0
    vdp.write_ctrl(0x9500); // write to m_regs[0x15] with value 0
    vdp.write_ctrl(0x9608); // write to m_regs[0x16] with value 8
    vdp.write_ctrl(0x9700); // write to m_regs[0x17] with value 0

    // Trigger DMA: VRAM write command with DMA bit
    let result = vdp.write_ctrl(0x4000);
    assert!(result.is_none(), "First part of command should return None");

    let dma = vdp.write_ctrl(0x0083);
    assert!(dma.is_some(), "DMA operation should be detected");

    let dma = dma.unwrap();
    assert_eq!(dma.source, 0x1000, "Source address should be 0x1000");
    assert_eq!(dma.length, 8, "Length should be 8 bytes (4 words)");
    assert_eq!(dma.target, DmaTarget::Vram, "Target should be VRAM");

    // Verify Dma68k methods
    assert_eq!(dma.words(), 4, "words() should return 4");
    assert_eq!(dma.address(3), 0x1006, "address(3) should be 0x1006");
    assert_eq!(
        dma.stall_ns(),
        2,
        "stall_ns() should be 2 for VRAM DMA of length 8"
    );
}

/// Test dma_apply with VRAM target
#[test]
fn test_dma_apply_vram() {
    let mut vdp = Vdp::new();

    // Set up DMA parameters manually (bypass detection)
    let dma = Dma68k {
        source: 0x1000,
        length: 8,
        target: DmaTarget::Vram,
    };

    // Set destination address to 0xC000 (word 0x6000)
    vdp.write_ctrl(0x8F02); // reg 15 = 2 (auto-increment by 4 bytes)
    vdp.write_ctrl(0x4000);
    let _ = vdp.write_ctrl(0x00C3); // VRAM write at address 0xC000

    // Apply DMA with test data
    let words = [1u16, 2, 3, 4];
    vdp.dma_apply(&dma, &words);

    // Verify VRAM contents (word addresses 0x6000..0x6004)
    assert_eq!(vdp.vram[0x6000], 1, "VRAM word 0 should be 1");
    assert_eq!(vdp.vram[0x6001], 2, "VRAM word 1 should be 2");
    assert_eq!(vdp.vram[0x6002], 3, "VRAM word 2 should be 3");
    assert_eq!(vdp.vram[0x6003], 4, "VRAM word 3 should be 4");

    // Verify register updates after DMA
    assert_eq!(vdp.regs[0x13], 0, "r13 should be cleared after DMA");
    assert_eq!(
        vdp.regs[0x15], 4,
        "r15 should contain low byte of final source >> 1"
    );
    assert_eq!(
        vdp.regs[0x16], 8,
        "r16 should contain mid byte of final source >> 1"
    );
    assert_eq!(
        vdp.regs[0x17], 0,
        "r17 should be cleared (except DMA type bits)"
    );
}

/// Test DMA disabled returns None
#[test]
fn test_dma_disabled() {
    let mut vdp = Vdp::new();

    // Don't enable DMA (reg 1 bit 4 not set)
    vdp.write_ctrl(0x8104); // reg 1 = 4 (no DMA enable)

    // Set up length and source registers
    vdp.write_ctrl(0x9304);
    vdp.write_ctrl(0x9400);
    vdp.write_ctrl(0x9500);
    vdp.write_ctrl(0x9608);
    vdp.write_ctrl(0x9700);

    // Trigger - should return None because DMA is disabled
    let result = vdp.write_ctrl(0x4000);
    assert!(result.is_none());
    let result = vdp.write_ctrl(0x0083);
    assert!(result.is_none(), "DMA should not be detected when disabled");
}

/// Test length 0 becomes 0xFFFF
#[test]
fn test_dma_length_zero() {
    let mut vdp = Vdp::new();

    // Enable DMA
    vdp.write_ctrl(0x8114); // reg 1 = 20 (DMA enable)

    // Set length to 0
    vdp.write_ctrl(0x9300);
    vdp.write_ctrl(0x9400);

    // Set source
    vdp.write_ctrl(0x9500);
    vdp.write_ctrl(0x9608);
    vdp.write_ctrl(0x9700);

    // Trigger DMA
    let result = vdp.write_ctrl(0x4000);
    assert!(result.is_none());
    let dma = vdp.write_ctrl(0x0083);
    assert!(dma.is_some());

    let dma = dma.unwrap();
    assert_eq!(dma.length, 0xFFFF, "Length 0 should become 0xFFFF");
    // stall_ns for length 0xFFFF: (65535 * 1000) / 3500 = 18724
    assert_eq!(
        dma.stall_ns(),
        18724,
        "stall_ns() should be 18724 for length 0xFFFF"
    );
}

/// Test source address wraparound
#[test]
fn test_dma_source_wraparound() {
    let dma = Dma68k {
        source: 0xFFFFFE,
        length: 4,
        target: DmaTarget::Vram,
    };

    assert_eq!(dma.address(0), 0xFFFFFE, "address(0) should be 0xFFFFFE");
    // address(1) = 0xFFFFFE + 2 = 0x1000000 > 0xFFFFFF -> wrap to 0xE00000
    assert_eq!(
        dma.address(1),
        0xE00000,
        "address(1) should wrap to 0xE00000"
    );
}

/// Test VRAM fill operation
#[test]
fn test_vram_fill() {
    let mut vdp = Vdp::new();

    // Enable DMA and set up fill mode (type 2 in reg 17 bits 6-7)
    vdp.write_ctrl(0x8114); // reg 1 = 20 (DMA enable)
    vdp.write_ctrl(0x8F01); // reg 15 = 1 (auto-increment by 2 bytes)

    // Set fill length: 3 words -> r13=3, r14=0
    vdp.write_ctrl(0x9303);
    vdp.write_ctrl(0x9400);

    // Set DMA type to 2 (fill) in reg 17
    vdp.write_ctrl(0x9780); // r17 = 0x80 -> bits 6-7 = 2

    // Trigger fill setup (VRAM write command)
    let result = vdp.write_ctrl(0x4000);
    assert!(result.is_none());
    let result = vdp.write_ctrl(0x0080); // VRAM write at address 0
    assert!(result.is_none(), "Fill should not return DMA struct");

    // Execute fill with data value
    vdp.write_data(0xABCD);

    // Verify fill results: first word gets low byte, then high bytes of subsequent words
    // MAME behavior: first write at address 0 (even) stores low byte in high position
    // Then loop fills remaining words with high byte in low position
    assert_eq!(vdp.vram[0], 0xABAB, "VRAM word 0 should be filled");
    assert_eq!(vdp.vram[1], 0xABAB, "VRAM word 1 should be filled");
    assert_eq!(
        vdp.vram[2], 0,
        "VRAM word 2 should not be filled (length was 3 words)"
    );

    // Verify address advanced and length registers cleared
    assert_eq!(vdp.address, 4, "Address should have advanced by 4 bytes");
    assert_eq!(vdp.regs[0x13], 0, "r13 should be cleared after fill");
}

/// Test VRAM copy operation
#[test]
fn test_vram_copy() {
    let mut vdp = Vdp::new();

    // Enable DMA and set up copy mode (type 3 in reg 17 bits 6-7)
    vdp.write_ctrl(0x8114); // reg 1 = 20 (DMA enable)
    vdp.write_ctrl(0x8F01); // reg 15 = 1 (auto-increment by 2 bytes)

    // Set source data in VRAM
    vdp.vram[0] = 0x1122;
    vdp.vram[1] = 0x3344;

    // Set copy length: 4 bytes -> r13=4, r14=0
    vdp.write_ctrl(0x9304);
    vdp.write_ctrl(0x9400);

    // Set source address: 0 -> r15=0, r16=0
    vdp.write_ctrl(0x9500);
    vdp.write_ctrl(0x9600);

    // Set DMA type to 3 (copy) in reg 17 and destination address
    vdp.write_ctrl(0x97C0); // r17 = 0xC0 -> bits 6-7 = 3, dest addr high bits

    // Trigger copy: VRAM write command at destination 0x100 (word 0x80)
    let result = vdp.write_ctrl(0x4100);
    assert!(result.is_none());
    let result = vdp.write_ctrl(0x00C0); // VRAM write at address 0x100
    assert!(result.is_none(), "Copy should not return DMA struct");

    // Verify copy results
    assert_eq!(
        vdp.vram[0x80], 0x1122,
        "VRAM word 0x80 should contain copied data"
    );
    assert_eq!(
        vdp.vram[0x81], 0x3344,
        "VRAM word 0x81 should contain copied data"
    );
}
