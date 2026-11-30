//! Références produites par le C++ de ymfm (tools/ym3438_golden.py). Ne pas les régénérer.
use s16_ym3438::common::YmfmInterface;
use s16_ym3438::ym3438::Ym3438;

/// Hôte sans minuteries ni occupation.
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

fn read(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/../../tests-data/ym3438/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path} : {e}"))
}

fn check(name: &str) {
    let writes = read(&format!("{name}.w"));
    let expected = read(&format!("{name}.o"));
    assert!(!expected.is_empty() && expected.len().is_multiple_of(4));
    let mut writes = writes.as_chunks::<6>().0.iter().peekable();
    let mut host = Quiet;
    let mut chip = Ym3438::new();
    chip.reset(&mut host);
    for (n, pair) in expected.as_chunks::<4>().0.iter().enumerate() {
        while let Some(w) = writes.peek() {
            if u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize > n {
                break;
            }
            chip.write(u32::from(w[4]), w[5], &mut host);
            writes.next();
        }
        let wanted =
            [[pair[0], pair[1]], [pair[2], pair[3]]].map(|b| i32::from(i16::from_le_bytes(b)));
        let got = chip.generate();
        assert_eq!(got, wanted, "{name} : premier écart à l'échantillon {n}");
    }
    assert!(writes.next().is_none(), "{name} : écritures restantes");
}

macro_rules! oracle {
    ($($test:ident => $name:literal),* $(,)?) => {
        $(#[test] fn $test() { check($name) })*
    };
}

oracle!(
    oracle_algo7 => "algo7",
    oracle_algo4_keyoff => "algo4_keyoff",
    oracle_six_channels => "six_channels",
    oracle_lfo => "lfo",
    oracle_ssg_eg => "ssg_eg",
    oracle_ch3_dac => "ch3_dac",
    oracle_fuzz1 => "fuzz1",
    oracle_fuzz2 => "fuzz2",
);
