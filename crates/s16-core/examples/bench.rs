//! Mesure de performances (T801) : trames/s, part du rendu, CRC final stable.
//! Usage : cargo run --release -p s16-core --example bench [trames]
//! Pièce à la trame 900, start à la trame 960 : la mesure couvre démo et jeu.

use std::path::Path;
use std::time::{Duration, Instant};

use s16_common::video::Framebuffer;
use s16_core::machine::Machine;
use s16_core::{load_game, Config, InputState};
use s16_gfx::render::{render_frame, GfxRom};

const DEFAULT_FRAMES: u64 = 3600;
const TARGET_FPS: f64 = 120.0;

struct Sample {
    emulation: Duration,
    render: Duration,
    crc: u32,
}

fn frame_crc(fb: &Framebuffer) -> u32 {
    let bytes: Vec<u8> = fb.pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
    s16_common::crc::crc32(&bytes)
}

/// Joue `frames` trames. Le rendu de chaque trame est refait à part pour le chronométrer
/// (le cœur déterministe ne contient aucune horloge).
fn run(config: &Config, name: &str, frames: u64) -> Result<Sample, String> {
    let game = load_game(config, name).map_err(|e| format!("{name} : {e:?}"))?;
    let board = game.set.board;
    let (tiles, sprites) = (game.tiles.clone(), game.sprites.clone());
    let mut machine = Machine::new(game);
    let mut fb = Framebuffer::new();
    let (mut emulation, mut render) = (Duration::ZERO, Duration::ZERO);
    for frame in 1..=frames {
        let mut service = 0xFF;
        if (900..910).contains(&frame) {
            service &= !0x01;
        }
        if (960..970).contains(&frame) {
            service &= !0x10;
        }
        machine.set_inputs(InputState {
            service,
            ..Default::default()
        });
        let start = Instant::now();
        machine.run_frame();
        std::hint::black_box(machine.take_audio());
        emulation += start.elapsed();

        let hw = &machine.hw;
        let rom = GfxRom {
            tiles: &tiles,
            sprites: &sprites,
            sprite_banks: hw.sprite_banks(),
            alt_tiles: false,
        };
        let latch = hw.latch();
        let start = Instant::now();
        render_frame(board, hw.video(), hw.ctl(), &latch, &rom, &mut fb);
        render += start.elapsed();
        std::hint::black_box(&fb);
    }
    Ok(Sample {
        emulation,
        render,
        crc: frame_crc(machine.framebuffer()),
    })
}

fn main() -> Result<(), String> {
    let frames = match std::env::args().nth(1) {
        Some(s) => s.parse().map_err(|e| format!("nombre de trames : {e}"))?,
        None => DEFAULT_FRAMES,
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../s16.toml");
    let config = Config::load(&path).map_err(|e| format!("s16.toml : {e:?}"))?;
    for name in ["shinobi", "shinobi5"] {
        let first = run(&config, name, frames)?;
        let second = run(&config, name, frames)?;
        let fps = frames as f64 / first.emulation.as_secs_f64();
        let share = 100.0 * first.render.as_secs_f64() / first.emulation.as_secs_f64();
        let stable = if first.crc == second.crc {
            "stable"
        } else {
            "INSTABLE"
        };
        let verdict = if fps >= TARGET_FPS {
            "atteint"
        } else {
            "NON atteint"
        };
        println!(
            "{name} : {frames} trames, {fps:.1} trames/s (objectif {TARGET_FPS} {verdict}), \
             rendu {share:.1} %, CRC final {:08X} ({stable})",
            first.crc
        );
        if first.crc != second.crc {
            return Err(format!("{name} : CRC final différent entre deux passes"));
        }
    }
    Ok(())
}
