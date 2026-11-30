// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Minuteries, interruptions et registre de mode du moteur FM.

use s16_ym2151::common::{bitfield, YmfmInterface};

use super::{FmEngine, ALL_CHANNELS, CHANNELS};
use crate::fm_operator::KEYON_CSM;
use crate::opn_regs::OpnRegisters;

impl FmEngine {
    /// Callback de timer, appelé par l'interface quand un timer expire.
    pub fn engine_timer_expired(&mut self, tnum: u32, intf: &mut dyn YmfmInterface) {
        debug_assert!(tnum == 0 || tnum == 1);

        // met à jour le statut
        if tnum == 0 && self.regs.enable_timer_a() != 0 {
            self.set_reset_status(Self::STATUS_TIMERA, 0, intf);
        } else if tnum == 1 && self.regs.enable_timer_b() != 0 {
            self.set_reset_status(Self::STATUS_TIMERB, 0, intf);
        }

        // si le timer A expire en mode CSM, déclenche CSM sur tous les canaux concernés
        if tnum == 0 && self.regs.csm() != 0 {
            for chnum in 0..CHANNELS {
                if bitfield(OpnRegisters::CSM_TRIGGER_MASK, chnum as i32, 1) != 0 {
                    self.channel[chnum].keyonoff(0xf, KEYON_CSM, &mut self.operator);
                    self.modified_channels |= 1 << chnum;
                }
            }
        }

        // relance
        self.timer_running[tnum as usize] = 0;
        self.update_timer(tnum, 1, 0, intf);
    }

    /// Vérifie les sources d'interruption ; appelé par l'interface après synchronisation.
    pub fn engine_check_interrupts(&mut self, intf: &mut dyn YmfmInterface) {
        // met à jour l'état
        let old_state = self.irq_state;
        self.irq_state =
            u8::from((self.status & self.irq_mask & !(self.regs.status_mask() as u8)) != 0);

        // positionne le bit de statut IRQ
        // PORT-NOTE : STATUS_IRQ vaut 0 pour l'OPM, ces opérations sont sans effet (conservées pour fidélité).
        #[allow(clippy::identity_op)]
        if self.irq_state != 0 {
            self.status |= Self::STATUS_IRQ;
        } else {
            self.status &= !Self::STATUS_IRQ;
        }

        // si l'état a changé, signale le nouvel état
        if old_state != self.irq_state {
            intf.update_irq(self.irq_state != 0);
        }
    }

    /// Gère une écriture du registre de mode (via le callback de timer).
    pub fn engine_mode_write(&mut self, data: u8, intf: &mut dyn YmfmInterface) {
        // marque tous les canaux comme modifiés
        self.modified_channels = ALL_CHANNELS;

        // écrit réellement le registre de mode maintenant
        let (_keyon, _channel, _opmask) = self.regs.write(OpnRegisters::REG_MODE as u16, data);

        // remet à zéro le statut d'IRQ : à l'écriture tous les autres bits sont ignorés
        if self.regs.irq_reset() != 0 {
            self.set_reset_status(0, 0x78, intf);
        } else {
            // remet à zéro le statut des timers
            let mut reset_mask = 0u8;
            if self.regs.reset_timer_b() != 0 {
                reset_mask |= OpnRegisters::STATUS_TIMERB;
            }
            if self.regs.reset_timer_a() != 0 {
                reset_mask |= OpnRegisters::STATUS_TIMERA;
            }
            self.set_reset_status(0, reset_mask, intf);

            // charge les timers ; le timer B reçoit un petit ajustement négatif car le multiplicateur
            // *16 tourne librement : le premier tick d'horloge est un peu plus court
            let load_b = self.regs.load_timer_b();
            let load_a = self.regs.load_timer_a();
            self.update_timer(1, load_b, -((self.total_clocks & 15) as i32), intf);
            self.update_timer(0, load_a, 0, intf);
        }
    }

    /// Met à jour l'état du timer donné.
    pub(crate) fn update_timer(
        &mut self,
        tnum: u32,
        enable: u32,
        delta_clocks: i32,
        intf: &mut dyn YmfmInterface,
    ) {
        // si le timer est actif mais pas encore armé, on l'arme
        if enable != 0 && self.timer_running[tnum as usize] == 0 {
            // la période vient des registres et diffère pour chaque timer
            let mut period = if tnum == 0 {
                1024u32.wrapping_sub(self.regs.timer_a_value())
            } else {
                16u32.wrapping_mul(256u32.wrapping_sub(self.regs.timer_b_value()))
            };

            // l'appelant peut aussi fournir un delta pour tenir compte d'autres effets
            period = period.wrapping_add(delta_clocks as u32);

            // le réarme
            intf.set_timer(
                tnum,
                period
                    .wrapping_mul(OpnRegisters::OPERATORS)
                    .wrapping_mul(self.clock_prescale as u32) as i32,
            );
            self.timer_running[tnum as usize] = 1;
        }
        // si le timer n'est pas actif, s'assure qu'il n'est pas armé
        else if enable == 0 {
            intf.set_timer(tnum, -1);
            self.timer_running[tnum as usize] = 0;
        }
    }
}
