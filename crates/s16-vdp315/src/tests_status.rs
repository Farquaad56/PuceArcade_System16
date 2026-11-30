use crate::Vdp;

#[test]
fn status_reset_value() {
    let v = Vdp::new();
    // At reset: display disabled (reg[1]=0) → vblank forced to 1
    assert_eq!(v.read_status(0), 0x3608);
}

#[test]
fn status_display_enabled() {
    let mut v = Vdp::new();
    // Enable display: reg[1] bit 7 (MEGADRIVE_REG01_DISP_ENABLE)
    v.write_ctrl(0x8144);
    assert_eq!(v.read_status(0), 0x3600);
}

#[test]
fn status_hblank_timing() {
    let mut v = Vdp::new();
    v.write_ctrl(0x8144); // enable display
                          // hpos <= 400: no hblank flag
    assert_eq!(v.read_status(400), 0x3600);
    // 400 < hpos <= 460: hblank flag set (bit 2)
    assert_eq!(v.read_status(401), 0x3604);
    // hpos > 460: hblank cleared again
    assert_eq!(v.read_status(461), 0x3600);
}

#[test]
fn start_line_vblank_and_irq() {
    let mut v = Vdp::new();
    v.write_ctrl(0x8144); // enable display

    // Line 224: enter vblank, set irq6 pending
    v.start_line(224);
    assert_eq!(v.read_status(0), 0x3688); // bit 7 (irq6) + bit 3 (vblank)

    // Line 0: exit vblank, toggle odd_frame
    v.start_line(0);
    assert_eq!(v.read_status(0), 0x3680); // bit 7 still set (never cleared on S18)
}

#[test]
fn hv_counters_normal() {
    let mut v = Vdp::new();
    v.write_ctrl(0x8144);

    // Line 10, various hpos values
    v.start_line(10);
    assert_eq!(v.read_hv(100), 0x0A64); // v=10, h=100
    assert_eq!(v.read_hv(248), 0x0AAF); // v=10, h=248-73=175 (hpos > 0xF7)
    assert_eq!(v.read_hv(461), 0x0B84); // v=11 (hpos>460 increments), h=461-73=388&FF=132
}

#[test]
fn hv_counters_vblank_wrap() {
    let mut v = Vdp::new();
    v.write_ctrl(0x8144);

    // Line 234: last normal line, vc table gives 0xEA
    v.start_line(234);
    assert_eq!(v.read_hv(100) >> 8, 0xEA);

    // Line 235: wraps to 0xE5 in the NTSC 224-line table
    v.start_line(235);
    assert_eq!(v.read_hv(100) >> 8, 0xE5);
}
