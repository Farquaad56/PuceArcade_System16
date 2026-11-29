//! s16-cart : romsets, sources de fichiers, régions, configuration.
#![forbid(unsafe_code)]

pub mod catalog;
#[rustfmt::skip]
pub mod catalog_data;
pub mod config;
pub mod dips;
#[rustfmt::skip]
pub mod dips_data;
pub mod error;
pub mod game;
pub mod regions;
pub mod romset;
pub mod romsets_data;
pub mod source;
