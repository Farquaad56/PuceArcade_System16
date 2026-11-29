//! Plan de tuiles System 16A : sélection de pages et rendu de couche.

use crate::layer::{Canvas, Pass};
use crate::mem::VideoCtl;
use crate::tiles::{tile_pixel, TileInfo};
use crate::virtual_map::virtual_tile_word;

/// Lire le registre de sélection de pages pour une couche 16A.
/// Applique la permutation : `pages = ((pages>>4)&0x0707) | ((pages<<4)&0x7070)`
/// Écran retourné : MAME lit un second jeu de registres (0xE8E).
pub fn page_select_16a(textram: &[u16], which: usize, flip: bool) -> u16 {
    let base = if flip { 0xE8E } else { 0xE9E };
    let raw = textram[base / 2 - which];
    // Permutation des pages (swap X direction, only 8 pages in 16A)
    ((raw >> 4) & 0x0707) | ((raw << 4) & 0x7070)
}

/// Lire le défilement horizontal effectif pour une couche 16A.
pub fn xscroll_effective_16a(textram: &[u16], which: usize) -> u16 {
    let xs = textram[0xFF8 / 2 + which] & 0x1FF;
    (0xC8_u32.wrapping_sub(xs as u32) & 0x3FF) as u16
}

/// Lire le défilement vertical effectif pour une couche 16A.
pub fn yscroll_effective_16a(textram: &[u16], which: usize) -> u16 {
    textram[0xF24 / 2 + which] & 0xFF
}

/// Calculer les défilements effectifs pour un pixel (x, y) sur une couche 16A.
/// Gère les 4 cas : sans row/col scroll, rowscroll seul, colscroll seul, les deux.
///
/// `x` est la colonne À L'ÉCRAN (index des colonnes), `y` la ligne du plan non retourné
/// (index des bandes : MAME prend (216 - y)/8 quand l'écran est retourné).
pub fn effective_scroll_16a(
    textram: &[u16],
    which: usize,
    x: u16,
    y: u16,
    ctl: &VideoCtl,
) -> (u16, u16) {
    let xs = if ctl.rowscroll {
        textram[0xF80 / 2 + usize::from(y / 8) * 2 + which]
    } else {
        textram[0xFF8 / 2 + which]
    } & 0x1FF;
    let ys = if ctl.colscroll {
        textram[0xF30 / 2 + usize::from(x / 16) * 2 + which]
    } else {
        textram[0xF24 / 2 + which]
    } & 0xFF;
    // écran retourné : MAME ajoute 17 au défilement horizontal
    let adjust = if ctl.flip { 17 } else { 0 };
    let ex = 0xC8_u16.wrapping_sub(xs + adjust) & 0x3FF;
    (ex, ys)
}

/// Dessiner une couche de tuiles 16A sur le canvas.
/// Gère les défilements par ligne et/ou colonne selon VideoCtl.
/// Écran retourné : le canvas est rempli à l'endroit, `render` le tourne ensuite de 180°.
#[allow(clippy::too_many_arguments)]
pub fn draw_layer_16a<F>(
    c: &mut Canvas,
    textram: &[u16],
    tileram: &[u16],
    tiles: &[u8],
    which: usize,
    decode: F,
    pass: Pass,
    ctl: &VideoCtl,
) where
    F: Fn(u16) -> TileInfo,
{
    let pages = page_select_16a(textram, which, ctl.flip);

    for row in 0..crate::layer::HEIGHT {
        for col in 0..crate::layer::WIDTH {
            // Calculer les défilements effectifs pour ce pixel
            let screen_x = if ctl.flip {
                crate::layer::WIDTH - 1 - col
            } else {
                col
            };
            let (ex, ey) = effective_scroll_16a(textram, which, screen_x as u16, row as u16, ctl);

            // Calculer le mot de tuile pour ce pixel via le plan virtuel
            let (word, px_in_tile, py_in_tile) =
                virtual_tile_word(tileram, pages, col, row, ex, ey);

            let info = decode(word);
            let pen = tile_pixel(tiles, info.code, px_in_tile, py_in_tile);
            crate::layer::plot(c, col, row, &info, pen, &pass);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiles::bg16a;

    fn make_textram() -> Vec<u16> {
        vec![0u16; 0x1000]
    }

    fn make_tileram() -> Vec<u16> {
        // 8 pages de 0x800 mots
        let mut ram = vec![0u16; 8 * 0x800];
        for (i, slot) in ram.iter_mut().enumerate() {
            *slot = i as u16;
        }
        ram
    }

    /// Tuile pleine pen 1 (tous les bits à 1 dans le premier tier).
    fn full_tile_pen1() -> Vec<u8> {
        let mut tiles = vec![0u8; 48]; // 2 tuiles par tiers de 16
        for b in tiles.iter_mut().take(16).skip(8) {
            *b = 0xFF;
        }
        tiles
    }

    #[test]
    fn page_select_permutation() {
        let mut textram = make_textram();
        // pages raw = 0x1234 -> after permutation: ((0x1234>>4)&0x0707) | ((0x1234<<4)&0x7070)
        // (0x0123 & 0x0707) = 0x0103; (0x2340 & 0x7070) = 0x2040 -> 0x2143
        textram[0xE9E / 2] = 0x1234; // which=0: index = 0xE9E/2 - 0
        let pages = page_select_16a(&textram, 0, false);
        assert_eq!(pages, 0x2143);
    }

    #[test]
    fn flipped_screen_uses_other_pages_and_adds_17() {
        let mut textram = make_textram();
        textram[0xE8E / 2] = 0x1234;
        assert_eq!(page_select_16a(&textram, 0, true), 0x2143);
        textram[0xF30 / 2 + 2] = 0x33;
        let mut ctl = VideoCtl::new();
        ctl.flip = true;
        ctl.colscroll = true;
        assert_eq!(effective_scroll_16a(&textram, 0, 16, 0, &ctl), (0xB7, 0x33));
    }

    #[test]
    fn xscroll_effective() {
        let mut textram = make_textram();
        // xs=0 -> ex=(0xC8-0)&0x3FF = 0xC8
        textram[0xFF8 / 2] = 0;
        assert_eq!(xscroll_effective_16a(&textram, 0), 0xC8);

        // xs=0xC8 -> ex=(0xC8-0xC8)&0x3FF = 0
        textram[0xFF8 / 2] = 0xC8;
        assert_eq!(xscroll_effective_16a(&textram, 0), 0);

        // xs=0x100 -> ex=(0xC8-0x100)&0x3FF = (-0x38)&0x3FF = 0x3C8
        textram[0xFF8 / 2] = 0x100;
        assert_eq!(xscroll_effective_16a(&textram, 0), 0x3C8);
    }

    #[test]
    fn yscroll_effective() {
        let mut textram = make_textram();
        // ys=0 -> ey=0
        textram[0xF24 / 2] = 0;
        assert_eq!(yscroll_effective_16a(&textram, 0), 0);

        // ys=0x80 -> ey=0x80
        textram[0xF24 / 2] = 0x80;
        assert_eq!(yscroll_effective_16a(&textram, 0), 0x80);
    }

    #[test]
    fn draw_layer_basic() {
        let mut c = Canvas::new();
        let textram = make_textram();
        let mut tileram = make_tileram();
        let tiles = full_tile_pen1();

        // Mot de tuile : code=1, color=2, cat=0 -> d = (code<<0) | (color<<5) | (cat<<12)
        // bg16a: code=((d>>1)&0x1000)|(d&0xFFF), color=(d>>5)&0x7F, cat=(d>>12)&1
        let word = 1u16 | (2 << 5); // code=1, color=2, cat=0
        tileram.fill(word);

        let pass = Pass {
            cat: 0,
            opaque: false,
            mark: 4,
        };

        let ctl = VideoCtl::new();
        draw_layer_16a(&mut c, &textram, &tileram, &tiles, 0, bg16a, pass, &ctl);

        // Pixel (0,0) devrait être color*8+pen = 2*8+1 = 17
        assert_eq!(c.pix[0], 17);
        assert_eq!(c.pri[0], 4);
    }

    #[test]
    fn effective_scroll_no_row_col() {
        let mut textram = make_textram();
        // which=1: xscroll at 0xFF8/2+1, yscroll at 0xF24/2+1
        textram[0xFF8 / 2 + 1] = 0x00C8;
        textram[0xF24 / 2 + 1] = 0x0010;

        let ctl = VideoCtl::new();
        let (ex, ey) = effective_scroll_16a(&textram, 1, 0, 0, &ctl);
        // ex = (0xC8 - 0xC8) & 0x3FF = 0
        // ey = 0x10 & 0x1FF = 0x10
        assert_eq!(ex, 0);
        assert_eq!(ey, 0x10);
    }

    #[test]
    fn effective_scroll_rowscroll() {
        let mut textram = make_textram();
        // y=17 -> rowscrollindex = 17/8 = 2
        // Index: 0xF80/2 + 2*2 + which = 0x7C0 + 4 + which
        textram[0xF80 / 2 + 4] = 0x0050; // rowscroll value for index 2, which=0

        let mut ctl = VideoCtl::new();
        ctl.rowscroll = true;
        let (ex, _ey) = effective_scroll_16a(&textram, 0, 0, 17, &ctl);
        // ex = (0xC8 - 0x50) & 0x3FF = 0x78
        assert_eq!(ex, 0x78);
    }

    #[test]
    fn effective_scroll_colscroll() {
        let mut textram = make_textram();
        // x=40 -> colindex = 40/16 = 2
        // Index: 0xF30/2 + 2*2 + which = 0x798 + 4 + which
        textram[0xF30 / 2 + 4] = 0x00A0; // colscroll value for index 2, which=0

        let mut ctl = VideoCtl::new();
        ctl.colscroll = true;
        let (_ex, ey) = effective_scroll_16a(&textram, 0, 40, 0, &ctl);
        // ey = 0xA0 & 0x1FF = 0xA0
        assert_eq!(ey, 0xA0);
    }

    #[test]
    fn effective_scroll_xscroll_values() {
        let mut textram = make_textram();
        let ctl = VideoCtl::new();

        // xs = 0 -> ex = (0xC8 - 0) & 0x3FF = 0xC8
        textram[0xFF8 / 2] = 0;
        let (ex, _) = effective_scroll_16a(&textram, 0, 0, 0, &ctl);
        assert_eq!(ex, 0xC8);

        // xs = 0x1FF -> ex = (0xC8 - 0x1FF) & 0x3FF = (-0x137) & 0x3FF = 0x2C9 = 713
        textram[0xFF8 / 2] = 0x1FF;
        let (ex, _) = effective_scroll_16a(&textram, 0, 0, 0, &ctl);
        assert_eq!(ex, 713);
    }

    #[test]
    fn effective_scroll_both_row_col() {
        let mut textram = make_textram();
        // y=24 -> rowscrollindex = 3; x=64 -> colindex = 4
        textram[0xF80 / 2 + 3 * 2] = 0x0030; // row scroll for index 3, which=0
        textram[0xF30 / 2 + 4 * 2] = 0x00B0; // col scroll for index 4, which=0

        let mut ctl = VideoCtl::new();
        ctl.rowscroll = true;
        ctl.colscroll = true;
        let (ex, ey) = effective_scroll_16a(&textram, 0, 64, 24, &ctl);
        // ex = (0xC8 - 0x30) & 0x3FF = 0x98
        // ey = 0xB0 & 0x1FF = 0xB0
        assert_eq!(ex, 0x98);
        assert_eq!(ey, 0xB0);
    }
}
