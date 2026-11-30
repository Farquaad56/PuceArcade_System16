//! Valeurs de la carte T914.
use crate::common::{Output, YmfmInterface};
use crate::fm_engine::FmEngine;

struct Quiet;

impl YmfmInterface for Quiet {
    fn sync_mode_write(&mut self, _data: u8) {}
    fn sync_check_interrupts(&mut self) {}
    fn set_timer(&mut self, _tnum: u32, _duration: i32) {}
    fn set_busy_end(&mut self, _clocks: u32) {}
    fn is_busy(&self) -> bool {
        false
    }
}

fn run(engine: &mut FmEngine, steps: usize) -> Vec<[i32; 2]> {
    (0..steps)
        .map(|_| {
            engine.clock(FmEngine::ALL_CHANNELS);
            let mut out = Output::<2> { data: [0, 0] };
            engine.output(&mut out, 5, 256, FmEngine::ALL_CHANNELS);
            out.data
        })
        .collect()
}

#[test]
fn a_note_starts_on_key_on_and_fades_after_key_off() {
    let mut host = Quiet;
    let mut engine = FmEngine::new();
    engine.reset(&mut host);
    assert!(run(&mut engine, 1000).iter().all(|s| *s == [0, 0]));
    let mut write = |e: &mut FmEngine, r: u16, v: u8| e.write(r, v, &mut host);
    write(&mut engine, 0xB0, 0x07);
    for operator in [0x00, 0x04, 0x08, 0x0C] {
        write(&mut engine, 0x30 + operator, 0x01);
        write(&mut engine, 0x40 + operator, 0x00);
        write(&mut engine, 0x50 + operator, 0x1F);
        write(&mut engine, 0x80 + operator, 0x0F);
    }
    write(&mut engine, 0xA4, 0x22);
    write(&mut engine, 0xA0, 0x69);
    write(&mut engine, 0x28, 0xF0);
    assert!(run(&mut engine, 100).iter().any(|s| *s != [0, 0]));
    write(&mut engine, 0x28, 0x00);
    let tail = run(&mut engine, 5000);
    assert!(tail[4900..].iter().all(|s| *s == [0, 0]));
}
