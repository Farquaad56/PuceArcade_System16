//! Événement VBLANK : rendu de la trame puis assertion IRQ4 (autovecteur).
//! spec: docs/spec/00-clock-timing.md §Événements d'une trame

use s16_common::clock::Board;
use s16_common::video::Framebuffer;
use s16_gfx::mem::{Latch16B, VideoCtl, VideoMem};
use s16_gfx::render::{render_frame, GfxRom};

/// Exécute l'événement VBLANK : rendu puis IRQ4.
/// Appelé une fois par trame quand now >= frame_start + vblank_offset.
pub fn vblank_event(
    fb: &mut Framebuffer,
    video: &VideoMem,
    ctl: &VideoCtl,
    tiles: &[u8],
    sprites: &[u16],
    irq4: &mut bool,
) {
    // Ordre de MAME (segas16a.cpp screen_update_system16a) : rendu AVANT IRQ.
    let rom = GfxRom {
        tiles,
        sprites,
        sprite_banks: [0u8; 16], // identité en 16A
    };
    render_frame(Board::System16A, video, ctl, &Latch16B::new(), &rom, fb);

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
            dips: Dips {
                dsw1: 0xFF,
                dsw2: 0xFC,
            },
        }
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
        let counter = m.bus.workram[0];
        assert!(
            (9..=11).contains(&counter),
            "IRQ counter should be 10±1 after 10 frames, got {}",
            counter
        );

        // IRQ4 should be cleared (acknowledged via RTE).
        assert!(!m.irq4, "IRQ4 should be cleared after acknowledgment");
    }
}
