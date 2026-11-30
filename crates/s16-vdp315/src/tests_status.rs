//! Valeurs des cartes T904 et T907.
use crate::Vdp;

#[test]
fn status_bits() {
    let mut v = Vdp::new();
    assert_eq!(v.read_status(0), 0x3608);
    v.write_ctrl(0x8144);
    let at = |v: &Vdp, h| v.read_status(h);
    assert_eq!(
        [at(&v, 0), at(&v, 400), at(&v, 401), at(&v, 461)],
        [0x3600, 0x3600, 0x3604, 0x3600]
    );
    v.start_line(224);
    assert_eq!(v.read_status(0), 0x3688);
    v.start_line(0);
    assert_eq!(v.read_status(0), 0x3680);
}

#[test]
fn hv_counters() {
    let mut v = Vdp::new();
    v.start_line(10);
    assert_eq!(
        [v.read_hv(100), v.read_hv(248), v.read_hv(461)],
        [0x0A64, 0x0AAF, 0x0B84]
    );
    v.start_line(234);
    assert_eq!(v.read_hv(0) >> 8, 0xEA);
    v.start_line(235);
    assert_eq!(v.read_hv(0) >> 8, 0xE5);
}

#[test]
fn one_sprite_and_display_off() {
    let mut v = Vdp::new();
    for word in [0x8104, 0x8144, 0x8578, 0x8C81] {
        v.write_ctrl(word);
    }
    // sprite 1x1, tuile 1 unie de couleur 5, palette 1, à (0, 0)
    v.vram[16..32].fill(0x5555);
    v.sat[..4].copy_from_slice(&[128, 0, 0, 0]);
    v.vram[0x7800..0x7804].copy_from_slice(&[128, 0, 0x2001, 128]);
    let mut out = [0u8; 320];
    v.render_line(0, &mut out);
    assert_eq!(out[..9], [21, 21, 21, 21, 21, 21, 21, 21, 0]);
    v.write_ctrl(0x8104);
    v.render_line(0, &mut out);
    assert_eq!(out, [0u8; 320]);
}
