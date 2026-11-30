// license:BSD-3-Clause
// copyright-holders:David Haywood
//! Fenêtre et plan A hors fenêtre, défaut matériel de la fenêtre à gauche compris.

use crate::planes::Geometry;
use crate::render::Line;
use crate::Vdp;

/// Colonnes (en pixels) couvertes par la fenêtre et par le plan A sur une ligne.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Window {
    pub first: usize,
    pub last: usize,
    pub other_first: usize,
    pub other_last: usize,
    pub bugged: bool,
}

impl Window {
    pub(crate) fn new(vdp: &Vdp, line: usize, columns: usize) -> Self {
        let width = columns * 8;
        let horizontal = usize::from(vdp.regs[0x11] & 0x1F) * 16;
        let vertical = (usize::from(vdp.regs[0x12] & 0x1F) * 8).min(224);
        let mut window = if vdp.regs[0x11] & 0x80 != 0 {
            let first = horizontal.min(width);
            Window {
                first,
                last: width,
                other_first: 0,
                other_last: first,
                bugged: false,
            }
        } else {
            let last = horizontal.min(width);
            Window {
                first: 0,
                last,
                other_first: last,
                other_last: width,
                bugged: last != 0,
            }
        };
        let (top, bottom) = if vdp.regs[0x12] & 0x80 != 0 {
            (vertical, 224)
        } else {
            (0, vertical)
        };
        if (top..bottom).contains(&line) {
            // sur ces lignes la fenêtre prend toute la largeur
            window.first = 0;
            window.last = width;
            window.other_first = 0;
            window.other_last = 0;
        }
        window
    }
}

impl Vdp {
    pub(crate) fn draw_window(&self, geometry: &Geometry, window: &Window, buffer: &mut Line) {
        let wide = self.hres() >= 2;
        let mask: u8 = if wide { 0x1E } else { 0x1F };
        let base = usize::from((self.regs[3] >> 1) & mask) << 11;
        let window_hsize = if wide { 64 } else { 32 };
        let row = geometry.line & 0xFF;
        for column in window.first / 16..window.last / 16 {
            let mut x = column * 16;
            for half in 0..2 {
                let hcolumn = (column * 2 + half) & (window_hsize - 1);
                let address = (base >> 1) + (row >> 3) * window_hsize + hcolumn;
                buffer.draw_tile(self, self.word(address), (row, 0, 8), &mut x, true);
            }
        }
    }

    pub(crate) fn draw_plane_a(&self, geometry: &Geometry, window: &Window, buffer: &mut Line) {
        let base = usize::from((self.regs[2] >> 3) & 7) << 13;
        let scroll = geometry.hscroll_a;
        let part = 8 - usize::from(scroll & 7);
        let shift = isize::from((scroll >> 3) as i16);
        let first = window.other_first / 16;
        for column in first..window.other_last / 16 {
            let mut x = column * 16;
            // le défaut ne touche que la première colonne à droite d'une fenêtre à gauche
            let bug = window.bugged && scroll & 0xF != 0 && column == first;
            let column = column as isize;
            let c = column * 2;
            let early = if scroll & 0xF != 0 {
                column - 1
            } else {
                column
            };
            let middle = if bug && scroll & 0xF >= 8 { c + 2 } else { c };
            let pieces = [
                (early, if bug { c + 1 } else { c - 1 }, part, 8),
                (early, middle, 0, 8),
                (column, c + 1, 0, part),
            ];
            for (vcolumn, hcolumn, start, end) in pieces {
                let vscroll = self.vscroll(vcolumn, 0);
                let (entry, row) = self.plane_cell(base, vscroll, geometry, hcolumn - shift);
                buffer.draw_tile(self, entry, (row, start, end), &mut x, true);
            }
        }
    }
}
