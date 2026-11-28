//! Couche texte System 16 (grille 64x28).

use crate::layer::{Canvas, Pass, WIDTH};
use crate::tiles::{tile_pixel, TileInfo};

/// Grille de la couche texte : 64 colonnes x 28 lignes.
pub const TEXT_COLS: usize = 64;
pub const TEXT_ROWS: usize = 28;

/// Décalage horizontal : colonne 24 de la grille -> pixel écran x=0.
const GRID_OFFSET_X: i32 = -192; // en pixels (24 tuiles * 8)

/// Dessiner la couche texte sur le canvas.
/// `textram` contient les mots de tuile (64*28 mots).
/// `decode` décode un mot textram en TileInfo (ignore bank pour 16A).
pub fn draw_text<F>(c: &mut Canvas, textram: &[u16], tiles: &[u8], decode: F, pass: Pass)
where
    F: Fn(u16) -> TileInfo,
{
    for row in 0..TEXT_ROWS {
        let screen_y = row * 8;
        if screen_y >= crate::layer::HEIGHT {
            break; // hors écran en bas
        }
        for col in 0..TEXT_COLS {
            let word_idx = col + row * TEXT_COLS;
            if word_idx >= textram.len() {
                continue;
            }
            let info = decode(textram[word_idx]);
            let screen_x_base = (col as i32) * 8 + GRID_OFFSET_X;
            // Pixels hors écran à gauche : ignorer
            if screen_x_base + 7 < 0 {
                continue;
            }
            for ty in 0..8u32 {
                let sy = screen_y + ty as usize;
                if sy >= crate::layer::HEIGHT {
                    break;
                }
                for tx in 0..8u32 {
                    let sx_i = screen_x_base + tx as i32;
                    if sx_i < 0 || sx_i >= WIDTH as i32 {
                        continue; // hors écran
                    }
                    let pen = tile_pixel(tiles, info.code, tx, ty);
                    crate::layer::plot(c, sx_i as usize, sy, &info, pen, &pass);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiles::text16a;

    fn make_textram() -> Vec<u16> {
        vec![0u16; TEXT_COLS * TEXT_ROWS]
    }

    /// Tuile pleine pen 1 (tous les bits à 1 dans le premier tier).
    fn full_tile_pen1() -> Vec<u8> {
        let mut tiles = vec![0u8; 48]; // 2 tuiles par tiers de 16
                                       // Tier 0 : tous les bits à 1 pour pen=1 partout (tuile code=1)
        for b in tiles.iter_mut().take(16).skip(8) {
            *b = 0xFF;
        }
        // Tuile code=0 reste transparente (pen=0)
        tiles
    }

    #[test]
    fn text_column_24_maps_to_screen_x0() {
        let mut c = Canvas::new();
        let mut textram = make_textram();
        // Mot de tuile : code=1, color=2, cat=0 -> d = (code<<0) | (color<<8) | (cat<<11)
        // text16a: code=d&0xFF, color=(d>>8)&7, cat=(d>>11)&1
        let word = 1u16 | (2 << 8); // code=1, color=2, cat=0
        textram[24] = word; // colonne 24, ligne 0

        let tiles = full_tile_pen1();
        let pass = Pass {
            cat: 0,
            opaque: false,
            mark: 4,
        };

        draw_text(&mut c, &textram, &tiles, text16a, pass);

        // Pixel écran (0,0) devrait être color*8+pen = 2*8+1 = 17
        assert_eq!(c.pix[0], 17);
        assert_eq!(c.pri[0], 4);
    }

    #[test]
    fn text_column_23_offscreen() {
        let mut c = Canvas::new();
        let mut textram = make_textram();
        let word = 1u16 | (2 << 8);
        textram[23] = word; // colonne 23 -> hors écran à gauche

        let tiles = full_tile_pen1();
        let pass = Pass {
            cat: 0,
            opaque: false,
            mark: 4,
        };

        draw_text(&mut c, &textram, &tiles, text16a, pass);

        // Rien sur l'écran
        assert_eq!(c.pix[0], 0);
    }

    #[test]
    fn text_column_63_maps_to_screen_x312() {
        let mut c = Canvas::new();
        let mut textram = make_textram();
        let word = 1u16 | (2 << 8);
        textram[63] = word; // colonne 63 -> pixels x=312..319

        let tiles = full_tile_pen1();
        let pass = Pass {
            cat: 0,
            opaque: false,
            mark: 4,
        };

        draw_text(&mut c, &textram, &tiles, text16a, pass);

        // Pixel écran (312,0) devrait être dessiné
        assert_eq!(c.pix[312], 17);
        // Pixel écran (319,0) aussi
        assert_eq!(c.pix[319], 17);
    }

    #[test]
    fn text_pen0_transparent() {
        let mut c = Canvas::new();
        let mut textram = make_textram();
        // Tuile avec pen=0 (tous les bits à 0)
        let tiles = vec![0u8; 48];
        let word = 1u16 | (2 << 8);
        textram[24] = word;

        let pass = Pass {
            cat: 0,
            opaque: false,
            mark: 4,
        };
        draw_text(&mut c, &textram, &tiles, text16a, pass);

        // Pen 0 transparent : pixel inchangé (reste 0)
        assert_eq!(c.pix[0], 0);
    }

    #[test]
    fn text_pen0_opaque() {
        let mut c = Canvas::new();
        let mut textram = make_textram();
        // Tuile avec pen=0 (tous les bits à 0)
        let tiles = vec![0u8; 48];
        let word = 1u16 | (2 << 8);
        textram[24] = word;

        let pass = Pass {
            cat: 0,
            opaque: true,
            mark: 4,
        };
        draw_text(&mut c, &textram, &tiles, text16a, pass);

        // Pen 0 opaque : pix = color*8 + 0 = 16
        assert_eq!(c.pix[0], 16);
    }
}
