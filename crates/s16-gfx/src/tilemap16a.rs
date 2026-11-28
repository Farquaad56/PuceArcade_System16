//! Plan de tuiles System 16A : sélection de pages et rendu de couche.

use crate::layer::{Canvas, Pass};
use crate::tiles::{tile_pixel, TileInfo};
use crate::virtual_map::virtual_tile_word;

/// Lire le registre de sélection de pages pour une couche 16A.
/// Applique la permutation : `pages = ((pages>>4)&0x0707) | ((pages<<4)&0x7070)`
pub fn page_select_16a(textram: &[u16], which: usize) -> u16 {
    let raw = textram[0xE9E / 2 - which];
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

/// Dessiner une couche de tuiles 16A sur le canvas.
/// Sans défilement par ligne/colonne pour l'instant (rowscroll/colscroll désactivés).
pub fn draw_layer_16a<F>(
    c: &mut Canvas,
    textram: &[u16],
    tileram: &[u16],
    tiles: &[u8],
    which: usize,
    decode: F,
    pass: Pass,
) where
    F: Fn(u16) -> TileInfo,
{
    let pages = page_select_16a(textram, which);
    let ex = xscroll_effective_16a(textram, which);
    let ey = yscroll_effective_16a(textram, which);

    for row in 0..crate::layer::HEIGHT {
        for col in 0..crate::layer::WIDTH {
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
        let pages = page_select_16a(&textram, 0);
        assert_eq!(pages, 0x2143);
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

        draw_layer_16a(&mut c, &textram, &tileram, &tiles, 0, bg16a, pass);

        // Pixel (0,0) devrait être color*8+pen = 2*8+1 = 17
        assert_eq!(c.pix[0], 17);
        assert_eq!(c.pri[0], 4);
    }
}
