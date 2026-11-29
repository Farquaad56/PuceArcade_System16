// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Plans de tuiles System 16B (T703, T704) — port de segaic16.cpp `tilemap_16b_draw_layer`
//! et `tilemap_16b_fill_latch`.
//! spec: docs/spec/02-video.md §16B
//!
//! PORT-NOTE : MAME dessine par blocs de 8 lignes (et de 16 colonnes) ; ici les mêmes valeurs
//! sont calculées pixel par pixel. Écran retourné : le canvas est rempli à l'endroit puis
//! tourné de 180° par `render`.

use crate::layer::{plot, Canvas, Pass, HEIGHT, WIDTH};
use crate::mem::Latch16B;
use crate::tiles::{tile_pixel, TileInfo};
use crate::virtual_map::virtual_tile_word;

/// Verrouille pages et défilements (ligne 261), sans permutation des pages.
pub fn latch_16b(textram: &[u16]) -> Latch16B {
    let four = |first: usize| std::array::from_fn(|i| textram[first / 2 + i]);
    Latch16B {
        page: four(0xE80),
        yscroll: four(0xE90),
        xscroll: four(0xE98),
    }
}

/// Défilements effectifs et pages du pixel (x, y) pour le plan `which` (0 avant, 1 fond).
/// `x` est la colonne à l'écran ; `y` la ligne du plan non retourné.
pub fn effective_16b(
    textram: &[u16],
    latch: &Latch16B,
    which: usize,
    x: usize,
    y: usize,
) -> (u16, u16, u16) {
    let rowscroll = textram[0xF80 / 2 + 0x20 * which + y / 8];
    let (xs, ys, pages) = if rowscroll & 0x8000 != 0 {
        // jeu de registres alternatif, prioritaire sur les colonnes
        let alt = which + 2;
        (latch.xscroll[alt], latch.yscroll[alt], latch.page[alt])
    } else {
        let xs = if latch.xscroll[which] & 0x8000 != 0 {
            rowscroll
        } else {
            latch.xscroll[which]
        };
        // colonnes de 16 pixels commençant à x = -8
        let ys = if latch.yscroll[which] & 0x8000 != 0 {
            textram[0xF16 / 2 + 0x20 * which + (x + 8) / 16]
        } else {
            latch.yscroll[which]
        };
        (xs, ys, latch.page[which])
    };
    (0xC0_u16.wrapping_sub(xs) & 0x3FF, ys & 0x1FF, pages)
}

/// Mémoires lues par un plan 16B.
#[derive(Clone, Copy)]
pub struct Layer16B<'a> {
    pub textram: &'a [u16],
    pub tileram: &'a [u16],
    pub tiles: &'a [u8],
    pub latch: &'a Latch16B,
    /// Écran retourné : les colonnes de défilement restent comptées à l'écran.
    pub flip: bool,
}

/// Dessine une passe du plan `which`.
pub fn draw_layer_16b<F>(c: &mut Canvas, mem: Layer16B, which: usize, decode: F, pass: Pass)
where
    F: Fn(u16) -> TileInfo,
{
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let screen_x = if mem.flip { WIDTH - 1 - x } else { x };
            let (ex, ey, pages) = effective_16b(mem.textram, mem.latch, which, screen_x, y);
            let (word, px, py) = virtual_tile_word(mem.tileram, pages, x, y, ex, ey);
            let info = decode(word);
            let pen = tile_pixel(mem.tiles, info.code, px, py);
            plot(c, x, y, &info, pen, &pass);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiles::bg16b;

    fn textram() -> Vec<u16> {
        vec![0; 0x800]
    }

    #[test]
    fn latch_reads_without_page_swap() {
        let mut t = textram();
        t[0x740 + 1] = 0x4321;
        t[0x748 + 2] = 0x0055;
        t[0x74C + 3] = 0x0066;
        let l = latch_16b(&t);
        assert_eq!(l.page[1], 0x4321);
        assert_eq!((l.yscroll[2], l.xscroll[3]), (0x55, 0x66));
    }

    #[test]
    fn global_scroll() {
        let t = textram();
        let mut l = Latch16B::new();
        l.xscroll[0] = 0x00C0;
        l.yscroll[0] = 0x03FF;
        l.page[0] = 0x1234;
        assert_eq!(effective_16b(&t, &l, 0, 0, 0), (0, 0x1FF, 0x1234));
        l.xscroll[0] = 0x00C1;
        assert_eq!(effective_16b(&t, &l, 0, 0, 0).0, 0x3FF);
    }

    #[test]
    fn row_scroll_per_band_of_eight_lines() {
        let mut t = textram();
        t[0x7C0 + 0x20 + 2] = 0x00B0;
        let mut l = Latch16B::new();
        l.xscroll[1] = 0x8000;
        assert_eq!(effective_16b(&t, &l, 1, 0, 16).0, 0x10);
        assert_eq!(effective_16b(&t, &l, 1, 0, 24).0, 0xC0);
    }

    #[test]
    fn row_scroll_bit_15_selects_the_alternate_set() {
        let mut t = textram();
        t[0x7C0] = 0x8000;
        let mut l = Latch16B::new();
        l.yscroll[0] = 0x8000;
        t[0x78B] = 0x99;
        (l.xscroll[2], l.yscroll[2], l.page[2]) = (0x00C0, 0x42, 0x7777);
        assert_eq!(effective_16b(&t, &l, 0, 0, 0), (0, 0x42, 0x7777));
    }

    #[test]
    fn column_scroll_starts_at_minus_eight() {
        let mut t = textram();
        for k in 0..21 {
            t[0x78B + k] = 0x100 + k as u16;
            t[0x78B + 0x20 + k] = 0x80 + k as u16;
        }
        let mut l = Latch16B::new();
        l.yscroll = [0x8000; 4];
        let ey = |which, x| effective_16b(&t, &l, which, x, 0).1;
        assert_eq!((ey(0, 0), ey(0, 7)), (0x100, 0x100));
        assert_eq!((ey(0, 8), ey(0, 319)), (0x101, 0x114));
        assert_eq!(ey(1, 8), 0x81);
    }

    #[test]
    fn layer_draws_with_tile_banks_and_category() {
        let t = textram();
        // priorité 1, couleur 2, code 1
        let tileram = vec![0x8081u16; 0x8000];
        let mut tiles = vec![0u8; 3 * 0x2_0000];
        // tuile 0x2081 absente : seule la tuile banque 2, code 0x081 est pleine (pen 1)
        for b in &mut tiles[0x2081 * 8..][..8] {
            *b = 0xFF;
        }
        let latch = Latch16B::new();
        let mem = Layer16B {
            textram: &t,
            tileram: &tileram,
            tiles: &tiles,
            latch: &latch,
            flip: false,
        };
        let mut c = Canvas::new();
        let pass = |cat| Pass {
            cat,
            opaque: false,
            mark: 2,
        };
        draw_layer_16b(&mut c, mem, 0, |d| bg16b(d, [2, 1]), pass(0));
        assert_eq!((c.pix[0], c.pri[0]), (0, 0));
        draw_layer_16b(&mut c, mem, 0, |d| bg16b(d, [2, 1]), pass(1));
        assert_eq!((c.pix[0], c.pri[0]), (2 * 8 + 1, 2));
    }
}
