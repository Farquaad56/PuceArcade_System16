//! Images de référence calculées avec le C++ de MAME (tools/vdp_golden.py).
use s16_vdp315::Vdp;

fn read(name: &str) -> Vec<u8> {
    let path = format!("{}/../../tests-data/vdp/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path} : {e}"))
}

fn scene(name: &str) -> Vdp {
    let data = read(&format!("{name}.in"));
    let mut vdp = Vdp::new();
    vdp.regs.copy_from_slice(&data[..32]);
    let mut words = data[32..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&b| u16::from_be_bytes(b));
    for memory in [&mut vdp.vsram, &mut vdp.vram, &mut vdp.sat] {
        for word in memory.iter_mut() {
            *word = words.next().expect("fichier trop court");
        }
    }
    vdp
}

fn check(name: &str) {
    let mut vdp = scene(name);
    let expected = read(&format!("{name}.out"));
    assert_eq!(expected.len(), 320 * 224);
    let mut first = None;
    let mut count = 0;
    for (line, row) in expected.as_chunks::<320>().0.iter().enumerate() {
        let mut out = [0u8; 320];
        vdp.render_line(line as u16, &mut out);
        for x in 0..320 {
            if out[x] != row[x] {
                count += 1;
                first.get_or_insert((line, x, row[x], out[x]));
            }
        }
    }
    assert!(
        count == 0,
        "{name} : {count} différences ; première (ligne, x, attendu, obtenu) {first:?}"
    );
}

macro_rules! golden {
    ($($test:ident => $name:literal),* $(,)?) => {
        $(#[test] fn $test() { check($name) })*
    };
}

golden!(
    golden_b_plain => "b_plain",
    golden_b_scroll => "b_scroll",
    golden_b_cell => "b_cell",
    golden_a_scroll => "a_scroll",
    golden_a_window => "a_window",
    golden_a_window_right => "a_window_right",
    golden_spr_basic => "spr_basic",
    golden_spr_many => "spr_many",
    golden_mix_all => "mix_all",
    golden_mix_shadow => "mix_shadow",
    golden_mode32 => "mode32",
);
