//! s16-mcs48 — uPD7751 (MCS-48 family) CPU core for Sega System 16A sound board.
#![forbid(unsafe_code)]

pub mod exec;
pub mod ops_alu;
pub mod ops_jump;
pub mod ops_mov;
pub mod state;

#[cfg(test)]
mod tests;
