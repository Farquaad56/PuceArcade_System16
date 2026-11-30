//! Valeurs des cartes T917 et T918.
use crate::machine::Machine;
use crate::testutil::synthetic_game_18;
use s16_common::clock::{Board, CLOCK_18};

/// BRA.S *
const LOOP: [u8; 2] = [0x60, 0xFE];

/// Assemble des `MOVE.W #valeur,adresse` suivis de `suite`.
fn program(writes: &[(u32, u16)], tail: &[u8]) -> Vec<u8> {
    let mut code = Vec::new();
    for &(address, value) in writes {
        code.extend_from_slice(&[0x33, 0xFC]);
        code.extend_from_slice(&value.to_be_bytes());
        code.extend_from_slice(&address.to_be_bytes());
    }
    code.extend_from_slice(tail);
    code
}

/// Registres du 315-5195 en 0xFE0000 (octet impair) : place les régions utiles.
/// Chaque région `i` a sa taille au registre 0x10 + 2i et sa base au registre 0x11 + 2i.
fn map_regions() -> Vec<(u32, u16)> {
    let register = |r: u32, v: u16| (0x00FE_0000 + r * 2, v);
    // VDP en 0xC00000, RAM de travail en 0xFF0000, E/S en 0xE00000
    [(1, 0xC0), (3, 0xFF), (7, 0xE0)]
        .iter()
        .flat_map(|&(i, base)| [register(0x10 + 2 * i, 0), register(0x11 + 2 * i, base)])
        .collect()
}

fn run(code: &[u8], frames: u32) -> Machine {
    let mut m = Machine::new(synthetic_game_18(code));
    for _ in 0..frames {
        m.run_frame();
    }
    m
}

#[test]
fn a_system18_machine_runs() {
    let mut m = run(&LOOP, 10);
    assert_eq!(m.board(), Board::System18);
    assert_eq!(m.frame_count(), 10);
    let samples = m.take_audio().len();
    assert!((9_000..=9_800).contains(&samples), "{samples} échantillons");
    assert_eq!(m.hw18().unwrap().next_line, m.now / CLOCK_18.line + 1);
}

#[test]
fn the_68000_writes_work_ram_through_the_mapper() {
    let mut writes = map_regions();
    writes.push((0x00FF_0000, 0x1234));
    let m = run(&program(&writes, &LOOP), 2);
    assert_eq!(m.hw.workram()[0], 0x1234);
}

#[test]
fn vblank_interrupts_once_per_frame() {
    let mut game = synthetic_game_18(&program(
        &map_regions(),
        // MOVE #$2000,SR ; BRA.S *
        &[0x46, 0xFC, 0x20, 0x00, 0x60, 0xFE],
    ));
    // autovecteur 4 -> 0x800 : ADDQ.W #1,$FF0000 ; RTE
    game.maincpu[0x70..0x74].copy_from_slice(&0x800u32.to_be_bytes());
    game.maincpu[0x800..0x808].copy_from_slice(&[0x52, 0x79, 0x00, 0xFF, 0x00, 0x00, 0x4E, 0x73]);
    let mut m = Machine::new(game);
    for _ in 0..10 {
        m.run_frame();
    }
    let count = m.hw.workram()[0];
    assert!((9..=11).contains(&count), "{count} interruptions");
}

/// Écritures qui allument l'affichage et le VDP, et remplissent la première couleur du VDP.
fn video_on() -> Vec<(u32, u16)> {
    let mut writes = map_regions();
    // 315-5296 : registre 0x0F direction, 0x0E CNT (affichage et VDP)
    writes.push((0x00E0_001C, 0x0006));
    // VDP : mode 5, affichage, 40 colonnes, auto-incrément 2, couleur de fond 1
    for command in [0x8004u16, 0x8144, 0x8C81, 0x8F02] {
        writes.push((0x00C0_0004, command));
    }
    // plan A en 0xC000 (nul : tuile 0 partout) ; la tuile 0 est pleine de la couleur 1
    writes.push((0x00C0_0004, 0x8230));
    writes.push((0x00C0_0004, 0x4000));
    writes.push((0x00C0_0004, 0x0000));
    writes.extend([(0x00C0_0000, 0x1111u16); 16]);
    // CRAM à partir de l'adresse 2 (couleur 1) : blanc
    writes.push((0x00C0_0004, 0xC002));
    writes.push((0x00C0_0004, 0x0000));
    writes.push((0x00C0_0000, 0x0EEE));
    writes
}

#[test]
fn the_vdp_reaches_the_picture() {
    let m = run(&program(&video_on(), &LOOP), 3);
    assert!(m.hw18().unwrap().bus.vdp_enabled());
    assert_eq!(m.hw18().unwrap().bus.vdp.cram[1], 0x0EEE);
    assert!(m.framebuffer().pixels.iter().any(|&p| p != 0));
}

/// Instant où le programme atteint sa boucle, après un DMA ou la même suite sans DMA.
fn time_to_loop(dma: bool) -> u64 {
    let mut writes = map_regions();
    let command = |v: u16| (0x00C0_0004, v);
    // DMA activé (registre 1), longueur 0x4000 mots, source 0xFF0000, auto-incrément 2
    let enable = if dma { 0x8154 } else { 0x8144 };
    for v in [
        0x8004, enable, 0x8F02, 0x9300, 0x9440, 0x9500, 0x9680, 0x977F,
    ] {
        writes.push(command(v));
    }
    writes.push(command(0x4000));
    writes.push(command(if dma { 0x0080 } else { 0x0000 }));
    // témoin écrit par l'instruction qui suit la commande
    writes.push((0x00FF_0000, 0xBEEF));
    let mut m = Machine::new(synthetic_game_18(&program(&writes, &LOOP)));
    for _ in 0..1_000 {
        m.step_instruction();
        if m.hw.workram()[0] == 0xBEEF {
            break;
        }
    }
    assert_eq!(m.hw.workram()[0], 0xBEEF);
    m.now
}

#[test]
fn a_dma_stalls_the_68000() {
    let extra = time_to_loop(true) - time_to_loop(false);
    let cycles = extra / CLOCK_18.m68k;
    // 0x8000 octets à 3,5 Mo/s : 9 362 ns, soit 93,6 cycles à 10 MHz
    assert!((93..=95).contains(&cycles), "{cycles} cycles");
}

#[test]
fn two_runs_are_identical() {
    let code = program(&video_on(), &LOOP);
    let (mut a, mut b) = (run(&code, 60), run(&code, 60));
    assert_eq!(a.framebuffer().pixels, b.framebuffer().pixels);
    assert_eq!(a.take_audio(), b.take_audio());
}
