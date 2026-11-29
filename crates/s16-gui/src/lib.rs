//! s16-gui — frontal JAMMA (cartes T600 à T606).
#![forbid(unsafe_code)]

pub mod board;
pub mod debug;
pub mod debug_video;
pub mod driver;
pub mod inputs;

pub use board::S16Board;
pub use driver::S16Driver;
