// license:BSD-3-Clause
// copyright-holders:David Haywood
//! Rendu d'une ligne : tampons, tuiles et ordre des couches (`render_videoline_to_videobuffer`).

use crate::Vdp;

/// Marque d'un pixel de fond.
pub(crate) const BACKGROUND: u32 = 0x2_0000;

/// Tampons d'une ligne, comme dans MAME.
pub(crate) struct Line {
    pub video: [u32; 320],
    pub high: [u8; 320],
}

impl Line {
    /// `get_nametable` + `draw_tile` : pixels `start..end` de la ligne `row` de la tuile, à `x`.
    /// `fg` : plan A ou fenêtre (règle différente pour les tuiles prioritaires).
    pub(crate) fn draw_tile(
        &mut self,
        vdp: &Vdp,
        entry: u16,
        (row, start, end): (usize, usize, usize),
        x: &mut usize,
        fg: bool,
    ) {
        let code = usize::from(entry & 0x07FF);
        let row = row & 7;
        let row = if entry & 0x1000 != 0 { 7 - row } else { row };
        let colour = ((entry >> 13) & 3) as u8;
        for shift in start..end {
            let column = if entry & 0x0800 != 0 {
                7 - shift
            } else {
                shift
            };
            let word = vdp.word(code * 16 + row * 2 + column / 4);
            let dot = ((word >> (12 - 4 * (column % 4))) & 15) as u8;
            let pen = dot | (colour << 4);
            if *x < 320 {
                if entry & 0x8000 == 0 {
                    if dot != 0 {
                        self.video[*x] = u32::from(pen);
                    }
                } else if !fg || dot != 0 {
                    self.high[*x] = pen | 0x80;
                } else {
                    self.high[*x] |= 0x80;
                }
            }
            *x += 1;
        }
    }
}

impl Vdp {
    /// Rend la ligne visible `line` : 0 = transparent, sinon couleur 1..63.
    pub fn render_line(&mut self, line: u16, out: &mut [u8; 320]) {
        let sprites = self.sprite_line(line);
        let mut buffer = Line {
            video: [u32::from(self.regs[7] & 0x3F) | BACKGROUND; 320],
            high: [0; 320],
        };
        // affichage coupé : tout reste en fond
        if self.regs[1] & 0x40 != 0 && self.regs[0] & 1 == 0 {
            self.draw_planes(line, &mut buffer);
            self.compose(&sprites, &mut buffer);
        }
        for (pixel, &value) in out.iter_mut().zip(&buffer.video) {
            let colour = (value & 0x3F) as u8;
            let visible = value & BACKGROUND == 0 && colour & 0x0F != 0;
            *pixel = if visible { colour } else { 0 };
        }
    }
}
