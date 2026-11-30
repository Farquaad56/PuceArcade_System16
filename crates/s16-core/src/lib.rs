//! s16-core — voir docs/ARCHITECTURE.md et les cartes tasks/.
#![forbid(unsafe_code)]

// Public API re-exports (T403)
pub use s16_cart::config::Config;
pub use s16_cart::game::{load_game, Game};
pub use s16_common::clock::AUDIO_HZ;
pub use s16_common::input::{Dips, InputState};
pub use s16_common::video::Framebuffer;

/// System 16A frame rate (Hz).
pub const FRAME_HZ: f64 = 60.0;

pub mod board16b;
pub mod board18;
pub mod controls;
pub mod debug;
pub mod host68k;
pub mod hw;
pub mod machine;
pub mod mcu;
pub mod mcu16a;
pub mod mcu_sim;
pub mod sched;
pub mod state;
#[cfg(test)]
mod state18_tests;
mod state_hw;
/// Jeu synthétique, public pour les tests d'intégration et ceux de s16-gui.
pub mod testutil;
pub mod vblank;
mod video18;

#[cfg(test)]
mod smoke {
    #[test]
    fn it_builds() {}
}
