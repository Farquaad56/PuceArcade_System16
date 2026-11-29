// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Sprites System 16B avec zoom — port de sega16sp.cpp `sega_sys16b_sprite_device::draw`.
//!
//! 8 mots par sprite : +0 bas/haut, +1 x, +2 fin/caché/retournement/pitch, +3 adresse,
//! +4 banque/priorité/couleur, +5 zooms (vertical bits 5-9, horizontal bits 0-4).
//!
//! PORT-NOTE : la RAM sprite n'est pas modifiée ; l'accumulateur de zoom vertical
//! (data[5] bits 10-15) et l'adresse de travail (data[7]) sont des variables locales.
//! Écran retourné : T800.

use s16_common::video::{HEIGHT, WIDTH};

/// Origine locale 16B : set_local_origin(184, 0).
const SPRITE_OX: i32 = 184;
/// Taille d'une banque, en mots.
const BANK_SIZE: usize = 0x1_0000;
/// Carte 171-5358 (255 : sprite ignoré).
pub const SPRITE_BANKS_5358: [u8; 16] = [
    0, 255, 255, 255, 255, 255, 255, 3, 255, 255, 255, 2, 255, 1, 0, 255,
];
/// Identité (171-5521).
pub const SPRITE_BANKS_ID: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Paramètres d'une ligne de sprite.
#[derive(Clone, Copy)]
struct Line {
    addr: u16,
    xpos: i32,
    flip: bool,
    hzoom: u32,
    colpri: u16,
}

/// Dessine une ligne : 4 pixels par mot, certains sautés par le zoom horizontal.
fn draw_line(row: &mut [u16], bank: &[u16], line: Line) {
    // mot précédent (ou suivant) : l'adresse est avancée avant chaque lecture
    let step: u16 = if line.flip { 0xFFFF } else { 1 };
    let mut current = line.addr.wrapping_sub(step);
    let mut x = line.xpos;
    // accumulateur initial, vérifié par MAME sur la carte réelle
    let mut xacc = 4 * line.hzoom;
    while (line.xpos - x) & 0x1FF != 1 {
        current = current.wrapping_add(step);
        let pixels = bank.get(usize::from(current)).copied().unwrap_or(0xFFFF);
        let mut pix = 0;
        for nibble in 0..4 {
            let shift = if line.flip {
                4 * nibble
            } else {
                12 - 4 * nibble
            };
            pix = (pixels >> shift) & 0x0F;
            xacc = (xacc & 0x3F) + line.hzoom;
            if xacc < 0x40 {
                let screen_x = x - SPRITE_OX;
                if pix != 0 && pix != 15 && (0..WIDTH as i32).contains(&screen_x) {
                    row[screen_x as usize] = line.colpri | pix;
                }
                x += 1;
            }
        }
        if pix == 15 {
            break;
        }
    }
}

/// Dessine les lignes d'un sprite visible (zoom vertical compris).
fn draw_sprite(buf: &mut [u16], data: &[u16; 8], bank: &[u16]) {
    let bottom = i32::from(data[0] >> 8);
    let top = i32::from(data[0] & 0xFF);
    // pitch signé sur 8 bits, additionné modulo 65536
    let pitch = i16::from(data[2] as u8 as i8) as u16;
    let vzoom = (data[5] >> 5) & 0x1F;
    let mut line = Line {
        addr: data[3],
        xpos: i32::from(data[1] & 0x1FF),
        flip: data[2] & 0x100 != 0,
        hzoom: u32::from(data[5] & 0x1F),
        colpri: ((data[4] & 0xFF) << 4) | (((data[1] >> 9) & 0xF) << 12),
    };
    let mut zacc: u16 = 0;
    for y in top..bottom {
        line.addr = line.addr.wrapping_add(pitch);
        // retenue de l'accumulateur : une ligne de plus est sautée
        zacc = zacc.wrapping_add(vzoom << 10);
        if zacc & 0x8000 != 0 {
            line.addr = line.addr.wrapping_add(pitch);
            zacc &= !0x8000;
        }
        if (0..HEIGHT as i32).contains(&y) {
            draw_line(&mut buf[y as usize * WIDTH..][..WIDTH], bank, line);
        }
    }
}

/// Dessine tous les sprites sur le tampon écran (320x224, 0xFFFF = vide).
pub fn draw_sprites_16b(buf: &mut [u16], spriteram: &[u16], rom: &[u16], banks: &[u8; 16]) {
    let numbanks = rom.len() / BANK_SIZE;
    if numbanks == 0 {
        return;
    }
    for data in spriteram.as_chunks::<8>().0 {
        if data[2] & 0x8000 != 0 {
            break;
        }
        let hidden = data[2] & 0x4000 != 0;
        let bank = banks[usize::from((data[4] >> 8) & 0xF)];
        if hidden || (data[0] & 0xFF) >= (data[0] >> 8) || bank == 255 {
            continue;
        }
        let start = BANK_SIZE * (usize::from(bank) % numbanks);
        draw_sprite(buf, data, &rom[start..start + BANK_SIZE]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X0: u16 = SPRITE_OX as u16;

    fn draw(spriteram: &[u16], rom: &[u16], banks: &[u8; 16]) -> Vec<u16> {
        let mut buf = vec![0xFFFF; WIDTH * HEIGHT];
        draw_sprites_16b(&mut buf, spriteram, rom, banks);
        buf
    }

    /// Sprite d'une ligne (ligne 0), pitch 1, couleur 1, priorité 3.
    fn one_line() -> [u16; 8] {
        [0x0100, X0, 1, 0, 0x00C1, 0, 0, 0]
    }

    fn rom_with(words: &[(usize, u16)]) -> Vec<u16> {
        let mut rom = vec![0xFFFF; BANK_SIZE];
        for &(a, w) in words {
            rom[a] = w;
        }
        rom
    }

    fn pens(buf: &[u16], row: usize, count: usize) -> Vec<u16> {
        buf[row * WIDTH..][..count]
            .iter()
            .map(|&p| if p == 0xFFFF { 0 } else { p & 0xF })
            .collect()
    }

    #[test]
    fn full_size_and_colour_priority() {
        let rom = rom_with(&[(1, 0x1234)]);
        let buf = draw(&one_line(), &rom, &SPRITE_BANKS_ID);
        assert_eq!(pens(&buf, 0, 5), [1, 2, 3, 4, 0]);
        assert_eq!(buf[0], 0x0C11);
        assert_eq!(pens(&buf, 1, 1), [0]);
    }

    #[test]
    fn end_and_hide_bits() {
        let rom = rom_with(&[(1, 0x123F)]);
        let mut ram = [one_line(), one_line()].concat();
        ram[2] |= 0x4000;
        assert_eq!(pens(&draw(&ram, &rom, &SPRITE_BANKS_ID), 0, 1), [1]);
        ram[10] |= 0x4000;
        assert_eq!(pens(&draw(&ram, &rom, &SPRITE_BANKS_ID), 0, 1), [0]);
        ram[10] = 1;
        ram[2] = 0x8001;
        assert_eq!(pens(&draw(&ram, &rom, &SPRITE_BANKS_ID), 0, 1), [0]);
    }

    #[test]
    fn horizontal_zoom_skips_pixels() {
        let rom = rom_with(&[(1, 0x1234), (2, 0x567F)]);
        let mut sprite = one_line();
        sprite[5] = 0x10;
        let buf = draw(&sprite, &rom, &SPRITE_BANKS_ID);
        // le 4e pixel du premier mot est sauté, les suivants sont contigus
        assert_eq!(pens(&buf, 0, 5), [1, 2, 3, 5, 6]);
    }

    #[test]
    fn flipped_reads_backwards() {
        let rom = rom_with(&[(0x10, 0xF321)]);
        let mut sprite = one_line();
        sprite[2] = 0x0100 | 1;
        sprite[3] = 0x0F; // adresse + pitch = 0x10
        let buf = draw(&sprite, &rom, &SPRITE_BANKS_ID);
        assert_eq!(pens(&buf, 0, 4), [1, 2, 3, 0]);
    }

    #[test]
    fn vertical_zoom_and_negative_pitch() {
        let rom = rom_with(&[(1, 0x111F), (2, 0x222F), (3, 0x333F), (4, 0x444F)]);
        let mut sprite = one_line();
        sprite[0] = 0x0300;
        // zoom vertical 0x10 : une ligne sur deux est sautée en plus (lignes 1, 3, 4)
        sprite[5] = 0x10 << 5;
        let buf = draw(&sprite, &rom, &SPRITE_BANKS_ID);
        let first = |r| pens(&buf, r, 1)[0];
        assert_eq!([first(0), first(1), first(2)], [1, 3, 4]);
        sprite[5] = 0;
        sprite[2] = 0xFF; // pitch -1
        sprite[3] = 4;
        let buf = draw(&sprite, &rom, &SPRITE_BANKS_ID);
        let first = |r| pens(&buf, r, 1)[0];
        assert_eq!([first(0), first(1), first(2)], [3, 2, 1]);
    }

    #[test]
    fn invalid_bank_is_skipped() {
        let rom = rom_with(&[(1, 0x123F)]);
        let mut sprite = one_line();
        sprite[4] = 0x01C1; // banque 1 : 255 sur la 5358
        assert_eq!(pens(&draw(&sprite, &rom, &SPRITE_BANKS_5358), 0, 1), [0]);
        sprite[4] = 0x0EC1; // banque 14 -> 0
        assert_eq!(pens(&draw(&sprite, &rom, &SPRITE_BANKS_5358), 0, 1), [1]);
    }
}
