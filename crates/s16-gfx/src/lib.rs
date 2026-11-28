//! s16-gfx — voir docs/ARCHITECTURE.md et les cartes tasks/.
#![forbid(unsafe_code)]

pub mod mem;
pub mod palette;

#[cfg(test)]
mod smoke {
    #[test]
    fn it_builds() {}
}
