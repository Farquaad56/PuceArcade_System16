//! s16-gfx — voir docs/ARCHITECTURE.md et les cartes tasks/.
#![forbid(unsafe_code)]

pub mod layer;
pub mod mem;
pub mod palette;
pub mod render;
pub mod render18;
pub mod sprites16a;
pub mod sprites16b;
pub mod text;
pub mod tilemap16a;
pub mod tilemap16b;
pub mod tiles;
pub mod virtual_map;

#[cfg(test)]
mod smoke {
    #[test]
    fn it_builds() {}
}
