//! Sega VDP CRAM to RGB color conversion
//!
//! CRAM word format: bits 1-3 = R, bits 5-7 = G, bits 9-11 = B (3 bits each)
//! Each component is looked up in the non-linear LEVEL table.

const LEVEL: [u8; 15] = [
    0, 29, 52, 70, 87, 101, 116, 130, 144, 158, 172, 187, 206, 228, 255,
];

/// Convert a single CRAM word to RGB color (0xRRGGBB)
fn cram_word_to_color(word: u16) -> u32 {
    // Extract 3-bit component values from CRAM word
    let r = ((word & 0x0E) >> 1) as usize; // bits 1-3
    let g = ((word & 0xE0) >> 5) as usize; // bits 5-7
    let b = ((word & 0xE00) >> 9) as usize; // bits 9-11

    // Look up in LEVEL table (index = value * 2)
    let r_val = LEVEL[r * 2] as u32;
    let g_val = LEVEL[g * 2] as u32;
    let b_val = LEVEL[b * 2] as u32;

    (r_val << 16) | (g_val << 8) | b_val
}

/// Convert all 64 CRAM entries to RGB colors
pub fn cram_to_colors(cram: &[u16]) -> [u32; 64] {
    let mut colors = [0u32; 64];
    for i in 0..64 {
        if i < cram.len() {
            colors[i] = cram_word_to_color(cram[i]);
        }
    }
    colors
}
