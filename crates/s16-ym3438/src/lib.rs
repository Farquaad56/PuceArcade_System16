//! YM3438 (OPN2) : port de ymfm (Aaron Giles, licence BSD 3 clauses).
//! Le moteur FM est celui de s16-ym2151, adapté aux registres OPN2.
#![forbid(unsafe_code)]

pub mod clocked;
pub mod fm_channel;
pub mod fm_engine;
pub mod fm_operator;
mod opn_phase;
pub mod opn_regs;
mod opn_regs_ops;
mod serde_arr;
pub mod ym3438;

pub use s16_ym2151::{common, fm_tables};

#[cfg(test)]
mod engine_tests;
