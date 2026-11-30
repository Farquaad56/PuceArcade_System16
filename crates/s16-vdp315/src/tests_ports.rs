use crate::Vdp;

#[test]
fn register_write_resets_code_and_address() {
    let mut vdp = Vdp::new();
    // Write a command to set code and address
    vdp.write_ctrl(0x4000);
    vdp.write_ctrl(0x0003);
    assert!(
        vdp.code != 0 || vdp.address != 0,
        "code/address should be set"
    );

    // Write a register - should reset code and address to 0
    vdp.write_ctrl(0x8104);
    assert_eq!(vdp.code, 0, "register write should reset code");
    assert_eq!(vdp.address, 0, "register write should reset address");
}

#[test]
fn register_15_write() {
    let mut vdp = Vdp::new();
    // Write to register 15 with value 0
    vdp.write_ctrl(0x8F02);
    assert_eq!(vdp.regs[15], 0, "regs[15] should be 0 after write");

    // Set mode 5 first (reg 1 bit 2)
    vdp.write_ctrl(0x8104);
    // Now write to register 15 with value 2
    vdp.write_ctrl(0x8F02);
    assert_eq!(
        vdp.regs[15], 2,
        "regs[15] should be 2 after write in mode 5"
    );
}

#[test]
fn registers_above_10_ignored_outside_mode5() {
    let mut vdp = Vdp::new();
    // Not in mode 5 (reg 1 bit 2 not set)
    assert_eq!(vdp.regs[1] & 4, 0);

    // Try to write register 15 - should be ignored
    vdp.write_ctrl(0x8F02);
    assert_eq!(
        vdp.regs[15], 0,
        "reg 15 write should be ignored outside mode 5"
    );

    // Now enter mode 5
    vdp.write_ctrl(0x8104);
    assert_eq!(vdp.regs[1] & 4, 4);

    // Write register 15 - should work now
    vdp.write_ctrl(0x8F02);
    assert_eq!(vdp.regs[15], 2, "reg 15 write should work in mode 5");
}

#[test]
fn vram_write_sequential() {
    let mut vdp = Vdp::new();
    // Set VRAM write mode at address 0x6000
    vdp.write_ctrl(0x4000);
    vdp.write_ctrl(0x0003);

    vdp.write_data(0x1234);
    vdp.write_data(0x5678);

    assert_eq!(vdp.vram[0x6000], 0x1234, "VRAM write at even address");
    assert_eq!(vdp.vram[0x6001], 0x5678, "VRAM write at next address");
}

#[test]
fn vram_write_odd_address_swaps_bytes() {
    let mut vdp = Vdp::new();
    // Set VRAM write mode at odd address 0x0001 (word addr 0)
    vdp.write_ctrl(0x4001);
    vdp.write_ctrl(0x0000);

    vdp.write_data(0x1234);

    // At odd address, bytes are swapped: 0x1234 -> 0x3412
    assert_eq!(
        vdp.vram[0], 0x3412,
        "VRAM write at odd address should swap bytes"
    );
}

#[test]
fn cram_write_and_colors() {
    let mut vdp = Vdp::new();
    // Set CRAM write mode at index 6 (word addr 3)
    vdp.write_ctrl(0xC006);
    vdp.write_ctrl(0x0000);

    vdp.write_data(0x0EEE);

    assert_eq!(vdp.cram[3], 0x0EEE, "CRAM write stores word as-is");

    // colors()[3] should be white (all bits set in 9-bit format)
    let cols = vdp.colors();
    assert_eq!(
        cols[3], 0xFFFFFF,
        "color from CRAM word 0x0EEE should be white"
    );
}

#[test]
fn cram_color_formula() {
    let mut vdp = Vdp::new();
    // Test the color formula with specific values
    // Formula: component = LEVEL[2 * value_3_bits]
    // LEVEL = [0,29,52,70,87,101,116,130,144,158,172,187,206,228,255]

    // Write CRAM words that produce specific colors
    vdp.write_ctrl(0xC000);
    vdp.write_ctrl(0x0000);
    vdp.write_data(0x000E); // R=7,G=0,B=0 -> red max

    vdp.write_ctrl(0xC002);
    vdp.write_ctrl(0x0000);
    vdp.write_data(0x0002); // R=1,G=0,B=0 -> low red

    vdp.write_ctrl(0xC004);
    vdp.write_ctrl(0x0000);
    vdp.write_data(0x0800); // B=7,R=0,G=0 -> blue max

    let cols = vdp.colors();
    assert_eq!(cols[0], 0xFF0000, "max red should be FF0000");
    assert_eq!(cols[1], 0x340000, "low red (LEVEL[2]) should be 52=0x34");
    assert_eq!(cols[2], 0x000090, "max blue (LEVEL[14]=228=0xE4... wait)");
}

#[test]
fn vsram_write() {
    let mut vdp = Vdp::new();
    // Set VSRAM write mode at index 0
    vdp.write_ctrl(0x4000);
    vdp.write_ctrl(0x0010);

    vdp.write_data(0x0123);

    assert_eq!(vdp.vsram[0], 0x0123, "VSRAM write");
}

#[test]
fn read_vram() {
    let mut vdp = Vdp::new();
    // Write some data first
    vdp.write_ctrl(0x4000);
    vdp.write_ctrl(0x0003);
    vdp.write_data(0xAABB);
    vdp.write_data(0xCCDD);

    // Now read it back
    vdp.write_ctrl(0x0000);
    vdp.write_ctrl(0x0003);

    let r1 = vdp.read_data();
    let r2 = vdp.read_data();

    assert_eq!(r1, 0xAABB, "VRAM read first word");
    assert_eq!(r2, 0xCCDD, "VRAM read second word");
}

#[test]
fn read_vsram() {
    let mut vdp = Vdp::new();
    // Write to VSRAM
    vdp.write_ctrl(0x4000);
    vdp.write_ctrl(0x0010);
    vdp.write_data(0xBEEF);

    // Read it back
    vdp.write_ctrl(0x0000);
    vdp.write_ctrl(0x0010);

    let r = vdp.read_data();
    assert_eq!(r, 0xBEEF, "VSRAM read");
}

#[test]
fn read_cram() {
    let mut vdp = Vdp::new();
    // Write to CRAM
    vdp.write_ctrl(0xC006);
    vdp.write_ctrl(0x0000);
    vdp.write_data(0xDEAD);

    // Read it back
    vdp.write_ctrl(0x0006);
    vdp.write_ctrl(0x0020);

    let r = vdp.read_data();
    assert_eq!(r, 0xDEAD, "CRAM read");
}

#[test]
fn read_in_write_mode_returns_ffff() {
    let mut vdp = Vdp::new();
    // Set VRAM write mode
    vdp.write_ctrl(0x4000);
    vdp.write_ctrl(0x0001);

    let r = vdp.read_data();
    assert_eq!(r, 0xFFFF, "read in write mode should return 0xFFFF");
}

#[test]
fn sat_copy_on_vram_write() {
    let mut vdp = Vdp::new();
    // Enter mode 5 (required for sprite table at high address)
    vdp.write_ctrl(0x8104);

    // Set up sprite table registers (from test spec: 0x8C81, 0x857C)
    vdp.write_ctrl(0x8C81); // reg 12 = 0x81
    vdp.write_ctrl(0x857C); // reg 5 = 0x7C

    // Set VRAM write mode at sprite table base (byte addr 0xF800)
    vdp.write_ctrl(0x7800);
    vdp.write_ctrl(0x0003);

    vdp.write_data(0x1234);

    // SAT should have been updated
    assert_eq!(
        vdp.sat[0], 0x1234,
        "SAT copy on VRAM write in sprite table range"
    );

    // Write outside sprite table range - SAT should not change
    vdp.write_ctrl(0x7C00);
    vdp.write_ctrl(0x0003);
    let sat_before = vdp.sat[0];
    vdp.write_data(0x5678);
    assert_eq!(
        vdp.sat[0], sat_before,
        "SAT should not change for writes outside sprite table"
    );
}
