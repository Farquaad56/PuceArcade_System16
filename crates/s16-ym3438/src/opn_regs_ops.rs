// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Écritures, LFO et cache d'opérateur : port de ref/mame-ymfm/ymfm_opn.cpp.

use s16_ym2151::common::{bitfield, EG_ATTACK, EG_DECAY, EG_RELEASE, EG_SUSTAIN};
use s16_ym2151::fm_tables::detune_adjustment;

use crate::opn_regs::{OpdataCache, OpnRegisters};

/// KSR appliqué au taux brut : ignoré si le taux brut est 0, plafonné à 63.
fn effective_rate(rawrate: u32, ksr: u32) -> u8 {
    if rawrate == 0 {
        0
    } else {
        (rawrate + ksr).min(63) as u8
    }
}

impl OpnRegisters {
    /// Écriture ; rend `true` pour un key on/off (`channel` et `opmask` alors renseignés).
    pub fn write(&mut self, index: u16, data: u8) -> (bool, u32, u32) {
        let at = usize::from(index);
        assert!(at < Self::REGISTERS);
        // la partie haute des fréquences passe par un verrou
        if index & 0xF0 == 0xA0 {
            if index & 3 == 3 {
                return (false, 0, 0);
            }
            let latch = 0xB8 | usize::from((index >> 3) & 1);
            if index & 4 != 0 {
                self.regdata[latch] = data & 0x3F;
            } else {
                self.regdata[at] = data;
                self.regdata[at | 4] = self.regdata[latch];
            }
            return (false, 0, 0);
        }
        if index & 0xF8 == 0xB8 {
            return (false, 0, 0);
        }
        self.regdata[at] = data;
        if index == 0x28 {
            let channel = u32::from(data & 3);
            if channel == 3 {
                return (false, 0, 0);
            }
            let channel = channel + u32::from((data >> 2) & 1) * 3;
            return (true, channel, u32::from(data >> 4));
        }
        (false, 0, 0)
    }

    /// Cadence le LFO ; rend sa valeur PM.
    pub fn clock_noise_and_lfo(&mut self) -> i32 {
        const LFO_MAX_COUNT: [u32; 8] = [109, 78, 72, 68, 63, 45, 9, 6];
        if self.lfo_enable() == 0 {
            self.lfo_counter = 0;
            self.lfo_am = 0x3F;
            return 0;
        }
        let subcount = self.lfo_counter & 0xFF;
        self.lfo_counter = self.lfo_counter.wrapping_add(1);
        if subcount >= LFO_MAX_COUNT[self.lfo_rate() as usize] {
            self.lfo_counter = self.lfo_counter.wrapping_add(0x101 - subcount);
        }
        let mut am = bitfield(self.lfo_counter, 8, 6);
        if bitfield(self.lfo_counter, 14, 1) == 0 {
            am ^= 0x3F;
        }
        self.lfo_am = am as u8;
        let mut pm = bitfield(self.lfo_counter, 10, 3) as i32;
        if bitfield(self.lfo_counter, 13, 1) != 0 {
            pm ^= 7;
        }
        if bitfield(self.lfo_counter, 14, 1) != 0 {
            -pm
        } else {
            pm
        }
    }

    /// Décalage AM du LFO pour le canal.
    pub fn lfo_am_offset(&self, choffs: u32) -> u32 {
        let shift = (1u32 << (self.ch_lfo_am_sens(choffs) ^ 3)) - 1;
        (u32::from(self.lfo_am) << 1) >> shift
    }

    /// Fréquence de l'opérateur ; en mode multifréquence le canal 2 a les siennes.
    fn operator_block_freq(&self, choffs: u32, opoffs: u32) -> u32 {
        if self.multi_freq() != 0 && choffs == 2 {
            match opoffs {
                2 => return self.multi_block_freq(1),
                10 => return self.multi_block_freq(2),
                6 => return self.multi_block_freq(0),
                _ => {}
            }
        }
        self.ch_block_freq(choffs)
    }

    /// Données calculées une fois pour toutes tant que les registres ne changent pas.
    pub fn cache_operator_data(&mut self, choffs: u32, opoffs: u32, cache: &mut OpdataCache) {
        let block_freq = self.operator_block_freq(choffs, opoffs);
        cache.block_freq = block_freq;
        let low = bitfield(0xFE80, bitfield(block_freq, 7, 4) as i32, 1);
        let keycode = (bitfield(block_freq, 10, 4) << 1) | low;
        cache.detune = detune_adjustment(self.op_detune(opoffs), keycode);
        cache.multiple = (self.op_multiple(opoffs) * 2).max(1);
        cache.phase_step = if self.lfo_enable() == 0 || self.ch_lfo_pm_sens(choffs) == 0 {
            self.compute_phase_step(choffs, opoffs, cache, 0)
        } else {
            OpdataCache::PHASE_STEP_DYNAMIC
        };
        cache.total_level = self.op_total_level(opoffs) << 3;
        let mut sustain = self.op_sustain_level(opoffs);
        sustain |= (sustain + 1) & 0x10;
        cache.eg_sustain = sustain << 5;
        let ksr = keycode >> (self.op_ksr(opoffs) ^ 3);
        cache.eg_rate[EG_ATTACK] = effective_rate(self.op_attack_rate(opoffs) * 2, ksr);
        cache.eg_rate[EG_DECAY] = effective_rate(self.op_decay_rate(opoffs) * 2, ksr);
        cache.eg_rate[EG_SUSTAIN] = effective_rate(self.op_sustain_rate(opoffs) * 2, ksr);
        cache.eg_rate[EG_RELEASE] = effective_rate(self.op_release_rate(opoffs) * 4 + 2, ksr);
    }
}
