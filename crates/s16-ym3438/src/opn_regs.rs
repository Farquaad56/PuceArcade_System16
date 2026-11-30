// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Registres FM OPN2 : `opn_registers_base<true>` de ymfm.
//! Source : ref/mame-ymfm/ymfm_opn.h et ymfm_opn.cpp.
//!
//! PORT-NOTE : `log_keyon` et `save_restore` ne sont pas portés (savestates par serde).
//! Les méthodes qu'OPM possède et pas OPN2 (bruit, masque d'état) sont rendues nulles : le
//! moteur, copié de celui du YM2151, les appelle.

use s16_ym2151::common::bitfield;
use s16_ym2151::fm_tables::abs_sin_attenuation;
use serde::{Deserialize, Serialize};

pub use s16_ym2151::opm_regs::{OpdataCache, WAVEFORM_LENGTH};

const fn operator_list(o1: u8, o2: u8, o3: u8, o4: u8) -> u32 {
    (o1 as u32) | ((o2 as u32) << 8) | ((o3 as u32) << 16) | ((o4 as u32) << 24)
}

const FIXED_MAP: [u32; 6] = [
    operator_list(0, 6, 3, 9),
    operator_list(1, 7, 4, 10),
    operator_list(2, 8, 5, 11),
    operator_list(12, 18, 15, 21),
    operator_list(13, 19, 16, 22),
    operator_list(14, 20, 17, 23),
];

fn sine_table() -> Vec<u16> {
    (0..WAVEFORM_LENGTH as u32)
        .map(|i| (abs_sin_attenuation(i) | (bitfield(i, 9, 1) << 15)) as u16)
        .collect()
}

/// Registres du YM3438.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OpnRegisters {
    pub(crate) lfo_counter: u32,
    pub(crate) lfo_am: u8,
    #[serde(with = "crate::serde_arr")]
    pub(crate) regdata: [u8; OpnRegisters::REGISTERS],
    /// Table de sinus, reconstruite au chargement.
    #[serde(skip, default = "sine_table")]
    waveform: Vec<u16>,
}

impl Default for OpnRegisters {
    fn default() -> Self {
        Self::new()
    }
}

impl OpnRegisters {
    pub const OUTPUTS: u32 = 2;
    pub const CHANNELS: u32 = 6;
    pub const ALL_CHANNELS: u32 = (1 << Self::CHANNELS) - 1;
    pub const OPERATORS: u32 = Self::CHANNELS * 4;
    pub const WAVEFORMS: u32 = 1;
    pub const REGISTERS: usize = 0x200;
    pub const REG_MODE: u32 = 0x27;
    pub const DEFAULT_PRESCALE: u32 = 6;
    pub const EG_CLOCK_DIVIDER: u32 = 3;
    pub const EG_HAS_SSG: bool = true;
    pub const MODULATOR_DELAY: bool = false;
    pub const DYNAMIC_OPS: bool = false;
    pub const CSM_TRIGGER_MASK: u32 = 1 << 2;
    pub const STATUS_TIMERA: u8 = 0x01;
    pub const STATUS_TIMERB: u8 = 0x02;
    pub const STATUS_BUSY: u8 = 0x80;
    pub const STATUS_IRQ: u8 = 0;

    pub fn new() -> Self {
        Self {
            lfo_counter: 0,
            lfo_am: 0,
            regdata: [0; Self::REGISTERS],
            waveform: sine_table(),
        }
    }

    pub fn reset(&mut self) {
        self.regdata.fill(0);
        // les deux sorties sont actives par défaut
        for base in [0xB4, 0x1B4] {
            self.regdata[base..base + 3].fill(0xC0);
        }
    }

    pub fn waveform(&self) -> &[u16] {
        &self.waveform
    }

    pub fn channel_offset(chnum: u32) -> u32 {
        assert!(chnum < Self::CHANNELS);
        (chnum % 3) + 0x100 * (chnum / 3)
    }

    pub fn operator_offset(opnum: u32) -> u32 {
        assert!(opnum < Self::OPERATORS);
        (opnum % 12) + ((opnum % 12) / 3) + 0x100 * (opnum / 12)
    }

    pub fn operator_map(&self, dest: &mut [u32; 6]) {
        *dest = FIXED_MAP;
    }

    /// Lecture brute d'un registre.
    pub fn read(&self, index: u16) -> u8 {
        self.regdata[usize::from(index) % Self::REGISTERS]
    }

    // --- accesseurs système ---

    pub fn test(&self) -> u32 {
        self.byte(0x21, 0, 8, 0)
    }
    pub fn lfo_enable(&self) -> u32 {
        self.byte(0x22, 3, 1, 0)
    }
    pub fn lfo_rate(&self) -> u32 {
        self.byte(0x22, 0, 3, 0)
    }
    pub fn timer_a_value(&self) -> u32 {
        self.word((0x24, 0, 8), (0x25, 0, 2), 0)
    }
    pub fn timer_b_value(&self) -> u32 {
        self.byte(0x26, 0, 8, 0)
    }
    pub fn csm(&self) -> u32 {
        u32::from(self.byte(0x27, 6, 2, 0) == 2)
    }
    pub fn multi_freq(&self) -> u32 {
        u32::from(self.byte(0x27, 6, 2, 0) != 0)
    }
    pub fn reset_timer_b(&self) -> u32 {
        self.byte(0x27, 5, 1, 0)
    }
    pub fn reset_timer_a(&self) -> u32 {
        self.byte(0x27, 4, 1, 0)
    }
    pub fn enable_timer_b(&self) -> u32 {
        self.byte(0x27, 3, 1, 0)
    }
    pub fn enable_timer_a(&self) -> u32 {
        self.byte(0x27, 2, 1, 0)
    }
    pub fn load_timer_b(&self) -> u32 {
        self.byte(0x27, 1, 1, 0)
    }
    pub fn load_timer_a(&self) -> u32 {
        self.byte(0x27, 0, 1, 0)
    }
    pub fn multi_block_freq(&self, num: u32) -> u32 {
        self.word((0xAC, 0, 6), (0xA8, 0, 8), num)
    }

    // --- accesseurs par canal ---

    pub fn ch_block_freq(&self, choffs: u32) -> u32 {
        self.word((0xA4, 0, 6), (0xA0, 0, 8), choffs)
    }
    pub fn ch_feedback(&self, choffs: u32) -> u32 {
        self.byte(0xB0, 3, 3, choffs)
    }
    pub fn ch_algorithm(&self, choffs: u32) -> u32 {
        self.byte(0xB0, 0, 3, choffs)
    }
    pub fn ch_output_any(&self, choffs: u32) -> u32 {
        self.byte(0xB4, 6, 2, choffs)
    }
    pub fn ch_output_0(&self, choffs: u32) -> u32 {
        self.byte(0xB4, 7, 1, choffs)
    }
    pub fn ch_output_1(&self, choffs: u32) -> u32 {
        self.byte(0xB4, 6, 1, choffs)
    }
    pub fn ch_lfo_am_sens(&self, choffs: u32) -> u32 {
        self.byte(0xB4, 4, 2, choffs)
    }
    pub fn ch_lfo_pm_sens(&self, choffs: u32) -> u32 {
        self.byte(0xB4, 0, 3, choffs)
    }

    // --- accesseurs par opérateur ---

    pub fn op_detune(&self, opoffs: u32) -> u32 {
        self.byte(0x30, 4, 3, opoffs)
    }
    pub fn op_multiple(&self, opoffs: u32) -> u32 {
        self.byte(0x30, 0, 4, opoffs)
    }
    pub fn op_total_level(&self, opoffs: u32) -> u32 {
        self.byte(0x40, 0, 7, opoffs)
    }
    pub fn op_ksr(&self, opoffs: u32) -> u32 {
        self.byte(0x50, 6, 2, opoffs)
    }
    pub fn op_attack_rate(&self, opoffs: u32) -> u32 {
        self.byte(0x50, 0, 5, opoffs)
    }
    pub fn op_decay_rate(&self, opoffs: u32) -> u32 {
        self.byte(0x60, 0, 5, opoffs)
    }
    pub fn op_lfo_am_enable(&self, opoffs: u32) -> u32 {
        self.byte(0x60, 7, 1, opoffs)
    }
    pub fn op_sustain_rate(&self, opoffs: u32) -> u32 {
        self.byte(0x70, 0, 5, opoffs)
    }
    pub fn op_sustain_level(&self, opoffs: u32) -> u32 {
        self.byte(0x80, 4, 4, opoffs)
    }
    pub fn op_release_rate(&self, opoffs: u32) -> u32 {
        self.byte(0x80, 0, 4, opoffs)
    }
    pub fn op_ssg_eg_enable(&self, opoffs: u32) -> u32 {
        self.byte(0x90, 3, 1, opoffs)
    }
    pub fn op_ssg_eg_mode(&self, opoffs: u32) -> u32 {
        self.byte(0x90, 0, 3, opoffs)
    }

    // --- propres aux autres puces FM : sans objet ici ---

    pub fn status_mask(&self) -> u32 {
        0
    }
    pub fn irq_reset(&self) -> u32 {
        0
    }
    pub fn noise_enable(&self) -> u32 {
        0
    }
    pub fn noise_state_get(&self) -> u32 {
        0
    }

    fn byte(&self, offset: u32, start: i32, count: i32, extra_offset: u32) -> u32 {
        let index = (offset + extra_offset) as usize;
        bitfield(u32::from(self.regdata[index]), start, count)
    }

    /// Champ sur deux registres, poids fort en premier : (adresse, début, nombre de bits).
    fn word(&self, high: (u32, i32, i32), low: (u32, i32, i32), extra: u32) -> u32 {
        (self.byte(high.0, high.1, high.2, extra) << low.2) | self.byte(low.0, low.1, low.2, extra)
    }
}

#[cfg(test)]
#[path = "opn_regs_tests.rs"]
mod tests;
