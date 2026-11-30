//! s16-bus — voir docs/ARCHITECTURE.md et les cartes tasks/.
#![forbid(unsafe_code)]

pub mod cipher;
pub mod compare5250;
pub mod fd1089;
pub mod fd1094;
#[rustfmt::skip]
mod fd1094_core;
#[rustfmt::skip]
mod fd1089_tables;
pub mod i8255;
pub mod io16a;
pub mod io16b;
pub mod io18;
pub mod io5296;
pub mod mainbus;
pub mod map16a;
pub mod map16b;
pub mod map18;
pub mod mapper5195;
pub mod math5797;
pub mod mc8123;
pub mod mcs51;
pub mod rf5c68;
pub mod sample_chip;
pub mod sound16a;
pub mod sound16b;
pub mod sound18;
pub mod soundboard;
pub mod special_io;
pub mod upd7751;

#[cfg(test)]
mod smoke {
    #[test]
    fn it_builds() {}
}
