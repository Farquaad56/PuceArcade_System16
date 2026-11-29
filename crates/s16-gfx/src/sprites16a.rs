//! Sprites System 16A — port de sega16sp.cpp::draw (sans écran retourné).
//!
//! Format sprite : 8 mots, 128 sprites max.
//! Offsets : +0 bottom/top, +2 xpos, +4 pitch, +6 addr/bank, +8 colpri/prio.
//! OX = 189, OY = -1 (16A). Pixels 0 et 15 transparents ; pixel 15 termine la ligne.

const SPRITE_OX: i32 = 189;
const SPRITE_OY: i32 = -1;
const BANK_SIZE: usize = 0x8000;

/// Dessine tous les sprites sur le tampon écran.
/// `buf` : tampon 320x224 en u16 (0xFFFF = vide).
/// `spriteram` : RAM sprite (mots u16, 8 mots par sprite).
/// `rom` : ROM sprite (mots u16).
/// `banks` : table de mappage des banques (identité pour 16A).
pub fn draw_sprites_16a(buf: &mut [u16], spriteram: &[u16], rom: &[u16], banks: &[u8; 16]) {
    let width = 320;
    let height = 224;

    // Parcours des sprites (8 mots chacun)
    let mut offset = 0;
    while offset + 5 < spriteram.len() {
        let word0 = spriteram[offset];
        if (word0 >> 8) > 0xF0 {
            break;
        }

        let bottom = (word0 >> 8) as i32;
        let top = (word0 & 0xFF) as i32;
        let word1 = spriteram[offset + 1];
        let xpos = (word1 & 0x1FF) as i32;
        let pitch_word: i16 = spriteram[offset + 2] as i16;
        let pitch = pitch_word as i32;
        let addr_word = spriteram[offset + 3];
        let colpri_word = spriteram[offset + 4];

        // PORT-NOTE : mot 7 de travail de MAME devient variable locale `work_addr`
        let mut line_addr = addr_word;

        // Extraction couleur/priorité/banque
        let color = (colpri_word >> 8) & 0x3F;
        let priority = colpri_word & 0x3;
        let bank_idx = ((colpri_word >> 4) & 0x7) as usize;

        if top >= bottom {
            offset += 8;
            continue;
        }

        let bank = banks[bank_idx] as usize;
        let sprite_base = &rom[BANK_SIZE * bank..];

        // Boucle sur les lignes du sprite
        for y in top..bottom {
            line_addr = line_addr.wrapping_add(pitch as u16);

            // Conversion coordonnées écran
            let screen_y = y - SPRITE_OY;
            if screen_y < 0 || screen_y >= height {
                continue;
            }

            let row_start = (screen_y as usize) * width;

            // PORT-NOTE : MAME's data[7] reset at start of each line
            let mut work_addr = if line_addr & 0x8000 == 0 {
                line_addr - 1
            } else {
                line_addr + 1
            };

            // Boucle sur les pixels de la ligne
            let mut x = xpos;
            loop {
                let pixels_word;
                if line_addr & 0x8000 == 0 {
                    // Non-flipped: pre-increment work address
                    work_addr += 1;
                    pixels_word = sprite_base[(work_addr & 0x7FFF) as usize];

                    // Draw high-to-low nibbles
                    let pix0 = (pixels_word >> 12) & 0xF;
                    let pix1 = (pixels_word >> 8) & 0xF;
                    let pix2 = (pixels_word >> 4) & 0xF;
                    let pix3 = pixels_word & 0xF;

                    let screen_x = x - SPRITE_OX;
                    if !(screen_x < 0 || screen_x >= width as i32) && pix0 != 0 && pix0 != 15 {
                        buf[row_start + screen_x as usize] =
                            ((color << 4) | (priority << 10)) | pix0;
                    }
                    x += 1;

                    let screen_x = x - SPRITE_OX;
                    if !(screen_x < 0 || screen_x >= width as i32) && pix1 != 0 && pix1 != 15 {
                        buf[row_start + screen_x as usize] =
                            ((color << 4) | (priority << 10)) | pix1;
                    }
                    x += 1;

                    let screen_x = x - SPRITE_OX;
                    if !(screen_x < 0 || screen_x >= width as i32) && pix2 != 0 && pix2 != 15 {
                        buf[row_start + screen_x as usize] =
                            ((color << 4) | (priority << 10)) | pix2;
                    }
                    x += 1;

                    let screen_x = x - SPRITE_OX;
                    if !(screen_x < 0 || screen_x >= width as i32) && pix3 != 0 && pix3 != 15 {
                        buf[row_start + screen_x as usize] =
                            ((color << 4) | (priority << 10)) | pix3;
                    }
                    x += 1;

                    // Pixel 15 termine la ligne
                    if pix3 == 15 {
                        break;
                    }
                } else {
                    // Flipped: pre-decrement work address
                    work_addr -= 1;
                    pixels_word = sprite_base[(work_addr & 0x7FFF) as usize];

                    // Draw low-to-high nibbles
                    let pix0 = pixels_word & 0xF;
                    let pix1 = (pixels_word >> 4) & 0xF;
                    let pix2 = (pixels_word >> 8) & 0xF;
                    let pix3 = (pixels_word >> 12) & 0xF;

                    let screen_x = x - SPRITE_OX;
                    if !(screen_x < 0 || screen_x >= width as i32) && pix0 != 0 && pix0 != 15 {
                        buf[row_start + screen_x as usize] =
                            ((color << 4) | (priority << 10)) | pix0;
                    }
                    x += 1;

                    let screen_x = x - SPRITE_OX;
                    if !(screen_x < 0 || screen_x >= width as i32) && pix1 != 0 && pix1 != 15 {
                        buf[row_start + screen_x as usize] =
                            ((color << 4) | (priority << 10)) | pix1;
                    }
                    x += 1;

                    let screen_x = x - SPRITE_OX;
                    if !(screen_x < 0 || screen_x >= width as i32) && pix2 != 0 && pix2 != 15 {
                        buf[row_start + screen_x as usize] =
                            ((color << 4) | (priority << 10)) | pix2;
                    }
                    x += 1;

                    let screen_x = x - SPRITE_OX;
                    if !(screen_x < 0 || screen_x >= width as i32) && pix3 != 0 && pix3 != 15 {
                        buf[row_start + screen_x as usize] =
                            ((color << 4) | (priority << 10)) | pix3;
                    }
                    x += 1;

                    // Pixel 15 termine la ligne
                    if pix3 == 15 {
                        break;
                    }
                }
            }
        }
        offset += 8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_buf() -> Vec<u16> {
        vec![0xFFFF; 320 * 224]
    }

    #[test]
    fn sprite_basic_draw() {
        let mut buf = make_buf();
        // Sprite : top=0, bottom=2, xpos=189, pitch=1, addr=0, color=1, priority=2, bank=0
        let spriteram: Vec<u16> = vec![
            0x0200, // bottom=2, top=0
            0x00BD, // xpos=189 (0xBD)
            0x0001, // pitch=1
            0x0000, // addr=0
            0x0102, // color=1, priority=2, bank=0
            0x0000, // work (ignored)
            0x0000, // unused
            0x0000, // unused
        ];

        // ROM : mot à l'adresse 1 contient les pixels 1,2,3,F(terminator)
        let mut rom = vec![0u16; BANK_SIZE];
        rom[1] = 0x123F;

        let banks = [0u8; 16];
        draw_sprites_16a(&mut buf, &spriteram, &rom, &banks);

        // Ligne écran y=1 (sprite top scanline 0) : pixels 0..3
        let row_start = 320;
        assert_eq!(buf[row_start], 0x0811); // colpri | pix1
        assert_eq!(buf[row_start + 1], 0x0812); // colpri | pix2
        assert_eq!(buf[row_start + 2], 0x0813); // colpri | pix3
        assert_eq!(buf[row_start + 3], 0xFFFF); // vide (terminator)
    }

    #[test]
    fn sprite_list_terminates() {
        let mut buf = make_buf();
        // Sprite avec bottom > 0xF0 termine la liste
        let spriteram: Vec<u16> = vec![
            0xF100, // bottom=0xF1 -> fin de liste
            0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000,
        ];

        let rom = vec![0u16; BANK_SIZE];
        let banks = [0u8; 16];
        draw_sprites_16a(&mut buf, &spriteram, &rom, &banks);

        // Aucun pixel dessiné
        assert_eq!(buf[0], 0xFFFF);
    }

    #[test]
    fn sprite_reversed_reading() {
        let mut buf = make_buf();
        // Sprite avec bit 15 de l'adresse : lecture inversée
        let spriteram: Vec<u16> = vec![
            0x0200, // bottom=2, top=0
            0x00BD, // xpos=189
            0x0000, // pitch=0 (stay on same line)
            0x8000, // addr avec bit 15 -> lecture inversée
            0x0102, // color=1, priority=2, bank=0
            0x0000, 0x0000, 0x0000,
        ];

        let mut rom = vec![0u16; BANK_SIZE];
        rom[0] = 0xFEDC; // pixels F,E,D,C (lecture inversée : C,D,E,F)

        let banks = [0u8; 16];
        draw_sprites_16a(&mut buf, &spriteram, &rom, &banks);

        // Lecture inversée : quartets du poids faible au poids fort
        // Mot 0xFEDC -> pixels C,D,E,F (F=terminator)
        let row_start = 320;
        assert_eq!(buf[row_start], 0x081C); // pix C
        assert_eq!(buf[row_start + 1], 0x081D); // pix D
        assert_eq!(buf[row_start + 2], 0x081E); // pix E
        assert_eq!(buf[row_start + 3], 0xFFFF); // F=terminator
    }
}
