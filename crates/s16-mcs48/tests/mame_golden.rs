//! Compare le cœur à MAME : 2000 programmes aléatoires de 400 instructions.
//! Les empreintes viennent du vrai code C++ de MAME : `python tools/mcs48_golden.py`.
//! NE PAS régénérer pour faire passer ce test : `golden.txt` est un oracle.
//! En cas d'écart : `python tools/mcs48_golden.py --trace GRAINE` donne l'état attendu pas à pas ;
//! `MCS48_TRACE=GRAINE cargo test -p s16-mcs48 --test mame_golden -- --nocapture` donne le nôtre.

use s16_mcs48::{Mcs48, Mcs48Bus};

const GOLDEN: &str = include_str!("../../../tests-data/mcs48/golden.txt");
const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

fn mix(hash: &mut u64, value: u32) {
    *hash = (*hash ^ u64::from(value)).wrapping_mul(0x100_0000_01b3);
}

/// Bus pseudo-aléatoire : même générateur que le banc C++, tout accès est haché.
struct RandomBus {
    state: u64,
    io: u64,
}

impl RandomBus {
    fn rnd(&mut self) -> u32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        (self.state >> 24) as u32
    }
    fn log(&mut self, tag: u32, value: u32) {
        mix(&mut self.io, tag);
        mix(&mut self.io, value);
    }
    fn input(&mut self, tag: u32) -> u8 {
        let value = self.rnd() as u8;
        self.log(tag, u32::from(value));
        value
    }
}

impl Mcs48Bus for RandomBus {
    fn p1_in(&mut self) -> u8 {
        self.input(1)
    }
    fn p2_in(&mut self) -> u8 {
        self.input(2)
    }
    fn p1_out(&mut self, val: u8) {
        self.log(3, val.into());
    }
    fn p2_out(&mut self, val: u8) {
        self.log(4, val.into());
    }
    fn t0_in(&mut self) -> bool {
        self.input(5) & 1 != 0
    }
    fn t1_in(&mut self) -> bool {
        self.input(6) & 1 != 0
    }
    fn bus_in(&mut self) -> u8 {
        self.input(7)
    }
    fn bus_out(&mut self, val: u8) {
        self.log(8, val.into());
    }
    fn prog_out(&mut self, level: bool) {
        self.log(9, level.into());
    }
    fn ext_in(&mut self, addr: u8) -> u8 {
        self.log(10, addr.into());
        0
    }
    fn ext_out(&mut self, addr: u8, val: u8) {
        self.log(11, addr.into());
        self.log(11, val.into());
    }
}

fn run(seed: u64, trace: bool) -> u64 {
    let mut bus = RandomBus {
        state: 0x9e37_79b9_7f4a_7c15_u64.wrapping_add(seed.wrapping_mul(0x2545_f491_4f6c_dd1d)),
        io: FNV_BASIS,
    };
    let mut rom: Vec<u8> = (0..1024).map(|_| bus.rnd() as u8).collect();
    // un octet sur quatre : interruptions, retours, banques et timer, trop rares au hasard
    const BIASED: [u8; 12] = [
        0x05, 0x86, 0x86, 0x93, 0x93, 0x83, 0xf5, 0x14, 0x25, 0x55, 0x45, 0x16,
    ];
    for byte in &mut rom {
        let r = bus.rnd();
        if r & 3 == 0 {
            *byte = BIASED[(r >> 2) as usize % 12];
        }
    }
    let mut cpu = Mcs48::new(&rom);
    for byte in &mut cpu.ram {
        *byte = bus.rnd() as u8;
    }
    cpu.a = bus.rnd() as u8;
    cpu.psw = bus.rnd() as u8 & !0x08;
    cpu.timer = bus.rnd() as u8;
    cpu.pc = (bus.rnd() & 0x3ff) as u16;

    let mut digest = FNV_BASIS;
    for step in 0..400 {
        if bus.rnd() & 15 == 0 {
            cpu.set_irq(!cpu.irq_state);
        }
        let cycles = cpu.step(&mut bus);
        let fields: [u32; 18] = [
            cpu.pc.into(),
            cpu.a.into(),
            cpu.psw.into(),
            cpu.f1.into(),
            cpu.a11.into(),
            cpu.p1.into(),
            cpu.p2.into(),
            cpu.timer.into(),
            cpu.prescaler.into(),
            (cpu.t1_history & 3).into(),
            cpu.timecount_enabled.into(),
            cpu.timer_flag.into(),
            cpu.timer_overflow.into(),
            cpu.xirq_enabled.into(),
            cpu.tirq_enabled.into(),
            cpu.irq_in_progress.into(),
            cpu.irq_polled.into(),
            cycles.into(),
        ];
        for value in fields {
            mix(&mut digest, value);
        }
        for byte in cpu.ram {
            mix(&mut digest, byte.into());
        }
        mix(&mut digest, bus.io as u32);
        mix(&mut digest, (bus.io >> 32) as u32);
        if trace {
            let text: Vec<String> = fields.iter().map(|v| format!("{v:x}")).collect();
            let op = rom.get(usize::from(cpu.prevpc)).copied().unwrap_or(0);
            println!("{step} op={op:02x} {}", text.join(" "));
        }
    }
    digest
}

#[test]
fn matches_mame_on_random_programs() {
    if let Ok(seed) = std::env::var("MCS48_TRACE") {
        run(seed.parse().expect("graine numérique"), true);
        return;
    }
    let expected: Vec<&str> = GOLDEN.lines().collect();
    assert_eq!(expected.len(), 2000);
    let bad: Vec<usize> = (0..expected.len())
        .filter(|&seed| format!("{:016x}", run(seed as u64, false)) != expected[seed])
        .collect();
    assert!(
        bad.is_empty(),
        "{} graines divergent de MAME, premières : {:?}",
        bad.len(),
        &bad[..bad.len().min(10)]
    );
}
