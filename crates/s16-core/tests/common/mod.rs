//! Shared test utilities for integration tests.

use std::fs;
use std::io::BufWriter;
use std::path::Path;

use s16_common::crc::crc32;
use s16_common::video::{Framebuffer, HEIGHT, WIDTH};

/// Write framebuffer as PNG file.
pub fn write_png(fb: &Framebuffer, path: &Path) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).ok();
    }

    let file = fs::File::create(path).expect("Failed to create PNG file");
    let writer = BufWriter::new(file);

    let mut encoder = png::Encoder::new(writer, WIDTH as u32, HEIGHT as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("Failed to write PNG header");

    // Framebuffer pixels are 0x00RRGGBB, convert to RGB bytes for PNG.
    // png crate expects all pixel data in one buffer (row-major).
    let total_bytes = WIDTH * HEIGHT * 3;
    let mut img_data = vec![0u8; total_bytes];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let idx = y * WIDTH + x;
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

/// Compute CRC32 of framebuffer pixels.
pub fn framebuffer_crc(fb: &Framebuffer) -> u32 {
    let bytes: Vec<u8> = fb.pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
    crc32(&bytes)
}

/// Update metrics/games.json with test result for a game.
pub fn update_game_metrics(game_name: &str, passed: bool) {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let metrics_path = manifest_dir.join("../../metrics/games.json");

    // Read existing or create new structure (simple JSON parsing without serde).
    let mut pass = 0u64;
    let mut fail = 0u64;
    let mut total = 0u64;

    if metrics_path.exists() {
        let content = fs::read_to_string(&metrics_path).expect("Failed to read metrics/games.json");
        // Simple parsing: look for "pass": N, "fail": N, "total": N
        pass = parse_json_number(&content, "pass").unwrap_or(0);
        fail = parse_json_number(&content, "fail").unwrap_or(0);
        total = parse_json_number(&content, "total").unwrap_or(0);
    }

    if passed {
        pass += 1;
    } else {
        fail += 1;
    }
    total += 1;

    // Write back (simple JSON formatting).
    if let Some(parent) = metrics_path.parent() {
        fs::create_dir_all(parent).ok();
    }
    let content = format!(
        "{{\n  \"pass\": {},\n  \"fail\": {},\n  \"total\": {}\n}}",
        pass, fail, total
    );
    fs::write(&metrics_path, content).expect("Failed to write metrics/games.json");

    println!("Updated metrics for {}: passed={}", game_name, passed);
}

/// Simple JSON number parser (no serde dependency).
fn parse_json_number(content: &str, key: &str) -> Option<u64> {
    let pattern = format!("\"{}\":", key);
    if let Some(pos) = content.find(&pattern) {
        let rest = &content[pos + pattern.len()..];
        // Skip whitespace and parse number
        let digits: String = rest
            .chars()
            .skip_while(|c| c.is_whitespace())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if !digits.is_empty() {
            return digits.parse::<u64>().ok();
        }
    }
    None
}
