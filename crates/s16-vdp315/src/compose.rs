// license:BSD-3-Clause
// copyright-holders:David Haywood
//! Composition : sprites bas, tuiles prioritaires, sprites prioritaires.
//!
//! PORT-NOTE : les drapeaux de teinte (ombre, surbrillance) ne sont pas calculés, la System 18
//! n'affiche que la couleur. Seul compte leur effet sur la couleur : en mode ombre / surbrillance
//! les couleurs de sprite 0x3E et 0x3F sont des opérateurs qui ne remplacent pas le pixel.

use crate::render::Line;
use crate::sprites::SpriteLine;
use crate::Vdp;

impl Vdp {
    pub(crate) fn compose(&self, sprites: &SpriteLine, buffer: &mut Line) {
        let shadow = self.regs[0x0C] & 8 != 0;
        self.sprite_pass(sprites, buffer, 0x40, shadow);
        for (video, &high) in buffer.video.iter_mut().zip(&buffer.high) {
            if high & 0x80 != 0 && high & 0x0F != 0 {
                *video = u32::from(high & 0x3F);
            }
        }
        self.sprite_pass(sprites, buffer, 0x80, shadow);
    }

    fn sprite_pass(&self, sprites: &SpriteLine, buffer: &mut Line, level: u8, shadow: bool) {
        for (video, &sprite) in buffer.video.iter_mut().zip(&sprites[128..448]) {
            if sprite & level == 0 {
                continue;
            }
            let colour = sprite & 0x3F;
            if shadow && (colour == 0x3E || colour == 0x3F) {
                continue; // opérateur : le pixel du dessous garde sa couleur et sa marque
            }
            *video = u32::from(colour);
        }
    }
}
