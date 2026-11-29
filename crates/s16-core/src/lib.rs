//! s16-core — voir docs/ARCHITECTURE.md et les cartes tasks/.
#![forbid(unsafe_code)]

pub mod host68k;
pub mod machine;
pub mod sched;
/// Jeu synthétique, public pour les tests d'intégration et ceux de s16-gui.
pub mod testutil;
pub mod vblank;

#[cfg(test)]
mod smoke {
    #[test]
    fn it_builds() {}
}
