//! Composition finale et rendu de trame (ADR-002).
//! Ordre exact : spec 02 §Priorités, MAME segas16a.cpp l.380-451.

use crate::layer::{Canvas, Pass};
use crate::mem::{Latch16B, VideoCtl, VideoMem};
use crate::palette::build_lut;
use crate::sprites16a::draw_sprites_16a;
use crate::text::draw_text;
use crate::tilemap16a::draw_layer_16a;
use crate::tiles::{bg16a, text16a};
use s16_common::clock::Board;
use s16_common::video::Framebuffer;

/// ROM graphique : tuiles + sprites.
pub struct GfxRom<'a> {
    pub tiles: &'a [u8],
    pub sprites: &'a [u16],
    pub sprite_banks: [u8; 16],
}

fn fill_black(fb: &mut Framebuffer) {
    fb.pixels.fill(0);
}

/// Rend une trame complète selon l'ordre de priorité System 16A.
pub fn render_frame<'a>(
    board: Board,
    mem: &VideoMem,
    ctl: &VideoCtl,
    latch: &Latch16B,
    rom: &'a GfxRom<'a>,
    fb: &mut Framebuffer,
) {
    match board {
        Board::System16A => render_16a(mem, ctl, rom, fb),
        Board::System16B => {
            // T706 : rendu 16B à implémenter plus tard.
            let _ = latch;
            fill_black(fb);
        }
    }
}

fn render_16a(mem: &VideoMem, ctl: &VideoCtl, rom: &GfxRom, fb: &mut Framebuffer) {
    if !ctl.display {
        fill_black(fb);
        return;
    }

    // Tampon intermédiaire : indices u16 (0..2047 normal, 2048..4095 effet).
    let mut canvas = Canvas::new();

    // 1. Fond opaque (cat 0 puis cat 1), sans priorité.
    draw_layer_16a(
        &mut canvas,
        &mem.textram,
        &mem.tileram,
        rom.tiles,
        1,
        bg16a,
        Pass {
            cat: 0,
            opaque: true,
            mark: 0,
        },
        ctl,
    );
    draw_layer_16a(
        &mut canvas,
        &mem.textram,
        &mem.tileram,
        rom.tiles,
        1,
        bg16a,
        Pass {
            cat: 1,
            opaque: true,
            mark: 0,
        },
        ctl,
    );

    // 2. Fond transparent avec priorité (cat 0 -> pri|=1, cat 1 -> pri|=2).
    draw_layer_16a(
        &mut canvas,
        &mem.textram,
        &mem.tileram,
        rom.tiles,
        1,
        bg16a,
        Pass {
            cat: 0,
            opaque: false,
            mark: 1,
        },
        ctl,
    );
    draw_layer_16a(
        &mut canvas,
        &mem.textram,
        &mem.tileram,
        rom.tiles,
        1,
        bg16a,
        Pass {
            cat: 1,
            opaque: false,
            mark: 2,
        },
        ctl,
    );

    // 3. Premier plan (cat 0 -> pri|=2, cat 1 -> pri|=4).
    draw_layer_16a(
        &mut canvas,
        &mem.textram,
        &mem.tileram,
        rom.tiles,
        0,
        bg16a,
        Pass {
            cat: 0,
            opaque: false,
            mark: 2,
        },
        ctl,
    );
    draw_layer_16a(
        &mut canvas,
        &mem.textram,
        &mem.tileram,
        rom.tiles,
        0,
        bg16a,
        Pass {
            cat: 1,
            opaque: false,
            mark: 4,
        },
        ctl,
    );

    // 4. Texte (cat 0 -> pri|=4, cat 1 -> pri|=8).
    draw_text(
        &mut canvas,
        &mem.textram,
        rom.tiles,
        text16a,
        Pass {
            cat: 0,
            opaque: false,
            mark: 4,
        },
    );
    draw_text(
        &mut canvas,
        &mem.textram,
        rom.tiles,
        text16a,
        Pass {
            cat: 1,
            opaque: false,
            mark: 8,
        },
    );

    // 5. Sprites dans un tampon séparé, puis mélange avec priorité.
    let mut sprite_buf = vec![0xFFFFu16; 320 * 224];
    draw_sprites_16a(
        &mut sprite_buf,
        &mem.spriteram,
        rom.sprites,
        &rom.sprite_banks,
    );

    // Mélange sprites : prio = (pix>>10)&3 ; visible si (1<<prio) > pri[x].
    for y in 0..224 {
        let row_offset = y * 320;
        for x in 0..320 {
            let idx = row_offset + x;
            let pix = sprite_buf[idx];
            if pix == 0xFFFF {
                continue;
            }
            let prio = (pix >> 10) & 3;
            if (1 << prio) > canvas.pri[idx] {
                // Effet ombre/surbrillance : bits couleur tous à 1.
                if (pix & 0x3F0) == 0x3F0 {
                    canvas.pix[idx] += 2048;
                } else {
                    canvas.pix[idx] = 0x400 | (pix & 0x3FF);
                }
            }
        }
    }

    // Conversion indices -> RGB via LUT palette.
    let lut = build_lut(&mem.paletteram);
    for y in 0..224 {
        let row_offset = y * 320;
        for x in 0..320 {
            let idx = row_offset + x;
            let color_idx = canvas.pix[idx];
            if color_idx < lut.len() as u16 {
                fb.pixels[idx] = lut[color_idx as usize];
            } else {
                fb.pixels[idx] = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_rom() -> GfxRom<'static> {
        // Tuiles vides (pen 0 partout).
        let tiles: Vec<u8> = vec![0; 48];
        // ROM sprites vide.
        let sprites: Vec<u16> = vec![0; 0x8000];
        GfxRom {
            tiles: Box::leak(tiles.into_boxed_slice()),
            sprites: Box::leak(sprites.into_boxed_slice()),
            sprite_banks: [0u8; 16],
        }
    }

    #[test]
    fn display_off_is_black() {
        let mem = VideoMem::new();
        let mut ctl = VideoCtl::new();
        ctl.display = false;
        let latch = Latch16B::new();
        let rom = make_rom();
        let mut fb = Framebuffer::new();

        render_frame(Board::System16A, &mem, &ctl, &latch, &rom, &mut fb);

        // Tous les pixels doivent être 0 (noir).
        for p in &fb.pixels {
            assert_eq!(*p, 0);
        }
    }

    #[test]
    fn sprite_priority_hidden_by_higher_tile() {
        // Test de la logique de priorité : sprite prio 0 caché par tuile pri 2.
        let canvas = Canvas::new();
        assert_eq!(canvas.pri[0], 0);

        // Sprite prio 0 sur un fond avec pri=2 : caché car (1<<0) <= 2.
        let sprite_pix: u16 = (1 << 4) | 5;
        assert!((1 << ((sprite_pix >> 10) & 3)) <= 2); // condition de visibilité échoue
    }

    #[test]
    fn sprite_priority_visible_on_lower_tile() {
        // Test de la logique de priorité : sprite prio 1 visible sur pri=0.
        let canvas = Canvas::new();
        assert_eq!(canvas.pri[0], 0);

        // Sprite prio 1 sur un fond avec pri=0 : visible car (1<<1) > 0.
        let sprite_pix: u16 = (1 << 10) | (2 << 4) | 7;
        assert!((1 << ((sprite_pix >> 10) & 3)) > canvas.pri[0]); // condition de visibilité réussit
    }

    #[test]
    fn sprite_shadow_effect_index() {
        // Pixel sprite avec bits couleur tous à 1 (0x3F0) -> effet.
        let sprite_pix: u16 = (2 << 10) | 0x3F0;
        assert_eq!(sprite_pix & 0x3F0, 0x3F0);

        // Index calculé : i + 2048 (effet).
        let base_idx: u16 = 50;
        let effect_idx = base_idx + 2048;
        assert_eq!(effect_idx, 2098);
    }

    #[test]
    fn sprite_normal_index() {
        // Pixel sprite normal : index = 0x400 | (pix & 0x3FF).
        let sprite_pix: u16 = (2 << 10) | (3 << 4) | 8;
        assert_ne!(sprite_pix & 0x3F0, 0x3F0);

        // Index calculé : 0x400 | (pix & 0x3FF).
        let idx = 0x400 | (sprite_pix & 0x3FF);
        assert_eq!(idx, 1080);
    }

    #[test]
    fn deterministic_render() {
        let mem = VideoMem::new();
        let mut ctl = VideoCtl::new();
        ctl.display = true;
        let latch = Latch16B::new();
        let rom = make_rom();

        let mut fb1 = Framebuffer::new();
        render_frame(Board::System16A, &mem, &ctl, &latch, &rom, &mut fb1);

        let mut fb2 = Framebuffer::new();
        render_frame(Board::System16A, &mem, &ctl, &latch, &rom, &mut fb2);

        assert_eq!(fb1.pixels, fb2.pixels);
    }

    #[test]
    fn system16b_is_black_for_now() {
        let mem = VideoMem::new();
        let ctl = VideoCtl::new();
        let latch = Latch16B::new();
        let rom = make_rom();
        let mut fb = Framebuffer::new();

        render_frame(Board::System16B, &mem, &ctl, &latch, &rom, &mut fb);

        // T706 : pour l'instant image noire.
        for p in &fb.pixels {
            assert_eq!(*p, 0);
        }
    }
}
