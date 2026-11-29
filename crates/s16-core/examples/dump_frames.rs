//! Dump Shinobi frames as PNG files for visual inspection.
//! Usage: cargo run --release -p s16-core --example dump_frames [frames]
//! Default: 300 frames, dumping every 30th frame.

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
    let game = load_game(&config, "shinobi").expect("Failed to load shinobi game");
    let mut machine = Machine::new(game);

    // Create output directory
    let out_dir = manifest_dir.join("../../target/frames/shinobi_dump");
    std::fs::create_dir_all(&out_dir).expect("Failed to create output directory");

    println!(
        "Running Shinobi for {} frames, dumping every 30th frame...",
        total_frames
    );

    for frame in 1..=total_frames {
        machine.run_frame();

        if machine.cpu.is_halted() {
            panic!("Double fault detected at frame {}", frame);
        }

        // Dump every 30th frame
        if frame % 30 == 0 {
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
