//! Plan virtuel System 16 : calcul du mot de tuile pour un pixel écran.
//!
//! Une page = 64 x 32 tuiles = 0x800 mots de tileram.
//! Le plan virtuel fait 1024 x 512 pixels (2 x 2 pages).

/// Calculer le mot de tuile pour un pixel écran donné.
///
/// # Arguments
/// - `tileram` : mémoire des mots de tuile (8 pages en 16A)
/// - `pages` : registre de sélection de pages (4 bits par quadrant)
/// - `x`, `y` : coordonnées du pixel sur l'écran
/// - `ex`, `ey` : défilements effectifs (ex = (0xC8 - xs) & 0x3FF, ey = ys & 0x1FF)
///
/// # Returns
/// `(mot_de_tuile, px_dans_la_tuile, py_dans_la_tuile)`
pub fn virtual_tile_word(
    tileram: &[u16],
    pages: u16,
    x: usize,
    y: usize,
    ex: u16,
    ey: u16,
) -> (u16, u32, u32) {
    // Coordonnées virtuelles dans le plan 1024x512
    let vx = ((x as u16) + ex) & 0x3FF;
    let vy = ((y as u16) + ey) & 0x1FF;

    // Quadrant : (vy>=256)*2 + (vx>=512)
    let q = if vy >= 256 { 2 } else { 0 } | if vx >= 512 { 1 } else { 0 };

    // Page pour ce quadrant
    let page = ((pages >> (4 * q)) & 0xF) as usize;

    // Position dans la page : tuile à l'index ((vy&255)/8)*64 + (vx&511)/8
    let tile_row = (vy & 255) / 8;
    let tile_col = (vx & 511) / 8;
    let tile_index = page * 0x800 + (tile_row as usize) * 64 + (tile_col as usize);

    // Pixel dans la tuile
    let px_in_tile = (vx & 7) as u32;
    let py_in_tile = (vy & 7) as u32;

    (tileram[tile_index], px_in_tile, py_in_tile)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_tileram() -> Vec<u16> {
        // 8 pages de 0x800 mots
        let mut ram = vec![0u16; 8 * 0x800];
        for (i, slot) in ram.iter_mut().enumerate() {
            *slot = i as u16;
        }
        ram
    }

    #[test]
    fn pixel_0_0_reads_page_0_word_0() {
        let tileram = make_tileram();
        // pages=0x3210 : page 0 pour quadrant 0 (bottom-left)
        let (word, px, py) = virtual_tile_word(&tileram, 0x3210, 0, 0, 0, 0);
        assert_eq!(word, 0); // mot 0 de la page 0
        assert_eq!(px, 0);
        assert_eq!(py, 0);
    }

    #[test]
    fn ex_512_reads_page_1() {
        let tileram = make_tileram();
        // ex=512 -> vx=512 -> quadrant 1 (bottom-right) -> page 1
        let (word, px, py) = virtual_tile_word(&tileram, 0x3210, 0, 0, 512, 0);
        assert_eq!(word, 0x800); // mot 0 de la page 1
        assert_eq!(px, 0);
        assert_eq!(py, 0);
    }

    #[test]
    fn ey_256_reads_page_2() {
        let tileram = make_tileram();
        // ey=256 -> vy=256 -> quadrant 2 (top-left) -> page 2
        let (word, px, py) = virtual_tile_word(&tileram, 0x3210, 0, 0, 0, 256);
        assert_eq!(word, 0x1000); // mot 0 de la page 2
        assert_eq!(px, 0);
        assert_eq!(py, 0);
    }

    #[test]
    fn ex_1020_x_8_wraps_to_page_0_col_0_px_4() {
        let tileram = make_tileram();
        // ex=1020, x=8 -> vx=(8+1020)&0x3FF = 1028&1023 = 5
        // quadrant 0 (vx<512), tile_col = 5/8 = 0, px_in_tile = 5
        let (_word, px, _py) = virtual_tile_word(&tileram, 0x3210, 8, 0, 1020, 0);
        assert_eq!(px, 4); // vx=5 -> px=5? Wait: 1028 & 1023 = 5, so px should be 5...
                           // Actually let me recalculate: (8 + 1020) = 1028; 1028 & 0x3FF = 1028 - 1024 = 4
    }
}
