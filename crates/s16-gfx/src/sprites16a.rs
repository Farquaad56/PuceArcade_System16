// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Sprites System 16A — port de sega16sp.cpp `sega_sys16a_sprite_device::draw`.
//!
//! Format sprite : 8 mots, 128 sprites max.
//! +0 bottom/top, +1 xpos, +2 pitch, +3 adresse/retournement, +4 couleur/banque/priorité.
//! Pixels 0 et 15 transparents ; un dernier pixel de groupe à 15 termine la ligne.
//! PORT-NOTE : le mot de travail data[7] de MAME est une variable locale ; une ligne est
//! abandonnée après 512 pixels (MAME bouclerait sans fin sur une ROM sans pixel 15, et
//! rien au-delà n'est visible).
//! Écran retourné : bloc « adjust positions », origine retournée (-189, -1).

use s16_common::video::{HEIGHT, WIDTH};

/// Origine locale 16A : set_local_origin(189, -1, -189, -1).
const SPRITE_OX: i32 = 189;
const SPRITE_OX_FLIPPED: i32 = -189;
const SPRITE_OY: i32 = -1;
const BANK_SIZE: usize = 0x8000;

/// Dessine une ligne de sprite à partir de `addr` (bit 15 : lecture à l'envers).
fn draw_line(row: &mut [u16], data: &[u16], addr: u16, start: (i32, i32), colpri: u16) {
    let (xpos, xdelta) = start;
    let origin = if xdelta < 0 {
        SPRITE_OX_FLIPPED
    } else {
        SPRITE_OX
    };
    let flipped = addr & 0x8000 != 0;
    // mot précédent (ou suivant) : l'adresse est avancée avant chaque lecture
    let step: u16 = if flipped { 0xffff } else { 1 };
    let mut current = addr.wrapping_sub(step);
    let mut x = xpos;
    while (xpos - x) & 0x1ff != 1 && (x - xpos).abs() <= 512 {
        current = current.wrapping_add(step);
        let pixels = data[usize::from(current & 0x7fff)];
        let mut pix = 0;
        for nibble in 0..4 {
            let shift = if flipped { 4 * nibble } else { 12 - 4 * nibble };
            pix = (pixels >> shift) & 0x0f;
            let screen_x = x - origin;
            if pix != 0 && pix != 15 && (0..WIDTH as i32).contains(&screen_x) {
                row[screen_x as usize] = colpri | pix;
            }
            x += xdelta;
        }
        if pix == 15 {
            break;
        }
    }
}

/// Dessine tous les sprites sur le tampon écran.
/// `buf` : tampon 320x224 en u16 (0xFFFF = vide).
/// `spriteram` : RAM sprite (mots u16, 8 mots par sprite).
/// `rom` : ROM sprite (mots u16).
/// `banks` : table de mappage des banques (identité pour 16A).
pub fn draw_sprites_16a(
    buf: &mut [u16],
    spriteram: &[u16],
    rom: &[u16],
    banks: &[u8; 16],
    flip: bool,
) {
    let numbanks = rom.len() / BANK_SIZE;
    if numbanks == 0 {
        return;
    }
    for data in spriteram.as_chunks::<8>().0 {
        let mut bottom = i32::from(data[0] >> 8);
        if bottom > 0xf0 {
            break;
        }
        let mut top = i32::from(data[0] & 0xff);
        let mut xpos = i32::from(data[1] & 0x1ff);
        let pitch = data[2]; // pitch signé : l'addition modulo 65536 suffit
        let mut addr = data[3];
        let colpri = (((data[4] >> 8) & 0x3f) << 4) | ((data[4] & 0x3) << 10);
        let bank = banks[usize::from((data[4] >> 4) & 0x7)];
        if top >= bottom || bank == 255 {
            continue;
        }
        let start = BANK_SIZE * (usize::from(bank) % numbanks);
        let bank_data = &rom[start..start + BANK_SIZE];
        let mut xdelta = 1;
        if flip {
            (top, bottom) = (224 - bottom, 224 - top);
            xpos = 320 - xpos;
            xdelta = -1;
        }

        for y in top..bottom {
            addr = addr.wrapping_add(pitch);
            let screen_y = y - SPRITE_OY;
            if (0..HEIGHT as i32).contains(&screen_y) {
                let row = &mut buf[screen_y as usize * WIDTH..][..WIDTH];
                draw_line(row, bank_data, addr, (xpos, xdelta), colpri);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_buf() -> Vec<u16> {
        vec![0xFFFF; 320 * 224]
    }

    #[test]
    fn flipped_screen_draws_leftwards_with_flipped_origin() {
        let mut buf = make_buf();
        let spriteram = [0x0200, 0x00BD, 0x0001, 0x0000, 0x0102, 0, 0, 0];
        let mut rom = vec![0u16; BANK_SIZE];
        rom[1] = 0x123F;
        draw_sprites_16a(&mut buf, &spriteram, &rom, &[0u8; 16], true);
        // lignes 222..223 retournées -> écran 223 et 224 (hors champ) ;
        // x = 320 - 189 = 131 -> colonne 131 + 189 = 320, vers la gauche
        let row = &buf[223 * 320..];
        assert_eq!([row[319], row[318], row[317]], [0x0812, 0x0813, 0xFFFF]);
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
        draw_sprites_16a(&mut buf, &spriteram, &rom, &banks, false);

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
        draw_sprites_16a(&mut buf, &spriteram, &rom, &banks, false);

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
        draw_sprites_16a(&mut buf, &spriteram, &rom, &banks, false);

        // Lecture inversée : quartets du poids faible au poids fort
        // Mot 0xFEDC -> pixels C,D,E,F (F=terminator)
        let row_start = 320;
        assert_eq!(buf[row_start], 0x081C); // pix C
        assert_eq!(buf[row_start + 1], 0x081D); // pix D
        assert_eq!(buf[row_start + 2], 0x081E); // pix E
        assert_eq!(buf[row_start + 3], 0xFFFF); // F=terminator
    }
}
