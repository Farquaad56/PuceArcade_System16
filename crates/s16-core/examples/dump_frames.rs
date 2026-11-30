//! Dump frames as PNG files for visual inspection.
//! Usage: cargo run --release -p s16-core --example dump_frames [frames] [game] [step]
//! Defaults: 300 frames, shinobi, every 30th frame. Coin at frame 900, start at 960.

use std::env;
use std::path::Path;

use s16_core::machine::Machine;
use s16_core::{load_game, Config};

fn main() {
    let args: Vec<String> = env::args().collect();
    let total_frames: u64 = if args.len() > 1 {
        args[1].parse().expect("Invalid frame count")
    } else {
        300
    };

    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config_path = manifest_dir.join("../../s16.toml");
    let config = Config::load(&config_path).expect("Failed to load s16.toml");
    let name = args.get(2).map_or("shinobi", String::as_str);
    let step: u64 = args.get(3).map_or(30, |s| s.parse().expect("Invalid step"));
    let game = load_game(&config, name).expect("Failed to load game");
    let mut machine = Machine::new(game);

    // Create output directory
    let out_dir = manifest_dir.join(format!("../../target/frames/{name}_dump"));
    std::fs::create_dir_all(&out_dir).expect("Failed to create output directory");

    println!("Running {name} for {total_frames} frames, dumping every {step}th frame...");

    for frame in 1..=total_frames {
        let mut service = 0xFF;
        // S16_NO_COIN : mode d'attraction seul, comme les captures de référence MAME
        let coin = env::var_os("S16_NO_COIN").is_none();
        if coin && (900..910).contains(&frame) {
            service &= !0x01; // pièce 1
        }
        if coin && (960..970).contains(&frame) {
            service &= !0x10; // start 1
        }
        machine.set_inputs(s16_core::InputState {
            service,
            ..Default::default()
        });
        machine.run_frame();

        if machine.cpu.is_halted() {
            panic!("Double fault detected at frame {}", frame);
        }

        if frame % step == 0 {
            let path = out_dir.join(format!("f{:06}.png", frame));
            write_png(machine.framebuffer(), &path);
            println!("Dumped frame {} to {}", frame, path.display());
        }
    }

    println!("Done. Frames saved to {}", out_dir.display());
}

/// Write framebuffer as PNG file (simplified version for example).
fn write_png(fb: &s16_common::video::Framebuffer, path: &Path) {
    use std::fs;
    use std::io::BufWriter;

    let file = fs::File::create(path).expect("Failed to create PNG file");
    let writer = BufWriter::new(file);

    let mut encoder = png::Encoder::new(writer, 320, 224);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("Failed to write PNG header");

    // All pixel data in one buffer (row-major).
    let total_bytes = 320 * 224 * 3;
    let mut img_data = vec![0u8; total_bytes];
    for y in 0..224 {
        for x in 0..320 {
            let idx = y * 320 + x;
            let pixel = fb.pixels[idx];
            let r = (pixel >> 16) as u8;
            let g = ((pixel >> 8) & 0xFF) as u8;
            let b = (pixel & 0xFF) as u8;
            img_data[idx * 3] = r;
            img_data[idx * 3 + 1] = g;
            img_data[idx * 3 + 2] = b;
        }
    }
    writer
        .write_image_data(&img_data)
        .expect("Failed to write PNG data");
}
