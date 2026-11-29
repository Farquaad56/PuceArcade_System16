//! s16-mcs48 — uPD7751 (MCS-48 family) CPU core for Sega System 16A sound board.
//! Port of MAME's mcs48.cpp (non-UPI41 variant). Checked against it by tests/mame_golden.rs.
#![forbid(unsafe_code)]

pub mod exec;
pub mod i8243;
pub mod irq;
pub mod ops_alu;
pub mod ops_io;
pub mod ops_jump;
pub mod ops_mov;
pub mod state;

pub use state::{Mcs48, Mcs48Bus};

#[cfg(test)]
mod tests;
