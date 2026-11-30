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
pub(crate) struct Scene<'a> {
    pub(crate) board: Board,
    pub(crate) mem: &'a VideoMem,
    pub(crate) ctl: &'a VideoCtl,
    pub(crate) latch: &'a Latch16B,
    pub(crate) rom: &'a GfxRom<'a>,
}

/// Bits de `VideoCtl::layer_mask` (débogueur).
pub const LAYER_BACK: u8 = 1;
pub const LAYER_FRONT: u8 = 2;
pub const LAYER_TEXT: u8 = 4;
pub const LAYER_SPRITES: u8 = 8;

pub(crate) const fn pass(cat: u8, opaque: bool, mark: u8) -> Pass {
    Pass { cat, opaque, mark }
}

/// Passes des plans de tuiles, du fond vers l'avant : (plan 0 avant / 1 fond, passe).
/// spec 02 §Priorités, étapes 1 à 3.
pub(crate) fn tile_passes() -> [(usize, Pass); 6] {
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
            // System 18 : sprites 16B ; ses plans passent par render18.rs.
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
                // System 18 : sprites 16B ; ses plans passent par render18.rs.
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
    pub(crate) fn mix_sprites(&self, canvas: &mut Canvas) {
        let mut sprite_buf = vec![0xFFFFu16; WIDTH * HEIGHT];
        let draw = match self.board {
            Board::System16A => draw_sprites_16a,
            // System 18 : sprites 16B ; ses plans passent par render18.rs.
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
                    // un pixel du VDP (index >= 0x1000) reste inchangé
                    if canvas.pix[idx] < 0x1000 {
                        canvas.pix[idx] += 2048;
                    }
                } else {
                    canvas.pix[idx] = 0x400 | (pix & 0x3FF);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
