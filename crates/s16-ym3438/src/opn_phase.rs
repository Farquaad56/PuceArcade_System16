// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Pas de phase OPN2 (`compute_phase_step`).

use s16_ym2151::common::bitfield;
use s16_ym2151::fm_tables::opn_lfo_pm_phase_adjustment;

use crate::opn_regs::{OpdataCache, OpnRegisters};

impl OpnRegisters {
    pub fn compute_phase_step(
        &self,
        choffs: u32,
        _opoffs: u32,
        cache: &OpdataCache,
        lfo_raw_pm: i32,
    ) -> u32 {
        // F-number en x.1
        let mut fnum = bitfield(cache.block_freq, 0, 11) << 1;
        let sensitivity = self.ch_lfo_pm_sens(choffs);
        if sensitivity != 0 {
            let bits = bitfield(cache.block_freq, 4, 7);
            let adjust = opn_lfo_pm_phase_adjustment(bits, sensitivity, lfo_raw_pm);
            fnum = fnum.wrapping_add(adjust as u32) & 0xFFF;
        }
        let block = bitfield(cache.block_freq, 11, 3);
        let step = ((fnum << block) >> 2).wrapping_add(cache.detune as u32) & 0x1_FFFF;
        (step * cache.multiple) >> 1
    }
}
