// license:BSD-3-Clause
// copyright-holders:David Haywood
//! Plans A et B : tailles, défilements et blocs de 16 pixels.

use crate::render::Line;
use crate::window::Window;
use crate::Vdp;

/// Géométrie commune aux deux plans pour une ligne.
pub(crate) struct Geometry {
    pub line: usize,
    pub hsize: usize,
    pub vsize: usize,
    pub hscroll_a: u16,
    pub hscroll_b: u16,
}

impl Vdp {
    /// Largeur et hauteur des plans, en tuiles (registre 0x10).
    fn plane_size(&self) -> (usize, usize) {
        let size = (self.regs[0x10] & 0x03) | (self.regs[0x10] & 0x30);
        match size {
            0x00 => (32, 32),
            0x01 => (64, 32),
            0x02 | 0x12 | 0x22 | 0x32 => (64, 1),
            0x03 | 0x13 => (128, 32),
            0x10 => (32, 64),
            0x11 | 0x21 | 0x31 => (64, 64),
            0x20 => (32, 64),
            0x23 => (128, 64),
            0x30 => (32, 128),
            0x33 => (128, 128),
            _ => (64, 64),
        }
    }

    /// Défilements horizontaux (A, B) selon le mode du registre 0x0B.
    fn hscroll(&self, line: usize) -> (u16, u16) {
        let base = usize::from(self.regs[0x0D] & 0x3F) << 9;
        let index = match self.regs[0x0B] & 3 {
            0 => 0,
            1 => line & 7,
            2 => line & !7,
            _ => line,
        };
        (self.word(base + index * 2), self.word(base + index * 2 + 1))
    }

    /// Défilement vertical d'une colonne de 16 pixels (`plane` : 0 = A, 1 = B).
    /// `column` négative : colonne partielle à gauche.
    pub(crate) fn vscroll(&self, column: isize, plane: usize) -> usize {
        let index = if self.regs[0x0B] & 4 != 0 {
            (column * 2 + plane as isize) & 0x3F
        } else {
            plane as isize
        };
        usize::from(self.vsram[index as usize])
    }

    /// Adresse (en mots) et ligne de tuile d'une case (`get_vcolumn_tilebase`).
    pub(crate) fn plane_cell(
        &self,
        base: usize,
        vscroll: usize,
        geometry: &Geometry,
        hcolumn: isize,
    ) -> (u16, usize) {
        let v = (vscroll + geometry.line) & (geometry.vsize * 8 - 1);
        let h = (hcolumn & (geometry.hsize as isize - 1)) as usize;
        let address = (base >> 1) + (v >> 3) * geometry.hsize + h;
        (self.word(address), v)
    }

    fn plane_b(&self, geometry: &Geometry, columns: usize, buffer: &mut Line) {
        let base = usize::from(self.regs[4] & 7) << 13;
        let scroll = geometry.hscroll_b;
        let part = 8 - usize::from(scroll & 7);
        let shift = isize::from((scroll >> 3) as i16);
        for column in 0..(columns / 2) as isize {
            let mut x = column as usize * 16;
            // les deux premiers morceaux prennent la colonne précédente si le défilement
            // n'est pas un multiple de 16
            let early = if scroll & 0xF != 0 {
                column - 1
            } else {
                column
            };
            let pieces = [
                (early, column * 2 - 1, part, 8),
                (early, column * 2, 0, 8),
                (column, column * 2 + 1, 0, part),
            ];
            for (vcolumn, hcolumn, start, end) in pieces {
                let vscroll = self.vscroll(vcolumn, 1);
                let (entry, row) = self.plane_cell(base, vscroll, geometry, hcolumn - shift);
                buffer.draw_tile(self, entry, (row, start, end), &mut x, false);
            }
        }
    }

    /// Plan B, fenêtre puis partie hors fenêtre du plan A.
    pub(crate) fn draw_planes(&self, line: u16, buffer: &mut Line) {
        let columns = if self.hres() < 2 { 32 } else { 40 };
        let (hsize, vsize) = self.plane_size();
        let (hscroll_a, hscroll_b) = self.hscroll(usize::from(line));
        let geometry = Geometry {
            line: usize::from(line),
            hsize,
            vsize,
            hscroll_a,
            hscroll_b,
        };
        self.plane_b(&geometry, columns, buffer);
        let window = Window::new(self, geometry.line, columns);
        self.draw_window(&geometry, &window, buffer);
        self.draw_plane_a(&geometry, &window, buffer);
    }
}
