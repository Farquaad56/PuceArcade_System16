//! Décodage des tuiles 8x8 à 3 plans et mots de tuile System 16.

/// Décoder un pixel d'une tuile 8x8 à 3 plans (gfx_8x8x3_planar).
/// `tiles` contient 3 tiers égaux ; chaque tier a taille_tiers/8 tuiles.
pub fn tile_pixel(tiles: &[u8], code: u32, x: u32, y: u32) -> u8 {
    let tier_size = tiles.len() / 3;
    let row = (code % (tier_size as u32 / 8)) * 8 + y;
    let s = 7 - x;
    let t0 = tiles[row as usize];
    let t1 = tiles[tier_size + row as usize];
    let t2 = tiles[2 * tier_size + row as usize];
    ((t0 >> s) & 1) | (((t1 >> s) & 1) << 1) | (((t2 >> s) & 1) << 2)
}

/// Informations extraites d'un mot de tuile.
pub struct TileInfo {
    pub code: u32,
    pub color: u16,
    pub cat: u8,
}

/// Mot de tuile fond System 16A.
pub fn bg16a(d: u16) -> TileInfo {
    let d = d as u32;
    TileInfo {
        code: ((d >> 1) & 0x1000) | (d & 0xFFF),
        color: ((d >> 5) & 0x7F) as u16,
        cat: ((d >> 12) & 1) as u8,
    }
}

/// Mot de tuile texte System 16A.
pub fn text16a(d: u16) -> TileInfo {
    let d = d as u32;
    TileInfo {
        code: d & 0xFF,
        color: ((d >> 8) & 7) as u16,
        cat: ((d >> 11) & 1) as u8,
    }
}

/// Mot de tuile fond System 16B.
pub fn bg16b(d: u16, bank: [u8; 2]) -> TileInfo {
    let d = d as u32;
    let c = d & 0x1FFF;
    let b = bank[(c >> 12) as usize] as u32;
    TileInfo {
        code: b * 0x1000 + (c & 0xFFF),
        color: ((d >> 6) & 0x7F) as u16,
        cat: ((d >> 15) & 1) as u8,
    }
}

/// Mot de tuile texte System 16B.
pub fn text16b(d: u16, bank: [u8; 2]) -> TileInfo {
    let d = d as u32;
    let b = bank[0] as u32;
    TileInfo {
        code: b * 0x1000 + (d & 0x1FF),
        color: ((d >> 9) & 7) as u16,
        cat: ((d >> 15) & 1) as u8,
    }
}

/// Mot de tuile fond System 16B « alternatif » : la couleur commence au bit 5.
pub fn bg16b_alt(d: u16, bank: [u8; 2]) -> TileInfo {
    TileInfo {
        color: (d >> 5) & 0x7F,
        ..bg16b(d, bank)
    }
}

/// Mot de tuile texte System 16B « alternatif » : code sur 8 bits, couleur au bit 8.
pub fn text16b_alt(d: u16, bank: [u8; 2]) -> TileInfo {
    TileInfo {
        code: u32::from(bank[0]) * 0x1000 + u32::from(d & 0xFF),
        color: (d >> 8) & 7,
        cat: ((d >> 15) & 1) as u8,
    }
}

/// Mot de tuile de plan System 18 : 8 banques de 0x400 tuiles.
pub fn bg18(d: u16, banks: &[u8; 8]) -> TileInfo {
    let c = usize::from(d & 0x1FFF);
    TileInfo {
        code: u32::from(banks[c >> 10]) * 0x400 + u32::from(d & 0x3FF),
        color: (d >> 6) & 0x7F,
        cat: ((d >> 15) & 1) as u8,
    }
}

/// Mot de tuile de texte System 18.
pub fn text18(d: u16, banks: &[u8; 8]) -> TileInfo {
    TileInfo {
        code: u32::from(banks[0]) * 0x400 + u32::from(d & 0x1FF),
        color: (d >> 9) & 7,
        cat: ((d >> 15) & 1) as u8,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn alternate_16b_words_move_the_colour_field() {
        let bg = bg16b_alt(0x8FE5, [0, 1]);
        assert_eq!((bg.code, bg.color, bg.cat), (0xFE5, 0x7F, 1));
        let text = text16b_alt(0x8742, [2, 0]);
        assert_eq!((text.code, text.color, text.cat), (0x2042, 7, 1));
    }

    use super::*;

    #[test]
    fn tile_pixel_basic() {
        let mut tiles = [0u8; 48]; // 2 tuiles par tiers de 16
        tiles[0] = 0x80;
        tiles[16] = 0x80;
        assert_eq!(tile_pixel(&tiles, 0, 0, 0), 3);

        let mut tiles2 = [0u8; 48];
        tiles2[32 + 9] = 0x01;
        assert_eq!(tile_pixel(&tiles2, 1, 7, 1), 4);
        assert_eq!(tile_pixel(&tiles2, 3, 7, 1), 4); // code modulo 2
    }

    #[test]
    fn bg16a_decode() {
        let t = bg16a(0x3FFF);
        assert_eq!(t.code, 0x1FFF);
        assert_eq!(t.color, 0x7F);
        assert_eq!(t.cat, 1);
    }

    #[test]
    fn text16a_decode() {
        let t = text16a(0x0F41);
        assert_eq!(t.code, 0x41);
        assert_eq!(t.color, 7);
        assert_eq!(t.cat, 1);
    }

    #[test]
    fn bg16b_decode() {
        let t = bg16b(0x9041, [0, 3]);
        assert_eq!(t.code, 0x3041);
        assert_eq!(t.color, 0x41);
        assert_eq!(t.cat, 1);
    }

    #[test]
    fn text16b_decode() {
        let t = text16b(0x8E05, [2, 1]);
        assert_eq!(t.code, 0x2005);
        assert_eq!(t.color, 7);
        assert_eq!(t.cat, 1);
    }
}
