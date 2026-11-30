//! Écrit le son d'une partie dans un WAV 16 bits mono 62500 Hz (pièce puis START).
//! `cargo run --release -p s16-core --example dump_audio -- [jeu] [trames] [sortie.wav]`

#[path = "../tests/common/script.rs"]
mod script;

use s16_core::machine::Machine;
use s16_core::{load_game, Config};
use std::io::Write;

fn wav(samples: &[i16], rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    for value in [16u32, 0x0001_0001, rate, rate * 2, 0x0010_0002] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = args.next().unwrap_or_else(|| "shinobi".into());
    let frames: u64 = args.next().map_or(Ok(1800), |v| v.parse())?;
    let path = args.next().unwrap_or_else(|| "target/audio.wav".into());

    let config = Config::load(std::path::Path::new("s16.toml"))?;
    let set = s16_cart::romset::find_set(&game).ok_or_else(|| format!("jeu inconnu : {game}"))?;
    let mut machine = Machine::new(load_game(&config, &game)?);
    let mut samples = Vec::new();
    for frame in 0..frames {
        // S16_NO_COIN : mode d'attraction seul, pour comparer au son de MAME
        let at = if std::env::var_os("S16_NO_COIN").is_some() {
            0
        } else {
            frame
        };
        machine.set_inputs(script::inputs_at(at));
        machine.run_frame();
        samples.extend(
            machine
                .take_audio()
                .iter()
                .map(|s| (s[0].clamp(-1.0, 1.0) * 32767.0) as i16),
        );
    }
    std::fs::File::create(&path)?.write_all(&wav(&samples, set.board.audio_hz()))?;
    println!("{path} : {} échantillons", samples.len());
    Ok(())
}
