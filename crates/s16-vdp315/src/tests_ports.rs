//! Valeurs de la carte T902.
use crate::Vdp;

fn command(v: &mut Vdp, first: u16, second: u16) {
    v.write_ctrl(first);
    v.write_ctrl(second);
}

fn mode5() -> Vdp {
    let mut v = Vdp::new();
    v.write_ctrl(0x8104);
    v.write_ctrl(0x8F02);
    v
}

#[test]
fn registers_above_ten_need_mode_5() {
    let mut v = Vdp::new();
    v.write_ctrl(0x8F02);
    assert_eq!(v.regs[15], 0);
    assert_eq!(mode5().regs[15], 2);
}

#[test]
fn vram_writes_and_odd_address() {
    let mut v = mode5();
    command(&mut v, 0x4000, 0x0003);
    v.write_data(0x1234);
    v.write_data(0x5678);
    assert_eq!((v.vram[0x6000], v.vram[0x6001]), (0x1234, 0x5678));
    command(&mut v, 0x4001, 0x0000);
    v.write_data(0x1234);
    assert_eq!(v.vram[0], 0x3412);
}

#[test]
fn auto_increment_is_the_register_value() {
    let mut v = mode5();
    v.write_ctrl(0x8F20);
    command(&mut v, 0x4000, 0x0000);
    v.write_data(1);
    v.write_data(2);
    assert_eq!((v.vram[0], v.vram[0x10]), (1, 2));
}

#[test]
fn cram_vsram_and_colors() {
    let mut v = mode5();
    command(&mut v, 0xC006, 0x0000);
    v.write_data(0x0EEE);
    assert_eq!(v.cram[3], 0x0EEE);
    assert_eq!(v.colors()[3], 0xFF_FFFF);
    command(&mut v, 0xC000, 0x0000);
    for word in [0x000E, 0x0002, 0x0800] {
        v.write_data(word);
    }
    assert_eq!(v.colors()[..3], [0xFF_0000, 0x34_0000, 0x00_0090]);
    command(&mut v, 0x4000, 0x0010);
    v.write_data(0x0123);
    assert_eq!(v.vsram[0], 0x0123);
}

#[test]
fn reads_follow_the_code() {
    let mut v = mode5();
    v.vram[0x6000] = 0xAAAA;
    v.vram[0x6001] = 0xBBBB;
    v.vsram[0] = 0x0123;
    v.cram[3] = 0x0EEE;
    command(&mut v, 0x0000, 0x0003);
    assert_eq!((v.read_data(), v.read_data()), (0xAAAA, 0xBBBB));
    command(&mut v, 0x0000, 0x0010);
    assert_eq!(v.read_data(), 0x0123);
    command(&mut v, 0x0006, 0x0020);
    assert_eq!(v.read_data(), 0x0EEE);
    command(&mut v, 0x4000, 0x0000);
    assert_eq!(v.read_data(), 0xFFFF);
}

#[test]
fn sprite_table_is_cached() {
    let mut v = mode5();
    v.write_ctrl(0x8C81);
    v.write_ctrl(0x857C);
    command(&mut v, 0x7800, 0x0003);
    v.write_data(0x1111);
    assert_eq!(v.sat[0], 0x1111);
    let before = v.sat.clone();
    command(&mut v, 0x7C00, 0x0003);
    v.write_data(0x2222);
    assert_eq!(v.sat, before);
}
