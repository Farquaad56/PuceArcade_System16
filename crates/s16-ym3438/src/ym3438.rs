// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Puce YM3438 : ports de `ym2612`, sortie de `ym3438::generate` (ref/mame-ymfm/ymfm_opn.cpp).

use s16_ym2151::common::{Output, YmfmInterface};
use serde::{Deserialize, Serialize};

use crate::fm_engine::FmEngine;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ym3438 {
    /// Registre d'adresse (bit 8 : banque haute).
    address: u16,
    dac_data: u16,
    dac_enable: bool,
    pub(crate) fm: FmEngine,
}

impl Default for Ym3438 {
    fn default() -> Self {
        Self::new()
    }
}

impl Ym3438 {
    pub fn new() -> Self {
        Self {
            address: 0,
            dac_data: 0,
            dac_enable: false,
            fm: FmEngine::new(),
        }
    }

    pub fn reset(&mut self, intf: &mut dyn YmfmInterface) {
        self.fm.reset(intf);
    }

    pub fn read_status(&self, intf: &dyn YmfmInterface) -> u8 {
        let busy = if intf.is_busy() {
            FmEngine::STATUS_BUSY
        } else {
            0
        };
        self.fm.status() | busy
    }

    /// Seul le port 0 (état) se lit.
    pub fn read(&self, offset: u32, intf: &dyn YmfmInterface) -> u8 {
        if offset & 3 == 0 {
            self.read_status(intf)
        } else {
            0
        }
    }

    pub fn write_address(&mut self, data: u8) {
        self.address = u16::from(data);
    }

    pub fn write_address_hi(&mut self, data: u8) {
        self.address = 0x100 | u16::from(data);
    }

    pub fn write_data(&mut self, data: u8, intf: &mut dyn YmfmInterface) {
        if self.address & 0x100 != 0 {
            return;
        }
        match self.address {
            0x2A => self.dac_data = (self.dac_data & !0x1FE) | (u16::from(data ^ 0x80) << 1),
            0x2B => self.dac_enable = data & 0x80 != 0,
            0x2C => self.dac_data = (self.dac_data & !1) | u16::from((data >> 3) & 1),
            address => self.fm.write(address, data, intf),
        }
        self.set_busy(intf);
    }

    pub fn write_data_hi(&mut self, data: u8, intf: &mut dyn YmfmInterface) {
        if self.address & 0x100 == 0 {
            return;
        }
        self.fm.write(self.address, data, intf);
        self.set_busy(intf);
    }

    fn set_busy(&self, intf: &mut dyn YmfmInterface) {
        intf.set_busy_end(32 * self.fm.clock_prescale());
    }

    pub fn write(&mut self, offset: u32, data: u8, intf: &mut dyn YmfmInterface) {
        match offset & 3 {
            0 => self.write_address(data),
            1 => self.write_data(data, intf),
            2 => self.write_address_hi(data),
            _ => self.write_data_hi(data, intf),
        }
    }

    /// Un échantillon stéréo.
    pub fn generate(&mut self) -> [i32; 2] {
        self.fm.clock(FmEngine::ALL_CHANNELS);
        let mut out = Output::<2> { data: [0, 0] };
        if self.dac_enable {
            // le DAC remplace le sixième canal
            let value = i32::from(((self.dac_data << 7) as i16) >> 7);
            let regs = self.fm.regs();
            if regs.ch_output_0(0x102) != 0 {
                out.data[0] = value;
            }
            if regs.ch_output_1(0x102) != 0 {
                out.data[1] = value;
            }
            self.fm
                .output(&mut out, 5, 256, FmEngine::ALL_CHANNELS ^ (1 << 5));
        } else {
            self.fm.output(&mut out, 5, 256, FmEngine::ALL_CHANNELS);
        }
        out.data.map(|v| (v * 128) / 6)
    }
}
