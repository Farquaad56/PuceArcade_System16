//! Shinobi (System 16A) integration test: golden MAME comparison and determinism.
//! Requires ROM files and golden captures (not in repo). Run with --include-ignored.

mod common;

use s16_core::machine::Machine;
use s16_core::{load_game, Config};
use s16_testkit::golden::{diff_frame, golden_dir, load_png_rgb, write_diff_ppm};
use std::path::Path;

/// Golden comparison frames: 120 (self-test), 600, 1500, 3000.
const GOLDEN_FRAMES: [u64; 4] = [120, 600, 1500, 3000];

/// Maximum allowed pixel difference ratio (2%).
const MAX_DIFF_RATIO: f64 = 0.02;

#[test]
#[ignore] // Requires ROM files and golden captures
fn shinobi_golden_comparison() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config_path = manifest_dir.join("../../s16.toml");
    let config = Config::load(&config_path).expect("Failed to load s16.toml");
    let game = load_game(&config, "shinobi").expect("Failed to load shinobi game");
    let mut machine = Machine::new(game);

    println!("Running Shinobi for 3000 frames...");

    // Run 3000 frames, comparing at golden points
    for frame in 1..=3000 {
        machine.run_frame();

        // Check for double fault (CPU halted)
        if machine.cpu.is_halted() {
            panic!("Double fault detected at frame {}", frame);
        }

        // Golden comparison at specific frames
        if GOLDEN_FRAMES.contains(&frame) {
            let golden_path = golden_dir("shinobi").join(format!("f{:06}.png", frame));
            println!(
                "Frame {}: comparing against golden {}",
                frame,
                golden_path.display()
            );

            // Write visible frame for inspection (always, success or failure)
            let output_path =
                manifest_dir.join(format!("../../target/frames/shinobi_f{:06}.png", frame));
            common::write_png(machine.framebuffer(), &output_path);

            // Load golden and compare
            let (w, h, golden_pixels) = load_png_rgb(&golden_path).expect("Failed to load golden");
            let diff = diff_frame(machine.framebuffer(), &golden_pixels, w, h)
                .expect("Frame size mismatch with golden");

            if diff.ratio() > MAX_DIFF_RATIO {
                // Write diff image for debugging
                let diff_path =
                    manifest_dir.join(format!("../../target/diff/shinobi_f{:06}.ppm", frame));
                std::fs::create_dir_all(diff_path.parent().unwrap()).unwrap();
                write_diff_ppm(machine.framebuffer(), &golden_pixels, &diff_path)
                    .expect("Failed to write diff PPM");

                panic!(
                    "Frame {} golden comparison failed: {:.4}% pixels differ (max {:.2}%)",
                    frame,
                    diff.ratio() * 100.0,
                    MAX_DIFF_RATIO * 100.0
                );
            } else {
                println!(
                    "Frame {}: OK ({:.4}% pixels differ)",
                    frame,
                    diff.ratio() * 100.0
                );
            }
        }
    }

    println!("All golden comparisons passed!");

    // Update metrics
    common::update_game_metrics("shinobi", true);
}

#[test]
#[ignore] // Requires ROM files
fn shinobi_determinism() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config_path = manifest_dir.join("../../s16.toml");
    let config = Config::load(&config_path).expect("Failed to load s16.toml");

    // Run two fresh machines for 600 frames each
    let game1 = load_game(&config, "shinobi").expect("Failed to load shinobi (run 1)");
    let mut machine1 = Machine::new(game1);

    let game2 = load_game(&config, "shinobi").expect("Failed to load shinobi (run 2)");
    let mut machine2 = Machine::new(game2);

    for _ in 0..600 {
        machine1.run_frame();
        machine2.run_frame();
    }

    // Compare framebuffer CRC32
    let fb1_crc = common::framebuffer_crc(machine1.framebuffer());
    let fb2_crc = common::framebuffer_crc(machine2.framebuffer());
    assert_eq!(
        fb1_crc, fb2_crc,
        "Framebuffer CRC mismatch after 600 frames"
    );

    // Compare CPU state (PC and registers)
    let cpu1_state = machine1.cpu.state();
    let cpu2_state = machine2.cpu.state();
    assert_eq!(
        cpu1_state.pc, cpu2_state.pc,
        "CPU PC mismatch after 600 frames"
    );

    println!("Determinism test passed: identical state after 600 frames");
}

#[test]
#[ignore] // Requires ROM files
fn shinobi_coin_insertion() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config_path = manifest_dir.join("../../s16.toml");
    let config = Config::load(&config_path).expect("Failed to load s16.toml");

    let game = load_game(&config, "shinobi").expect("Failed to load shinobi game");
    let mut machine = Machine::new(game);

    // Run 120 frames in attract mode (no coin)
    for _ in 0..120 {
        machine.run_frame();
    }

    // Capture framebuffer CRC before coin insertion
    let crc_before = common::framebuffer_crc(machine.framebuffer());

    // Insert coin: set service bit0 to 0 for 5 frames, then back to 1
    let inputs = s16_common::input::InputState {
        service: 0xFE, // Coin 1 pressed (bit 0 = 0)
        ..Default::default()
    };
    machine.set_inputs(inputs);

    for _ in 0..5 {
        machine.run_frame();
    }

    // Release coin button
    let inputs = s16_common::input::InputState {
        service: 0xFF,
        ..Default::default()
    };
    machine.set_inputs(inputs);

    // Run a few more frames to see the effect
    for _ in 0..10 {
        machine.run_frame();
    }

    // Capture framebuffer CRC after coin insertion
    let crc_after = common::framebuffer_crc(machine.framebuffer());

    assert_ne!(
        crc_before, crc_after,
        "Image should change after coin insertion"
    );

    println!("Coin insertion test passed: image changed");
}
