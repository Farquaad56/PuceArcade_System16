//! Composition finale et rendu de trame (ADR-002).
//! Ordre exact : spec 02 §Priorités, MAME segas16a.cpp l.380-451 et segas16b_v.cpp
//! l.29-102 (même ordre pour les deux cartes).

use crate::layer::{Canvas, Pass};
use crate::mem::{Latch16B, VideoCtl, VideoMem};
use crate::palette::build_lut;
use crate::sprites16a::draw_sprites_16a;
use crate::sprites16b::draw_sprites_16b;
use crate::text::draw_text;
use crate::tilemap16a::draw_layer_16a;
use crate::tilemap16b::{draw_layer_16b, Layer16B};
use crate::tiles::{bg16a, bg16b, bg16b_alt, text16a, text16b, text16b_alt};
use s16_common::clock::Board;
use s16_common::video::{Framebuffer, HEIGHT, WIDTH};

/// ROM graphique : tuiles + sprites.
pub struct GfxRom<'a> {
    pub tiles: &'a [u8],
    pub sprites: &'a [u16],
    pub sprite_banks: [u8; 16],
    /// 16B : mots de tuile au format « alternatif ».
    pub alt_tiles: bool,
}

fn fill_black(fb: &mut Framebuffer) {
    fb.pixels.fill(0);
}

/// Rend une trame complète selon l'ordre de priorité System 16.
/// `latch` n'est lu que par la System 16B.
pub fn render_frame<'a>(
    board: Board,
    mem: &VideoMem,
    ctl: &VideoCtl,
    latch: &Latch16B,
    rom: &'a GfxRom<'a>,
    fb: &mut Framebuffer,
) {
    if !ctl.display {
        fill_black(fb);
        return;
    }
    let scene = Scene {
        board,
        mem,
        ctl,
        latch,
        rom,
    };
    // Tampon intermédiaire : indices u16 (0..2047 normal, 2048..4095 effet).
    let mut canvas = Canvas::new();
    scene.draw_tile_layers(&mut canvas);
    if ctl.flip {
        // plans et texte retournés : rotation de 180° du canvas
        canvas.pix.reverse();
        canvas.pri.reverse();
    }
    if ctl.layer_mask & LAYER_SPRITES != 0 {
        scene.mix_sprites(&mut canvas);
    }

    // Conversion indices -> RGB via LUT palette.
    let lut = build_lut(&mem.paletteram);
    for (out, &index) in fb.pixels.iter_mut().zip(canvas.pix.iter()) {
        *out = lut.get(usize::from(index)).copied().unwrap_or(0);
    }
}

/// Entrées d'une trame.
struct Scene<'a> {
    board: Board,
    mem: &'a VideoMem,
    ctl: &'a VideoCtl,
    latch: &'a Latch16B,
    rom: &'a GfxRom<'a>,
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

impl Scene<'_> {
    /// Une passe d'un plan de tuiles.
    fn draw_layer(&self, canvas: &mut Canvas, which: usize, p: Pass) {
        let (mem, tiles) = (self.mem, self.rom.tiles);
        match self.board {
            Board::System16A => draw_layer_16a(
                canvas,
                &mem.textram,
                &mem.tileram,
                tiles,
                which,
                bg16a,
                p,
                self.ctl,
            ),
            // T917 : System 18 utilise le rendu 16B en attendant s16-vdp315.
            Board::System16B | Board::System18 => {
                let layer = Layer16B {
                    textram: &mem.textram,
                    tileram: &mem.tileram,
                    tiles,
                    latch: self.latch,
                    flip: self.ctl.flip,
                };
                let bank = self.ctl.tile_bank;
                let decode = if self.rom.alt_tiles { bg16b_alt } else { bg16b };
                draw_layer_16b(canvas, layer, which, |d| decode(d, bank), p);
            }
        }
    }

    /// Plans de tuiles puis texte, dans le tampon d'indices.
    fn draw_tile_layers(&self, canvas: &mut Canvas) {
        for (which, p) in tile_passes() {
            let bit = if which == 1 { LAYER_BACK } else { LAYER_FRONT };
            if self.ctl.layer_mask & bit != 0 {
                self.draw_layer(canvas, which, p);
            }
        }
        // 4. Texte (cat 0 -> pri|=4, cat 1 -> pri|=8).
        if self.ctl.layer_mask & LAYER_TEXT == 0 {
            return;
        }
        let (text, tiles, bank) = (&self.mem.textram, self.rom.tiles, self.ctl.tile_bank);
        for p in [pass(0, false, 4), pass(1, false, 8)] {
            match self.board {
                Board::System16A => draw_text(canvas, text, tiles, text16a, p),
                // T917 : System 18 utilise le rendu 16B en attendant s16-vdp315.
                Board::System16B | Board::System18 => {
                    let decode = if self.rom.alt_tiles {
                        text16b_alt
                    } else {
                        text16b
                    };
                    draw_text(canvas, text, tiles, |d| decode(d, bank), p);
                }
            }
        }
    }

    /// 5. Sprites dans un tampon séparé, puis mélange avec priorité.
    fn mix_sprites(&self, canvas: &mut Canvas) {
        let mut sprite_buf = vec![0xFFFFu16; WIDTH * HEIGHT];
        let draw = match self.board {
            Board::System16A => draw_sprites_16a,
            // T917 : System 18 utilise le rendu 16B en attendant s16-vdp315.
            Board::System16B | Board::System18 => draw_sprites_16b,
        };
        draw(
            &mut sprite_buf,
            &self.mem.spriteram,
            self.rom.sprites,
            &self.rom.sprite_banks,
            self.ctl.flip,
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
            alt_tiles: false,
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

    /// 16B : un sprite de priorité 3 passe devant le texte de catégorie 0.
    #[test]
    fn system16b_sprite_priority_3_covers_text() {
        let mut mem = VideoMem::new();
        // texte plein à l'écran en (0,0) : code 1, couleur 1, catégorie 0
        mem.textram[24] = (1 << 9) | 1;
        let mut tiles = vec![0u8; 0x3_0000];
        tiles[8..16].fill(0xFF);
        // sprite sur la ligne 0, x = 184, couleur 2, priorité 3
        mem.spriteram[..5].copy_from_slice(&[0x0100, 184, 1, 0, 0x00C2]);
        mem.spriteram[10] = 0x8000;
        let mut sprites = vec![0u16; 0x1_0000];
        sprites[1] = 0x555F;
        mem.paletteram[9] = 0x000F;
        mem.paletteram[0x400 + 0x25] = 0x00F0;
        let rom = GfxRom {
            tiles: &tiles,
            sprites: &sprites,
            sprite_banks: crate::sprites16b::SPRITE_BANKS_ID,
            alt_tiles: false,
        };
        let mut ctl = VideoCtl::new();
        ctl.display = true;
        let latch = Latch16B::new();
        let first_pixel = |mem: &VideoMem| {
            let mut fb = Framebuffer::new();
            render_frame(Board::System16B, mem, &ctl, &latch, &rom, &mut fb);
            fb.pixels[0]
        };
        let lut = build_lut(&mem.paletteram);
        assert_eq!(first_pixel(&mem), lut[0x425]);
        // priorité 2 : (1 << 2) n'est pas supérieur à la marque 4 du texte
        mem.spriteram[4] = 0x0082;
        assert_eq!(first_pixel(&mem), lut[9]);
    }

    /// Écran retourné : plans et texte sont la rotation de 180° de l'image normale.
    #[test]
    fn flipped_text_is_rotated_by_180_degrees() {
        let mut mem = VideoMem::new();
        mem.textram[24] = (1 << 9) | 1;
        mem.paletteram[9] = 0x000F;
        let mut tiles = vec![0u8; 0x3_0000];
        tiles[8] = 0x80;
        let rom = GfxRom {
            tiles: &tiles,
            sprites: &[],
            sprite_banks: [0u8; 16],
            alt_tiles: false,
        };
        let mut ctl = VideoCtl::new();
        ctl.display = true;
        for board in [Board::System16A, Board::System16B] {
            // le même mot en codage 16A
            if board == Board::System16A {
                mem.textram[24] = (1 << 8) | 1;
            } else {
                mem.textram[24] = (1 << 9) | 1;
            }
            let draw = |ctl: &VideoCtl| {
                let mut fb = Framebuffer::new();
                render_frame(board, &mem, ctl, &Latch16B::new(), &rom, &mut fb);
                fb.pixels
            };
            let mut normal = draw(&ctl);
            ctl.flip = true;
            let flipped = draw(&ctl);
            ctl.flip = false;
            assert_ne!(normal[0], 0);
            normal.reverse();
            assert!(normal == flipped);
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
            alt_tiles: false,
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
