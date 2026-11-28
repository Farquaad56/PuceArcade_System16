//! Palette System 16 — 2048 entrées, format sBGR BBBB GGGG RRRR.
//! Chaque entrée produit deux couleurs : normale et effet (ombre/surbrillance).

/// Table de niveaux normaux (résistances MAME, NE PAS recalculer)
const NORMAL: [u8; 32] = [
    0, 8, 16, 25, 33, 41, 49, 58, 66, 74, 82, 91, 99, 107, 115, 123, 132, 140, 148, 156, 164, 173,
    181, 189, 197, 206, 214, 222, 230, 239, 247, 255,
];

/// Table de niveaux d'ombre (résistances MAME)
const SHADOW: [u8; 32] = [
    0, 7, 13, 20, 26, 32, 39, 45, 52, 58, 64, 71, 77, 84, 90, 97, 103, 110, 116, 123, 129, 136,
    142, 149, 155, 161, 168, 174, 181, 187, 193, 200,
];

/// Table de niveaux de surbrillance (résistances MAME)
const HILIGHT: [u8; 32] = [
    55, 62, 68, 74, 81, 87, 94, 100, 106, 113, 119, 126, 132, 139, 145, 152, 158, 165, 171, 178,
    184, 191, 197, 203, 210, 216, 223, 229, 235, 242, 248, 255,
];

/// Décode un mot de palette en (couleur normale, couleur effet) en 0x00RRGGBB.
pub fn colors(word: u16) -> (u32, u32) {
    let r = ((word >> 12) & 1) | ((word << 1) & 0x1E);
    let g = ((word >> 13) & 1) | ((word >> 3) & 0x1E);
    let b = ((word >> 14) & 1) | ((word >> 7) & 0x1E);

    let normal = pack(NORMAL[r as usize], NORMAL[g as usize], NORMAL[b as usize]);

    // Bit 15 : 0 = ombre, 1 = surbrillance
    let (er, eg, eb) = if word & 0x8000 != 0 {
        (
            HILIGHT[r as usize],
            HILIGHT[g as usize],
            HILIGHT[b as usize],
        )
    } else {
        (SHADOW[r as usize], SHADOW[g as usize], SHADOW[b as usize])
    };
    let effect = pack(er, eg, eb);

    (normal, effect)
}

/// Construit la LUT complète de 4096 entrées (2048 normales + 2048 effets).
pub fn build_lut(paletteram: &[u16]) -> Vec<u32> {
    let mut lut = vec![0; 4096];
    for i in 0..2048 {
        let (normal, effect) = colors(paletteram[i]);
        lut[i] = normal;
        lut[2048 + i] = effect;
    }
    lut
}

fn pack(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_black() {
        assert_eq!(colors(0x0000), (0x000000, 0x000000));
    }

    #[test]
    fn colors_hilight_bit_set() {
        // Bit 15 set -> hilight effect on black base
        assert_eq!(colors(0x8000), (0x000000, 0x373737));
    }

    #[test]
    fn colors_red_max() {
        // r=30, g=0, b=0 -> normal=(247,0,0), shadow effect=(193,0,0)
        assert_eq!(colors(0x000F), (0xF70000, 0xC10000));
    }

    #[test]
    fn colors_r_min() {
        // r=1 -> normal=(8,0,0), shadow effect=(7,0,0)
        assert_eq!(colors(0x1000), (0x080000, 0x070000));
    }

    #[test]
    fn colors_white() {
        // All channels max -> normal=white, shadow effect=(200,200,200)
        assert_eq!(colors(0x7FFF), (0xFFFFFF, 0xC8C8C8));
    }

    #[test]
    fn build_lut_size() {
        let ram = vec![0u16; 2048];
        let lut = build_lut(&ram);
        assert_eq!(lut.len(), 4096);
    }

    #[test]
    fn build_lut_entries() {
        let mut ram = vec![0u16; 2048];
        ram[0] = 0x7FFF; // white
        let lut = build_lut(&ram);
        assert_eq!(lut[0], 0xFFFFFF); // normal white
        assert_eq!(lut[2048], 0xC8C8C8); // shadow effect of white
    }
}
