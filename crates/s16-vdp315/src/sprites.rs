// license:BSD-3-Clause
// copyright-holders:David Haywood
//! Sprites d'une ligne (`render_spriteline_to_spritebuffer`).

use crate::Vdp;

/// Tampon des sprites : le pixel écran x est à l'index x + 128.
pub(crate) type SpriteLine = [u8; 1024];

impl Vdp {
    pub(crate) fn sprite_line(&mut self, line: u16) -> SpriteLine {
        let mut buffer = [0u8; 1024];
        let (mut left, mut pixels, mask) = if self.hres() < 2 {
            (64i32, 256i32, 0x7Fu8)
        } else {
            (80, 320, 0x7E)
        };
        let base = usize::from(self.regs[5] & mask) << 8;
        let mut number = 0usize;
        let mut spritemask = 0u8;
        loop {
            // Y, taille et lien viennent de la copie interne ; tuile et X de la VRAM
            let entry = (number * 4) & 0x1FF;
            let top = i32::from(self.sat[entry] & 0x01FF) - 128;
            let shape = self.sat[(entry + 1) & 0x1FF];
            let height = i32::from((shape >> 8) & 3) + 1;
            let width = u16::from(((shape >> 10) & 3) as u8) + 1;
            let link = usize::from(shape & 0x7F);
            let x = self.word(base + number * 4 + 3) & 0x01FF;
            let row = i32::from(line) - top;
            if (0..height * 8).contains(&row) {
                if x == 0 {
                    spritemask |= 1;
                }
                if x > 0 && x < 0x40 {
                    spritemask |= 2;
                }
                if spritemask == 3 {
                    return buffer;
                }
                let attributes = self.word(base + number * 4 + 2);
                let shape = (width, height as u16, row as u16, x);
                if !self.sprite_row(&mut buffer, attributes, shape, &mut pixels) {
                    return buffer;
                }
            }
            number = link;
            left -= 1;
            if left < 0 || link == 0 {
                return buffer;
            }
        }
    }

    /// Une ligne d'un sprite. Rend `false` quand le budget de pixels est épuisé.
    fn sprite_row(
        &mut self,
        buffer: &mut SpriteLine,
        attributes: u16,
        (width, height, row, x): (u16, u16, u16, u16),
        pixels: &mut i32,
    ) -> bool {
        let xflip = attributes & 0x0800 != 0;
        let yflip = attributes & 0x1000 != 0;
        let colour = ((attributes >> 13) & 3) as u8;
        let priority: u8 = if attributes & 0x8000 != 0 { 0x80 } else { 0x40 };
        let tile_row = row >> 3;
        let tile_row = if yflip {
            height - tile_row - 1
        } else {
            tile_row
        };
        let line = if yflip { 7 - (row & 7) } else { row & 7 };
        for xtile in 0..width {
            let column = if xflip { width - xtile - 1 } else { xtile };
            let code = usize::from((attributes & 0x07FF) + column * height + tile_row) % 2048;
            let mut at = usize::from((x + xtile * 8) & 0x1FF);
            for step in 0..8usize {
                let source = if xflip { 7 - step } else { step };
                let word = self.word(code * 16 + usize::from(line) * 2 + source / 4);
                let dot = ((word >> (12 - 4 * (source % 4))) & 15) as u8;
                if dot != 0 {
                    if buffer[at] == 0 {
                        buffer[at] = dot | (colour << 4) | priority;
                    } else {
                        self.sprite_collision = true;
                    }
                }
                at = (at + 1) & 0x1FF;
                *pixels -= 1;
                if *pixels == 0 {
                    return false;
                }
            }
        }
        true
    }
}
