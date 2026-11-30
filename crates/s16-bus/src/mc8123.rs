// license:BSD-3-Clause
// copyright-holders:Nicola Salmoria, David Widel
//! NEC MC-8123 : Z80 à déchiffrement intégré (processeur son de certaines cartes 16B).
//! Port de ref/mame-sega/mc8123.cpp. Un octet de la clé de 8 Ko, choisi par 12 bits de
//! l'adresse et par le type de lecture (instruction ou donnée), fixe le déchiffrement.

/// Taille de la ROM fixe, seule partie chiffrée : MAME appelle `decode(..., 0x8000)`.
pub const FIXED_ROM: usize = 0x8000;
/// Taille de la clé.
pub const KEY_SIZE: usize = 0x2000;

/// Permutations de bits d'une variante : pour chacune, la source des bits 7 à 0.
type Swaps = [[u8; 8]; 4];

/// `bitswap<8>` de MAME.
fn swap8(val: u8, from: [u8; 8]) -> u8 {
    from.iter().fold(0, |out, &b| (out << 1) | ((val >> b) & 1))
}

/// `BITS(...)` de MAME : masque des bits cités.
const fn m(list: &[u8]) -> u8 {
    let (mut mask, mut i) = (0u8, 0);
    while i < list.len() {
        mask |= 1 << list[i];
        i += 1;
    }
    mask
}

fn bit(val: u8, n: u8) -> bool {
    (val >> n) & 1 != 0
}

/// `val ^= mask` si la condition est vraie.
fn flip(val: &mut u8, when: bool, mask: u8) {
    if when {
        *val ^= mask;
    }
}

const SWAP_0: Swaps = [
    [7, 5, 3, 1, 2, 0, 6, 4],
    [5, 3, 7, 2, 1, 0, 4, 6],
    [0, 3, 4, 6, 7, 1, 5, 2],
    [0, 7, 3, 2, 6, 4, 1, 5],
];

fn type0(val: u8, p: u8, swap: usize) -> u8 {
    let mut v = swap8(val, SWAP_0[swap]);
    let c = bit(p, 3) && bit(v, 7);
    flip(&mut v, c, m(&[5, 3, 0]));
    let c = bit(p, 2) && bit(v, 6);
    flip(&mut v, c, m(&[7, 2, 1]));
    let c = bit(v, 6);
    flip(&mut v, c, m(&[7]));
    let c = bit(p, 1) && bit(v, 7);
    flip(&mut v, c, m(&[6]));
    let c = bit(v, 2);
    flip(&mut v, c, m(&[5, 0]));
    v ^= m(&[4, 3, 1]);
    flip(&mut v, bit(p, 2), m(&[5, 2, 0]));
    flip(&mut v, bit(p, 1), m(&[7, 6]));
    flip(&mut v, bit(p, 0), m(&[5, 0]));
    if bit(p, 0) {
        v = swap8(v, [7, 6, 5, 1, 4, 3, 2, 0]);
    }
    v
}

const SWAP_1A: Swaps = [
    [4, 2, 6, 5, 3, 7, 1, 0],
    [6, 0, 5, 4, 3, 2, 1, 7],
    [2, 3, 6, 1, 4, 0, 7, 5],
    [6, 5, 1, 3, 2, 7, 0, 4],
];

fn type1a(val: u8, p: u8, swap: usize) -> u8 {
    let mut v = swap8(val, SWAP_1A[swap]);
    if bit(p, 2) {
        v = swap8(v, [7, 6, 1, 5, 3, 2, 4, 0]);
    }
    let c = bit(v, 1);
    flip(&mut v, c, m(&[0]));
    let c = bit(v, 6);
    flip(&mut v, c, m(&[3]));
    let c = bit(v, 7);
    flip(&mut v, c, m(&[6, 3]));
    let c = bit(v, 2);
    flip(&mut v, c, m(&[6, 3, 1]));
    let c = bit(v, 4);
    flip(&mut v, c, m(&[7, 6, 2]));
    let c = bit(v, 7) ^ bit(v, 2);
    flip(&mut v, c, m(&[4]));
    v ^= m(&[6, 3, 1, 0]);
    flip(&mut v, bit(p, 3), m(&[7, 2]));
    flip(&mut v, bit(p, 1), m(&[6, 3]));
    if bit(p, 0) {
        v = swap8(v, [7, 6, 1, 4, 3, 2, 5, 0]);
    }
    v
}

const SWAP_1B: Swaps = [
    [1, 0, 3, 2, 5, 6, 4, 7],
    [2, 0, 5, 1, 7, 4, 6, 3],
    [6, 4, 7, 2, 0, 5, 1, 3],
    [7, 1, 3, 6, 0, 2, 5, 4],
];

fn type1b(val: u8, p: u8, swap: usize) -> u8 {
    let mut v = swap8(val, SWAP_1B[swap]);
    let c = bit(v, 2) && bit(v, 0);
    flip(&mut v, c, m(&[7, 4]));
    let c = bit(v, 7);
    flip(&mut v, c, m(&[2]));
    let c = bit(v, 5);
    flip(&mut v, c, m(&[7, 2]));
    let c = bit(v, 1);
    flip(&mut v, c, m(&[5]));
    let c = bit(v, 6);
    flip(&mut v, c, m(&[1]));
    let c = bit(v, 4);
    flip(&mut v, c, m(&[6, 5]));
    let c = bit(v, 0);
    flip(&mut v, c, m(&[6, 2, 1]));
    let c = bit(v, 3);
    flip(&mut v, c, m(&[7, 6, 2, 1, 0]));
    v ^= m(&[6, 4, 0]);
    flip(&mut v, bit(p, 3), m(&[4, 1]));
    flip(&mut v, bit(p, 2), m(&[7, 6, 3, 0]));
    flip(&mut v, bit(p, 1), m(&[4, 3]));
    flip(&mut v, bit(p, 0), m(&[6, 2, 1, 0]));
    v
}

const SWAP_2A: Swaps = [
    [0, 1, 4, 3, 5, 6, 2, 7],
    [6, 3, 0, 5, 7, 4, 1, 2],
    [1, 6, 4, 5, 0, 3, 7, 2],
    [4, 6, 7, 5, 2, 3, 1, 0],
];

fn type2a(val: u8, p: u8, swap: usize) -> u8 {
    let mut v = swap8(val, SWAP_2A[swap]);
    if bit(v, 3) || (bit(p, 1) && bit(v, 2)) {
        v = swap8(v, [6, 0, 7, 4, 3, 2, 1, 5]);
    }
    let c = bit(v, 5);
    flip(&mut v, c, m(&[7]));
    let c = bit(v, 6);
    flip(&mut v, c, m(&[5]));
    let c = bit(v, 0);
    flip(&mut v, c, m(&[6]));
    let c = bit(v, 4);
    flip(&mut v, c, m(&[3, 0]));
    let c = bit(v, 1);
    flip(&mut v, c, m(&[2]));
    v ^= m(&[7, 6, 5, 4, 1]);
    flip(&mut v, bit(p, 2), m(&[4, 3, 2, 1, 0]));
    match (bit(p, 3), bit(p, 0)) {
        (true, true) => swap8(v, [7, 6, 5, 3, 4, 1, 2, 0]),
        (true, false) => swap8(v, [7, 6, 5, 1, 2, 4, 3, 0]),
        (false, true) => swap8(v, [7, 6, 5, 2, 1, 3, 4, 0]),
        (false, false) => v,
    }
}

const SWAP_2B: Swaps = [
    [1, 3, 4, 6, 5, 7, 0, 2],
    [0, 1, 5, 4, 7, 3, 2, 6],
    [3, 5, 4, 1, 6, 2, 0, 7],
    [5, 2, 3, 0, 4, 7, 6, 1],
];

fn type2b(val: u8, p: u8, swap: usize) -> u8 {
    let mut v = swap8(val, SWAP_2B[swap]);
    let c = bit(v, 7) && bit(v, 3);
    flip(&mut v, c, m(&[6, 4, 0]));
    let c = bit(v, 7);
    flip(&mut v, c, m(&[2]));
    let c = bit(v, 5);
    flip(&mut v, c, m(&[7, 3]));
    let c = bit(v, 1);
    flip(&mut v, c, m(&[5]));
    let c = bit(v, 4);
    flip(&mut v, c, m(&[7, 5, 3, 1]));
    let c = bit(v, 7) && bit(v, 5);
    flip(&mut v, c, m(&[4, 0]));
    let c = bit(v, 5) && bit(v, 1);
    flip(&mut v, c, m(&[4, 0]));
    let c = bit(v, 6);
    flip(&mut v, c, m(&[7, 5]));
    let c = bit(v, 3);
    flip(&mut v, c, m(&[7, 6, 5, 1]));
    let c = bit(v, 2);
    flip(&mut v, c, m(&[3, 1]));
    v ^= m(&[7, 3, 2, 1]);
    flip(&mut v, bit(p, 3), m(&[6, 3, 1]));
    flip(&mut v, bit(p, 2), m(&[7, 6, 5, 3, 2, 1]));
    flip(&mut v, bit(p, 1), m(&[7]));
    flip(&mut v, bit(p, 0), m(&[5, 2]));
    v
}

const SWAP_3A: Swaps = [
    [5, 3, 1, 7, 0, 2, 6, 4],
    [3, 1, 2, 5, 4, 7, 0, 6],
    [5, 6, 1, 2, 7, 0, 4, 3],
    [5, 6, 7, 0, 4, 2, 1, 3],
];

fn type3a(val: u8, p: u8, swap: usize) -> u8 {
    let mut v = swap8(val, SWAP_3A[swap]);
    let c = bit(v, 2);
    flip(&mut v, c, m(&[7, 5, 4]));
    let c = bit(v, 3);
    flip(&mut v, c, m(&[0]));
    if bit(p, 0) {
        v = swap8(v, [7, 2, 5, 4, 3, 1, 0, 6]);
    }
    let c = bit(v, 1);
    flip(&mut v, c, m(&[6, 0]));
    let c = bit(v, 3);
    flip(&mut v, c, m(&[4, 2, 1]));
    flip(&mut v, bit(p, 3), m(&[4, 3]));
    if bit(v, 3) {
        v = swap8(v, [5, 6, 7, 4, 3, 2, 1, 0]);
    }
    let c = bit(v, 5);
    flip(&mut v, c, m(&[2, 1]));
    v ^= m(&[6, 5, 4, 3]);
    flip(&mut v, bit(p, 2), m(&[7]));
    flip(&mut v, bit(p, 1), m(&[4]));
    flip(&mut v, bit(p, 0), m(&[0]));
    v
}

const SWAP_3B: Swaps = [
    [3, 7, 5, 4, 0, 6, 2, 1],
    [7, 5, 4, 6, 1, 2, 0, 3],
    [7, 4, 3, 0, 5, 1, 6, 2],
    [2, 6, 4, 1, 3, 7, 0, 5],
];

fn type3b(val: u8, p: u8, swap: usize) -> u8 {
    let mut v = swap8(val, SWAP_3B[swap]);
    let c = bit(v, 2);
    flip(&mut v, c, m(&[7]));
    if bit(v, 7) {
        v = swap8(v, [7, 6, 3, 4, 5, 2, 1, 0]);
    }
    flip(&mut v, bit(p, 3), m(&[7]));
    let c = bit(v, 4);
    flip(&mut v, c, m(&[6]));
    let c = bit(v, 1);
    flip(&mut v, c, m(&[6, 4, 2]));
    let c = bit(v, 7) && bit(v, 6);
    flip(&mut v, c, m(&[1]));
    let c = bit(v, 7);
    flip(&mut v, c, m(&[1]));
    flip(&mut v, bit(p, 3), m(&[7]));
    flip(&mut v, bit(p, 2), m(&[0]));
    if bit(p, 3) {
        v = swap8(v, [4, 6, 3, 2, 5, 0, 1, 7]);
    }
    let c = bit(v, 4);
    flip(&mut v, c, m(&[1]));
    let c = bit(v, 5);
    flip(&mut v, c, m(&[4]));
    let c = bit(v, 7);
    flip(&mut v, c, m(&[2]));
    v ^= m(&[5, 3, 2]);
    flip(&mut v, bit(p, 1), m(&[7]));
    flip(&mut v, bit(p, 0), m(&[3]));
    v
}

/// Octets de clé dont le XOR donne chaque bit (du bit 0 vers le haut) d'une valeur.
fn gather(key: u8, sources: &[&[u8]]) -> u8 {
    sources.iter().enumerate().fold(0, |out, (n, bits)| {
        let one = bits.iter().fold(false, |x, &b| x ^ bit(key, b));
        out | (u8::from(one) << n)
    })
}

/// `decrypt_internal` : `key` est l'octet de clé, `opcode` vrai pour une instruction.
pub fn decrypt_byte(val: u8, key: u8, opcode: bool) -> u8 {
    let key = key ^ 0xFF;
    if key == 0 {
        return val; // valeur spéciale : pas de chiffrement
    }
    let mut kind = gather(key, &[&[0, 2], &[0, 1, 2, 4], &[4, 5]]);
    let swap = usize::from(gather(key, &[&[0, 1], &[2, 3]]));
    let mut param = gather(key, &[&[0], &[0, 2, 3], &[0, 1, 6], &[1, 6, 7]]);
    if !opcode {
        param ^= 1;
        kind ^= 1;
    }
    let cipher = match kind {
        2 => type1a,
        3 => type1b,
        4 => type2a,
        5 => type2b,
        6 => type3a,
        7 => type3b,
        _ => type0,
    };
    cipher(val, param, swap)
}

/// Octet lu à l'adresse `addr` du Z80. L'octet de clé dépend des bits 0xFD57 de l'adresse ;
/// les 4 premiers Ko de la clé servent aux instructions, les 4 suivants aux données.
pub fn decrypt(key: &[u8], addr: u16, val: u8, opcode: bool) -> u8 {
    const BITS: [u8; 12] = [15, 14, 13, 12, 11, 10, 8, 6, 4, 2, 1, 0];
    let table = BITS
        .iter()
        .fold(0, |t, &b| (t << 1) | usize::from((addr >> b) & 1));
    let half = if opcode { 0 } else { 0x1000 };
    let byte = key.get(table | half).copied().unwrap_or(0xFF);
    decrypt_byte(val, byte, opcode)
}

/// Déchiffre la ROM fixe : `rom` reçoit les données en clair ; rend les instructions en clair.
pub fn decode(rom: &mut [u8], key: &[u8]) -> Vec<u8> {
    let mut opcodes = Vec::with_capacity(FIXED_ROM);
    for (addr, byte) in (0..0x8000u16).zip(rom.iter_mut()) {
        opcodes.push(decrypt(key, addr, *byte, true));
        *byte = decrypt(key, addr, *byte, false);
    }
    opcodes
}

#[cfg(test)]
#[path = "mc8123_tests.rs"]
mod tests;
