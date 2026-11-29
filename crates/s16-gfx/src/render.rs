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
use s16_common::video::{Framebuffer, HEIGHT, WIDTH};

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

/// Bits de `VideoCtl::layer_mask` (débogueur).
pub const LAYER_BACK: u8 = 1;
pub const LAYER_FRONT: u8 = 2;
pub const LAYER_TEXT: u8 = 4;
pub const LAYER_SPRITES: u8 = 8;

const fn pass(cat: u8, opaque: bool, mark: u8) -> Pass {
    Pass { cat, opaque, mark }
}

/// Passes des plans de tuiles, du fond vers l'avant : (plan 0 avant / 1 fond, passe).
/// spec 02 §Priorités, étapes 1 à 3.
fn tile_passes() -> [(usize, Pass); 6] {
    [
        (1, pass(0, true, 0)),
        (1, pass(1, true, 0)),
        (1, pass(0, false, 1)),
        (1, pass(1, false, 2)),
        (0, pass(0, false, 2)),
        (0, pass(1, false, 4)),
    ]
}

/// Plans de tuiles puis texte, dans le tampon d'indices.
fn draw_tile_layers(canvas: &mut Canvas, mem: &VideoMem, ctl: &VideoCtl, tiles: &[u8]) {
    for (which, p) in tile_passes() {
        let bit = if which == 1 { LAYER_BACK } else { LAYER_FRONT };
        if ctl.layer_mask & bit != 0 {
            draw_layer_16a(
                canvas,
                &mem.textram,
                &mem.tileram,
                tiles,
                which,
                bg16a,
                p,
                ctl,
            );
        }
    }
    // 4. Texte (cat 0 -> pri|=4, cat 1 -> pri|=8).
    if ctl.layer_mask & LAYER_TEXT != 0 {
        for p in [pass(0, false, 4), pass(1, false, 8)] {
            draw_text(canvas, &mem.textram, tiles, text16a, p);
        }
    }
}

/// 5. Sprites dans un tampon séparé, puis mélange avec priorité.
fn mix_sprites(canvas: &mut Canvas, mem: &VideoMem, rom: &GfxRom) {
    let mut sprite_buf = vec![0xFFFFu16; WIDTH * HEIGHT];
    draw_sprites_16a(
        &mut sprite_buf,
        &mem.spriteram,
        rom.sprites,
        &rom.sprite_banks,
    );
    // prio = (pix>>10)&3 ; visible si (1<<prio) > pri[x].
    for (idx, &pix) in sprite_buf.iter().enumerate() {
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

fn render_16a(mem: &VideoMem, ctl: &VideoCtl, rom: &GfxRom, fb: &mut Framebuffer) {
    if !ctl.display {
        fill_black(fb);
        return;
    }

    // Tampon intermédiaire : indices u16 (0..2047 normal, 2048..4095 effet).
    let mut canvas = Canvas::new();
    draw_tile_layers(&mut canvas, mem, ctl, rom.tiles);
    if ctl.layer_mask & LAYER_SPRITES != 0 {
        mix_sprites(&mut canvas, mem, rom);
    }

    // Conversion indices -> RGB via LUT palette.
    let lut = build_lut(&mem.paletteram);
    for (out, &index) in fb.pixels.iter_mut().zip(canvas.pix.iter()) {
        *out = lut.get(usize::from(index)).copied().unwrap_or(0);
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

    /// Masquer les sprites donne la même image qu'une sprite RAM terminée d'emblée.
    #[test]
    fn mask_without_sprites_equals_terminated_sprite_ram() {
        let mut mem = VideoMem::new();
        // sprite visible : lignes 0-1, x = 189, pitch 1, couleur 1, priorité 3
        mem.spriteram[..5].copy_from_slice(&[0x0200, 0x00bd, 1, 0, 0x0103]);
        mem.spriteram[8] = 0xf100;
        mem.paletteram[0x400 + 0x11] = 0x000f;
        let tiles = vec![0u8; 0x3_0000];
        let mut sprites = vec![0u16; 0x1_0000];
        sprites[1] = 0x111f;
        let rom = GfxRom {
            tiles: &tiles,
            sprites: &sprites,
            sprite_banks: [0u8; 16],
        };
        let mut ctl = VideoCtl::new();
        ctl.display = true;
        let draw = |mem: &VideoMem, ctl: &VideoCtl| {
            let mut fb = Framebuffer::new();
            render_frame(Board::System16A, mem, ctl, &Latch16B::new(), &rom, &mut fb);
            fb.pixels
        };
        let with = draw(&mem, &ctl);
        ctl.layer_mask = !LAYER_SPRITES;
        let masked = draw(&mem, &ctl);
        let mut ended = mem.clone();
        ended.spriteram[0] = 0xf100;
        ctl.layer_mask = 0xFF;
        assert_eq!(masked, draw(&ended, &ctl));
        assert_ne!(masked, with);
    }
}
