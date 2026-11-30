//! Test utilities: synthetic game construction for s16-core tests.

use s16_cart::romset::find_set;
use s16_common::Dips;

/// Jeu synthétique System 16B (carte 171-5358) : mêmes vecteurs et programme en 0x400,
/// ROM son de 0x50000 octets qui s'arrête sur HALT. Au reset du mapper, seule la ROM est
/// visible : le programme doit placer les autres régions (registres en 0xFE0020).
pub fn synthetic_game_16b(program: &[u8]) -> s16_cart::game::Game {
    let mut game = synthetic_game(program);
    game.set = find_set("shinobi5").expect("shinobi5 romset definition");
    // pile en haut de la RAM de travail placée en 0xFF0000
    game.maincpu[..4].copy_from_slice(&[0x00, 0xFF, 0x3F, 0x00]);
    game.tiles = vec![0u8; 0x3_0000];
    game.sprites = vec![0xFFFF; 0x1_0000];
    game.soundcpu = vec![0u8; 0x5_0000];
    game.soundcpu[0] = 0x76;
    game
}

/// Jeu synthétique System 18 : ROM de 512 Ko, programme en 0x400, pile en RAM de travail
/// placée en 0xFF0000 par le programme, ROM son qui s'arrête sur HALT.
pub fn synthetic_game_18(program: &[u8]) -> s16_cart::game::Game {
    let mut game = synthetic_game(program);
    game.set = find_set("shdancer").expect("shdancer romset definition");
    game.maincpu.resize(0x8_0000, 0xFF);
    game.maincpu[..4].copy_from_slice(&[0x00, 0xFF, 0x3F, 0x00]);
    game.tiles = vec![0u8; 0x3_0000];
    game.sprites = vec![0xFFFF; 0x1_0000];
    game.soundcpu = vec![0xFFu8; 0x20_0000];
    game.soundcpu[0] = 0x76;
    game
}

/// Build a synthetic System 16A game with the given program bytes at address 0x400.
/// The maincpu ROM is 256 KiB (Shinobi size) with reset vectors set up:
/// - SSP = 0x00C73F00 written at offset 0
/// - PC = 0x00000400 written at offset 4
pub fn synthetic_game(program: &[u8]) -> s16_cart::game::Game {
    let set = find_set("shinobi").expect("shinobi romset definition");

    // maincpu ROM: 256 KiB, zeroed except for vectors and program.
    let mut maincpu = vec![0xFFu8; 0x40000];
    // SSP vector at offset 0 (big-endian u32)
    maincpu[0] = 0x00;
    maincpu[1] = 0xC7;
    maincpu[2] = 0x3F;
    maincpu[3] = 0x00;
    // PC vector at offset 4 (big-endian u32) -> program starts at 0x400
    maincpu[4] = 0x00;
    maincpu[5] = 0x00;
    maincpu[6] = 0x04;
    maincpu[7] = 0x00;
    // Copy program at 0x400
    let prog_start = 0x400;
    maincpu[prog_start..prog_start + program.len()].copy_from_slice(program);

    // Minimal tile/sprite ROMs (empty but non-zero size)
    let tiles = vec![0xFFu8; 0x1000];
    let sprites: Vec<u16> = vec![0xFFFF; 0x400];

    // Sound CPU ROM with HALT at address 0
    let mut soundcpu = vec![0u8; 0x2000];
    soundcpu[0] = 0x76; // Z80 HALT

    // uPD7751 program and data (empty for tests)
    let upd7751 = Vec::new();
    let upd7751data = Vec::new();

    s16_cart::game::Game {
        set,
        maincpu,
        tiles,
        sprites,
        soundcpu,
        upd7751,
        upd7751data,
        key: Vec::new(),
        mcu: Vec::new(),
        dips: Dips {
            dsw1: 0xFF,
            dsw2: 0xFC,
        },
    }
}
