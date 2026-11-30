// license:BSD-3-Clause
// copyright-holders:David Haywood
//! Couleurs (ref/mame-video/315_5124.cpp). La System 18 n'utilise que les teintes normales.

const LEVEL: [u32; 15] = [
    0, 29, 52, 70, 87, 101, 116, 130, 144, 158, 172, 187, 206, 228, 255,
];

/// Mot CRAM `0000 BBB0 GGG0 RRR0` vers 0x00RRGGBB.
fn rgb(word: u16) -> u32 {
    let level = |shift: u16| LEVEL[usize::from((word >> shift) & 7) << 1];
    (level(1) << 16) | (level(5) << 8) | level(9)
}

pub(crate) fn colors(cram: &[u16]) -> [u32; 64] {
    std::array::from_fn(|i| cram.get(i).map_or(0, |&word| rgb(word)))
}
