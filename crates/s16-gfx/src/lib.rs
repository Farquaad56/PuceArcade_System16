//! s16-gfx — voir docs/ARCHITECTURE.md et les cartes tasks/.
#![forbid(unsafe_code)]

pub mod layer;
pub mod mem;
pub mod palette;
pub mod text;
pub mod tiles;

#[cfg(test)]
mod smoke {
    #[test]
    fn it_builds() {}
}
