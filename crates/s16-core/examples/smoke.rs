//! Essai de fumée d'un jeu : démarrage, pièce, start, commandes et son, avec captures PNG.
//! Usage : cargo run --release -p s16-core --example smoke -- <dossier roms> <sortie> <jeu>...

use std::path::{Path, PathBuf};

use s16_core::controls::{ControlMapper, Controls, Panel};
use s16_core::machine::Machine;
use s16_core::{load_game, Config, InputState};

const SHOTS: [u64; 8] = [300, 600, 890, 1150, 1500, 2100, 2700, 3600];

/// Pièce à 900, start à 960 puis 1200, ensuite bouton 1 et directions.
fn inputs(frame: u64, play: bool) -> InputState {
    let mut i = InputState::default();
    let within = |a: u64, b: u64| (a..b).contains(&frame);
    if within(900, 910) {
        i.service &= !0x01;
    }
    if within(960, 970) || within(1200, 1210) {
        i.service &= !0x10;
    }
    if play && frame >= 1300 {
        if frame % 60 < 8 {
            i.p1 &= !0x02; // bouton 1
        }
        if frame % 240 < 120 && frame >= 2200 {
            i.p1 &= !0x40; // droite
        }
        if frame % 150 < 6 && frame >= 2200 {
            i.p1 &= !0x04; // bouton 2
        }
    }
    i
}

/// Même scénario que `inputs`, pour un panneau à commandes spéciales.
fn panel(frame: u64, play: bool, controls: Controls) -> Panel {
    let std = inputs(frame, play);
    let held = |byte: u8, bit: u8| byte & bit == 0;
    let mut p = Panel::default();
    p.coins[0] = held(std.service, 0x01);
    let pad = &mut p.players[0];
    pad.start = held(std.service, 0x10);
    pad.buttons[0] = held(std.p1, 0x02);
    pad.buttons[1] = held(std.p1, 0x04);
    pad.right = held(std.p1, 0x40);
    // SDI : le viseur est sur les boutons 3 à 6
    pad.buttons[5] = controls == Controls::Sdi && pad.right;
    p
}

struct Run {
    shots: Vec<Vec<u32>>,
    peak: [f32; 2],
    colours: usize,
}

fn run(cfg: &Config, name: &str, play: bool) -> Result<Run, String> {
    let game = load_game(cfg, name).map_err(|e| e.to_string())?;
    let controls = game.set.controls;
    let mut mapper = ControlMapper::new(controls, game.set.board);
    let mut m = Machine::new(game);
    let mut r = Run {
        shots: Vec::new(),
        peak: [0.0; 2],
        colours: 0,
    };
    for frame in 1..=SHOTS[SHOTS.len() - 1] {
        match mapper.map(&panel(frame, play, controls)) {
            Some((ports, extra)) => {
                m.set_inputs(ports);
                m.set_extra_inputs(extra);
            }
            None => m.set_inputs(inputs(frame, play)),
        }
        m.run_frame();
        let audio = m.take_audio();
        let half = usize::from(frame > 900);
        r.peak[half] = audio
            .iter()
            .fold(r.peak[half], |p, s| p.max(s[0].abs()).max(s[1].abs()));
        if m.cpu.is_halted() {
            return Err(format!("CPU arrêté à la trame {frame}"));
        }
        if SHOTS.contains(&frame) {
            let pixels = m.framebuffer().pixels.to_vec();
            let mut c = pixels.clone();
            c.sort_unstable();
            c.dedup();
            r.colours = r.colours.max(c.len());
            r.shots.push(pixels);
        }
    }
    Ok(r)
}

fn write_ppm(path: &Path, pixels: &[u32]) -> std::io::Result<()> {
    let mut out = b"P6 320 224 255\n".to_vec();
    out.extend(pixels.iter().flat_map(|p| {
        let [_, r, g, b] = p.to_be_bytes();
        [r, g, b]
    }));
    std::fs::write(path, out)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "usage : smoke <roms> <sortie> <jeu>...";
    let roms = PathBuf::from(args.next().ok_or(usage)?);
    let out = PathBuf::from(args.next().ok_or(usage)?);
    let toml = out.join("smoke.toml");
    std::fs::create_dir_all(&out)?;
    std::fs::write(&toml, format!("[paths]\nroms_dir = '{}'\n", roms.display()))?;
    let cfg = Config::load(&toml)?;
    for name in args {
        let (played, idle) = match (run(&cfg, &name, true), run(&cfg, &name, false)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => {
                println!("{name} ECHEC {e}");
                continue;
            }
        };
        for (k, shot) in played.shots.iter().enumerate() {
            write_ppm(&out.join(format!("{name}_{k}.ppm")), shot)?;
        }
        println!(
            "{name} ok couleurs={} son_demo={:.2} son_jeu={:.2} commandes={}",
            played.colours,
            played.peak[0],
            played.peak[1],
            played.shots.last() != idle.shots.last()
        );
    }
    Ok(())
}
