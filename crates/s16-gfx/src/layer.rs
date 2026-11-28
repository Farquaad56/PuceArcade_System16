//! Tampon de couche et fonctions de tracé pour le rendu System 16.

use crate::tiles::TileInfo;

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 224;

/// Tampon d'image avec canal de priorité.
pub struct Canvas {
    pub pix: Vec<u16>,
    pub pri: Vec<u8>,
}

impl Canvas {
    /// Créer un canvas vide (pixels à 0, priorités à 0).
    pub fn new() -> Self {
        let size = WIDTH * HEIGHT;
        Self {
            pix: vec![0u16; size],
            pri: vec![0u8; size],
        }
    }

    /// Index linéaire pour un pixel (x, y).
    fn idx(x: usize, y: usize) -> usize {
        y * WIDTH + x
    }
}

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

/// Paramètres d'un passage de rendu.
pub struct Pass {
    pub cat: u8,
    pub opaque: bool,
    pub mark: u8,
}

/// Tracer un pixel sur le canvas selon les règles de priorité System 16.
/// - Ignore si info.cat != pass.cat
/// - Si pen==0 et !opaque : ignore (transparent)
/// - pix = color*8 + pen
/// - pri |= mark
pub fn plot(c: &mut Canvas, x: usize, y: usize, info: &TileInfo, pen: u8, pass: &Pass) {
    if info.cat != pass.cat {
        return;
    }
    if pen == 0 && !pass.opaque {
        return;
    }
    let i = Canvas::idx(x, y);
    c.pix[i] = (info.color * 8 + pen as u16) & 0xFFF;
    c.pri[i] |= pass.mark;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_info(code: u32, color: u16, cat: u8) -> TileInfo {
        TileInfo { code, color, cat }
    }

    #[test]
    fn canvas_size() {
        let c = Canvas::new();
        assert_eq!(c.pix.len(), WIDTH * HEIGHT);
        assert_eq!(c.pri.len(), WIDTH * HEIGHT);
    }

    #[test]
    fn plot_basic() {
        let mut c = Canvas::new();
        let info = make_info(0, 2, 0);
        let pass = Pass {
            cat: 0,
            opaque: false,
            mark: 4,
        };
        plot(&mut c, 0, 0, &info, 1, &pass);
        assert_eq!(c.pix[0], 17); // color*8 + pen = 2*8+1
        assert_eq!(c.pri[0], 4);
    }

    #[test]
    fn plot_wrong_cat_ignored() {
        let mut c = Canvas::new();
        let info = make_info(0, 2, 1);
        let pass = Pass {
            cat: 0,
            opaque: false,
            mark: 4,
        };
        plot(&mut c, 0, 0, &info, 1, &pass);
        assert_eq!(c.pix[0], 0);
    }

    #[test]
    fn plot_transparent_pen0() {
        let mut c = Canvas::new();
        let info = make_info(0, 2, 0);
        let pass = Pass {
            cat: 0,
            opaque: false,
            mark: 4,
        };
        plot(&mut c, 0, 0, &info, 0, &pass);
        assert_eq!(c.pix[0], 0); // unchanged
    }

    #[test]
    fn plot_opaque_pen0() {
        let mut c = Canvas::new();
        let info = make_info(0, 2, 0);
        let pass = Pass {
            cat: 0,
            opaque: true,
            mark: 4,
        };
        plot(&mut c, 0, 0, &info, 0, &pass);
        assert_eq!(c.pix[0], 16); // color*8 + 0
    }

    #[test]
    fn plot_priority_or() {
        let mut c = Canvas::new();
        let info = make_info(0, 2, 0);
        let pass1 = Pass {
            cat: 0,
            opaque: false,
            mark: 4,
        };
        let pass2 = Pass {
            cat: 0,
            opaque: false,
            mark: 8,
        };
        plot(&mut c, 0, 0, &info, 1, &pass1);
        plot(&mut c, 0, 0, &info, 1, &pass2);
        assert_eq!(c.pri[0], 12); // 4 | 8
    }
}
