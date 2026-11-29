//! Événement VBLANK : rendu de la trame puis assertion IRQ4 (autovecteur).
//! spec: docs/spec/00-clock-timing.md §Événements d'une trame

use s16_common::clock::Board;
use s16_common::video::Framebuffer;
use s16_gfx::mem::{Latch16B, VideoCtl, VideoMem};
use s16_gfx::render::{render_frame, GfxRom};

/// Entrées du rendu d'une trame.
pub struct Scene<'a> {
    pub board: Board,
    pub video: &'a VideoMem,
    pub ctl: &'a VideoCtl,
    pub latch: Latch16B,
    pub tiles: &'a [u8],
    pub sprites: &'a [u16],
    pub sprite_banks: [u8; 16],
    pub alt_tiles: bool,
}

/// Exécute l'événement VBLANK : rendu puis IRQ4.
/// Appelé une fois par trame quand now >= frame_start + vblank_offset.
pub fn vblank_event(fb: &mut Framebuffer, scene: &Scene, irq4: &mut bool) {
    // Ordre de MAME (screen_update) : rendu AVANT IRQ.
    let rom = GfxRom {
        tiles: scene.tiles,
        sprites: scene.sprites,
        sprite_banks: scene.sprite_banks,
        alt_tiles: scene.alt_tiles,
    };
    render_frame(scene.board, scene.video, scene.ctl, &scene.latch, &rom, fb);

    // IRQ4 autovecteur : maintenue jusqu'à l'acquittement.
    *irq4 = true;
}

#[cfg(test)]
mod tests {
    use crate::machine::Machine;
    use s16_cart::romset::find_set;
    use s16_common::Dips;

    /// Build a game with custom vector table and program segments.
    fn build_game(segments: &[(u32, &[u8])]) -> s16_cart::game::Game {
        let set = find_set("shinobi").expect("shinobi romset definition");
        let mut maincpu = vec![0xFFu8; 0x40000];

        for (addr, data) in segments {
            let start = *addr as usize;
            maincpu[start..start + data.len()].copy_from_slice(data);
        }

        // Minimal tile/sprite ROMs
        let tiles = vec![0xFFu8; 0x1000];
        let sprites: Vec<u16> = vec![0xFFFF; 0x400];

        // Sound CPU ROM with HALT at address 0
        let mut soundcpu = vec![0u8; 0x2000];
        soundcpu[0] = 0x76; // Z80 HALT

        s16_cart::game::Game {
            set,
            maincpu,
            tiles,
            sprites,
            soundcpu,
            upd7751: Vec::new(),
            upd7751data: Vec::new(),
            mcu: Vec::new(),
            key: Vec::new(),
            dips: Dips {
                dsw1: 0xFF,
                dsw2: 0xFC,
            },
        }
    }

    /// Un sprite de la banque 1 doit être lu dans la banque 1 de la ROM.
    #[test]
    fn sprites_use_their_rom_bank() {
        let mut video = s16_gfx::mem::VideoMem::new();
        // lignes 0-1, x = 189 (écran 0), pitch 1, adresse 0, couleur 1, banque 1, priorité 3
        video.spriteram[..5].copy_from_slice(&[0x0200, 0x00bd, 1, 0, 0x0113]);
        video.spriteram[8] = 0xf100;
        video.paletteram[0x400 + 0x11] = 0x000f; // rouge
        let mut ctl = s16_gfx::mem::VideoCtl::new();
        ctl.display = true;
        let mut sprites = vec![0u16; 0x1_0000];
        sprites[0x8001] = 0x111f;
        let mut fb = s16_common::video::Framebuffer::new();
        let mut irq4 = false;
        let tiles = vec![0u8; 0x3_0000];
        let scene = super::Scene {
            board: s16_common::clock::Board::System16A,
            video: &video,
            ctl: &ctl,
            latch: s16_gfx::mem::Latch16B::new(),
            tiles: &tiles,
            sprites: &sprites,
            sprite_banks: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            alt_tiles: false,
        };
        super::vblank_event(&mut fb, &scene, &mut irq4);
        assert_eq!(fb.pixels[320], 0x00f7_0000);
        assert!(irq4);
    }

    /// Programme avec vecteur autovecteur 4 en 0x70 -> routine ADDQ.W #1,$C70000 + RTE.
    /// Après 10 trames, workram[0] == 10 (±1).
    #[test]
    fn irq_vblank_counter() {
        // Vecteurs : SSP=0x00C73F00, PC=0x400, autovecteur 4 en 0x70 -> 0x500.
        let segments: Vec<(u32, &[u8])> = vec![
            (0x000000, &[0x00, 0xC7, 0x3F, 0x00]), // SSP vector
            (0x000004, &[0x00, 0x00, 0x04, 0x00]), // PC vector = 0x400
            (0x70, &[0x00, 0x00, 0x05, 0x00]),     // Vector 28 (autovecteur 4) = 0x500
            // At 0x400: MOVE #$2000,SR (enable IRQs), BRA.S *
            (0x400, &[0x46, 0xFC, 0x20, 0x00, 0x60, 0xFE]),
            // At 0x500: ADDQ.W #1,$C70000 then RTE
            (0x500, &[0x52, 0x79, 0x00, 0xC7, 0x00, 0x00, 0x4E, 0x73]),
        ];

        let game = build_game(&segments);
        let mut m = Machine::new(game);

        // Run 10 frames.
        for _ in 0..10 {
            m.run_frame();
        }

        // Counter at workram[0] should be ~10 (one increment per frame).
        let counter = m.hw.workram()[0];
        assert!(
            (9..=11).contains(&counter),
            "IRQ counter should be 10±1 after 10 frames, got {}",
            counter
        );

        // IRQ4 should be cleared (acknowledged via RTE).
        assert!(!m.irq4, "IRQ4 should be cleared after acknowledgment");
    }
}
