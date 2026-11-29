// license:BSD-3-Clause
// copyright-holders:Nicola Salmoria, Andreas Naive, Charles MacDonald
//! Déchiffrement des 68000 Hitachi FD1089A / FD1089B, port de ref/mame-sega/fd1089.cpp.
//!
//! Seuls 8 bits de chaque mot de ROM sont chiffrés (masque 0xFC48). La clé dépend de 12 bits de
//! l'adresse vue par le processeur et diffère entre lecture d'instruction et lecture de donnée.
//! Le déchiffrement est fait à la volée : il n'a aucun état.

use s16_cart::game::Game;
use s16_cart::romset::{Fd1089Kind, Protection};

use crate::fd1089_tables::{ADDR_PARAMS, BASE_TABLE, DATA_PARAMS_A};

/// Taille de la clé : 0x1000 octets pour les instructions puis 0x1000 pour les données.
pub const KEY_LEN: usize = 0x2000;

#[derive(Clone, Debug)]
pub struct Fd1089 {
    kind: Fd1089Kind,
    key: Vec<u8>,
}

fn bit(v: u8, n: u8) -> bool {
    v & (1 << n) != 0
}

/// `bitswap<8>` de MAME : `from` liste les bits sources, du bit 7 au bit 0 du résultat.
fn swap(v: u8, from: [u8; 8]) -> u8 {
    from.iter().fold(0, |r, &n| (r << 1) | ((v >> n) & 1))
}

/// Échange des quatre bits de poids faible (les bits 4 à 7 restent en place).
fn swap_low(v: u8, low: [u8; 4]) -> u8 {
    swap(v, [7, 6, 5, 4, low[0], low[1], low[2], low[3]])
}

fn rearrange_key(mut t: u8, opcode: bool) -> u8 {
    if opcode {
        t ^= (1 << 2) | (1 << 3) | (1 << 4);
        if !bit(t, 3) {
            t ^= 1 << 5;
        }
        if bit(t, 7) {
            t ^= 1 << 6;
        }
        t = swap(t, [5, 7, 6, 4, 2, 3, 1, 0]);
        if bit(t, 6) {
            t = swap(t, [7, 6, 5, 3, 2, 4, 1, 0]);
        }
    } else {
        t ^= (1 << 4) | (1 << 5);
        if !bit(t, 3) {
            t ^= 1 << 1;
        }
        t = swap(t, [1, 0, 6, 4, 3, 5, 2, 7]);
        if bit(t, 6) {
            t = swap(t, [7, 6, 2, 4, 5, 3, 1, 0]);
        }
    }
    if bit(t, 6) {
        if bit(t, 5) {
            t ^= 1 << 4;
        }
    } else if !bit(t, 4) {
        t ^= 1 << 5;
    }
    t
}

/// Première moitié, commune aux deux variantes.
fn first_stage(val: u8, table: u8, opcode: bool) -> u8 {
    let (xor, from) = ADDR_PARAMS[usize::from(table >> 4)];
    let mut v = swap(val, from) ^ xor;
    if bit(table, 3) {
        v ^= 0x01;
    }
    if bit(table, 0) {
        v ^= 0xB1;
    }
    if opcode {
        v ^= 0x34;
    } else if bit(table, 6) {
        v ^= 0x01;
    }
    BASE_TABLE[usize::from(v)]
}

/// Les deux conditions sur la table qui distinguent instructions et données.
fn table_flags(table: u8, opcode: bool) -> [bool; 2] {
    if opcode {
        [bit(table, 6) && bit(table, 2), bit(table, 5)]
    } else {
        [!bit(table, 6) && bit(table, 2), bit(table, 4)]
    }
}

fn second_stage_a(mut v: u8, table: u8, opcode: bool) -> u8 {
    let mut family = table & 0x07;
    for flag in table_flags(table, opcode) {
        if flag {
            family ^= 8;
        }
    }
    if bit(table, 0) {
        if bit(v, 0) {
            v ^= 0xC0;
        }
        if !bit(v, 6) ^ bit(v, 4) {
            v = swap_low(v, [1, 0, 2, 3]);
        }
    } else if !bit(v, 6) ^ bit(v, 4) {
        v = swap_low(v, [0, 1, 3, 2]);
    }
    if !bit(v, 6) {
        v = swap_low(v, [2, 3, 0, 1]);
    }
    let (xor, from) = DATA_PARAMS_A[usize::from(family)];
    swap(v ^ xor, from)
}

fn second_stage_b(mut v: u8, table: u8, opcode: bool) -> u8 {
    for flag in table_flags(table, opcode) {
        if flag {
            v ^= 0x01;
        }
    }
    let odd = bit(table, 0) ^ bit(table, 1);
    let (first, second) = if bit(table, 2) {
        ([1, 0, 3, 2], [0, 1, 3, 2])
    } else {
        ([3, 2, 0, 1], [1, 0, 2, 3])
    };
    v = swap_low(v, first);
    if odd {
        v = swap_low(v, second);
    }
    v
}

fn decode(kind: Fd1089Kind, val: u8, key: u8, opcode: bool) -> u8 {
    if key == 0 {
        return val;
    }
    let table = rearrange_key(key, opcode);
    let v = first_stage(val, table, opcode);
    match kind {
        Fd1089Kind::A => second_stage_a(v, table, opcode),
        Fd1089Kind::B => second_stage_b(v, table, opcode),
    }
}

impl Fd1089 {
    /// `None` si la clé n'a pas la bonne taille.
    pub fn new(kind: Fd1089Kind, key: Vec<u8>) -> Option<Self> {
        (key.len() == KEY_LEN).then_some(Self { kind, key })
    }

    /// La puce du jeu, s'il en a une ; la clé est retirée de `game`.
    pub fn for_game(game: &mut Game) -> Option<Self> {
        match game.set.protection {
            Protection::Fd1089(kind) => Self::new(kind, std::mem::take(&mut game.key)),
            Protection::None => None,
        }
    }

    /// Mot `val` lu à l'adresse `addr` du 68000, comme instruction ou comme donnée.
    pub fn decrypt(&self, addr: u32, val: u16, opcode: bool) -> u16 {
        let a = addr as usize;
        let index = ((a & 0x00_0002) >> 1)
            | ((a & 0x00_0008) >> 2)
            | ((a & 0x00_0020) >> 3)
            | ((a & 0x00_0200) >> 6)
            | ((a & 0xFF_0000) >> 12);
        let key = self.key[index + if opcode { 0 } else { 0x1000 }];
        let src = ((val & 0x0008) >> 3) | ((val & 0x0040) >> 5) | ((val & 0xFC00) >> 8);
        let out = u16::from(decode(self.kind, src as u8, key, opcode));
        let out = ((out & 0x01) << 3) | ((out & 0x02) << 5) | ((out & 0xFC) << 8);
        (val & !0xFC48) | out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mame_bitswap_order() {
        assert_eq!(swap(0b0000_0001, [0, 6, 5, 4, 3, 2, 1, 7]), 0b1000_0000);
        assert_eq!(swap(0xA5, [7, 6, 5, 4, 3, 2, 1, 0]), 0xA5);
    }

    #[test]
    fn key_zero_leaves_the_word_alone() {
        let chip = Fd1089::new(Fd1089Kind::A, vec![0; KEY_LEN]).unwrap();
        for val in [0, 0x4E71, 0xFFFF] {
            assert_eq!(chip.decrypt(0x1234, val, true), val);
        }
        assert!(Fd1089::new(Fd1089Kind::B, vec![0; 16]).is_none());
    }

    /// Un chiffrement doit être réversible : pour chaque clé, les 256 valeurs restent distinctes.
    #[test]
    fn every_key_is_a_permutation() {
        for kind in [Fd1089Kind::A, Fd1089Kind::B] {
            for opcode in [false, true] {
                for key in 1..=255u8 {
                    let mut seen = [false; 256];
                    for val in 0..=255u8 {
                        seen[usize::from(decode(kind, val, key, opcode))] = true;
                    }
                    assert!(seen.iter().all(|&s| s), "{kind:?} {opcode} {key:#04X}");
                }
            }
        }
    }

    #[test]
    fn only_the_encrypted_bits_change_and_the_spaces_differ() {
        let key: Vec<u8> = (0..KEY_LEN)
            .map(|i| (i / 0x1000 * 0x5A + 0x13) as u8)
            .collect();
        let chip = Fd1089::new(Fd1089Kind::B, key).unwrap();
        let mut differ = false;
        for val in (0..=0xFFFFu16).step_by(257) {
            let (op, data) = (chip.decrypt(0, val, true), chip.decrypt(0, val, false));
            assert_eq!(
                (op & !0xFC48, data & !0xFC48),
                (val & !0xFC48, val & !0xFC48)
            );
            differ |= op != data;
        }
        assert!(differ);
    }
}
