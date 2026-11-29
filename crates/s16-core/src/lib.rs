//! s16-core — voir docs/ARCHITECTURE.md et les cartes tasks/.
#![forbid(unsafe_code)]

pub mod machine;

#[cfg(test)]
mod testutil;

#[cfg(test)]
mod smoke {
    #[test]
    fn it_builds() {}
}
