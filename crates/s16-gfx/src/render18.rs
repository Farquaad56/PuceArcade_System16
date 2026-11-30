//! Rendu System 18 : plans et sprites 16B, 8 banques de tuiles, image du VDP mêlée.
//! spec: docs/spec/06-system18.md §Mélange avec le VDP, MAME segas18_v.cpp `screen_update`.

use crate::layer::{Canvas, Pass};
use crate::mem::{Latch16B, VideoCtl, VideoMem};
use crate::palette::build_lut;
use crate::render::{
    pass, tile_passes, GfxRom, Scene, LAYER_BACK, LAYER_FRONT, LAYER_SPRITES, LAYER_TEXT,
};
use crate::text::draw_text;
use crate::tilemap16b::{draw_layer_16b, Layer16B};
use crate::tiles::{bg18, text18};
use s16_common::clock::Board;
use s16_common::video::{Framebuffer, HEIGHT, WIDTH};

/// Premier index des couleurs du VDP, après les tables de la palette.
const VDP_BASE: u16 = 0x1000;

/// Ce que la System 18 ajoute à la System 16B.
pub struct Layer18<'a> {
    pub tile_bank: [u8; 8],
    /// Image du VDP, 320 x 224 : 0 = transparent, sinon couleur 1..63.
    pub vdp_lines: &'a [u8],
    /// Couleurs du VDP en 0x00RRGGBB.
    pub vdp_colors: [u32; 64],
    pub vdp_enable: bool,
    /// Registre de mélange : bits 1-2 = couche, bit 0 = le VDP cache des sprites.
    pub vdp_mixing: u8,
}

impl Layer18<'_> {
    /// Pose le VDP s'il vient après la couche `slot`. Il n'est pas retourné : comme le tampon
    /// l'est ensuite, on écrit à l'index miroir.
    fn draw_vdp(&self, canvas: &mut Canvas, slot: u8, flip: bool) {
        let layer = (self.vdp_mixing >> 1) & 3;
        if !self.vdp_enable || layer != slot {
            return;
        }
        let mark = if self.vdp_mixing & 1 != 0 {
            1 << layer
        } else {
            0
        };
        let pixels = self.vdp_lines.iter().take(WIDTH * HEIGHT);
        for (i, &colour) in pixels.enumerate() {
            if colour == 0 {
                continue;
            }
            let at = if flip { WIDTH * HEIGHT - 1 - i } else { i };
            canvas.pix[at] = VDP_BASE + u16::from(colour & 0x3F);
            canvas.pri[at] |= mark;
        }
    }
}

/// Plans et texte, le VDP intercalé après la couche demandée.
fn draw_tiles(scene: &Scene, extra: &Layer18, canvas: &mut Canvas) {
    let layer = Layer16B {
        textram: &scene.mem.textram,
        tileram: &scene.mem.tileram,
        tiles: scene.rom.tiles,
        latch: scene.latch,
        flip: scene.ctl.flip,
    };
    let banks = extra.tile_bank;
    // fond opaque (2 passes), fond transparent (2), premier plan (2)
    for (slot, passes) in tile_passes().chunks(2).enumerate() {
        for (which, p) in passes {
            let bit = if *which == 1 { LAYER_BACK } else { LAYER_FRONT };
            if scene.ctl.layer_mask & bit != 0 {
                let p = Pass { ..*p };
                draw_layer_16b(canvas, layer, *which, |d| bg18(d, &banks), p);
            }
        }
        extra.draw_vdp(canvas, slot as u8, scene.ctl.flip);
    }
    if scene.ctl.layer_mask & LAYER_TEXT != 0 {
        for p in [pass(0, false, 4), pass(1, false, 8)] {
            let text = &scene.mem.textram;
            draw_text(canvas, text, scene.rom.tiles, |d| text18(d, &banks), p);
        }
    }
    extra.draw_vdp(canvas, 3, scene.ctl.flip);
}

/// Rend une trame System 18.
pub fn render_frame_18<'a>(
    mem: &VideoMem,
    ctl: &VideoCtl,
    latch: &Latch16B,
    rom: &'a GfxRom<'a>,
    extra: &Layer18,
    fb: &mut Framebuffer,
) {
    if !ctl.display {
        fb.pixels.fill(0);
        return;
    }
    let scene = Scene {
        board: Board::System18,
        mem,
        ctl,
        latch,
        rom,
    };
    let mut canvas = Canvas::new();
    draw_tiles(&scene, extra, &mut canvas);
    if ctl.flip {
        canvas.pix.reverse();
        canvas.pri.reverse();
    }
    if ctl.layer_mask & LAYER_SPRITES != 0 {
        scene.mix_sprites(&mut canvas);
    }
    let mut lut = build_lut(&mem.paletteram).to_vec();
    lut.resize(usize::from(VDP_BASE), 0);
    lut.extend_from_slice(&extra.vdp_colors);
    for (out, &index) in fb.pixels.iter_mut().zip(canvas.pix.iter()) {
        *out = lut.get(usize::from(index)).copied().unwrap_or(0);
    }
}

#[cfg(test)]
#[path = "render18_tests.rs"]
mod tests;
