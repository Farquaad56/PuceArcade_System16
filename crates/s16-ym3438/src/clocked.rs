// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Adaptateur cadencé pour la puce YM3438 (copie de celui du YM2151).
//!
//! Gère le temps en HORLOGES YM (pas mclk), les timers, l'état busy,
//! l'IRQ et la génération d'échantillons à intervalles réguliers.

use crate::ym3438::Ym3438;
use s16_ym2151::common::YmfmInterface;
use serde::{Deserialize, Serialize};

/// Période d'échantillonnage en horloges YM (64 = 32 opérateurs × prescale 2).
const SAMPLE_PERIOD: u64 = 144;

/// État de l'interface hôte de la puce.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct YmIntf {
    /// Temps courant en horloges YM.
    time: u64,
    /// Échéances des timers A et B (None = arrêté).
    deadlines: [Option<u64>; 2],
    /// Fin de l'état busy en horloges YM.
    busy_end: u64,
    /// Niveau de la ligne IRQ.
    irq: bool,
}

impl YmfmInterface for YmIntf {
    fn sync_mode_write(&mut self, _data: u8) {}

    fn sync_check_interrupts(&mut self) {}

    fn set_timer(&mut self, tnum: u32, duration_in_clocks: i32) {
        if duration_in_clocks < 0 {
            self.deadlines[tnum as usize] = None;
        } else {
            self.deadlines[tnum as usize] = Some(self.time + duration_in_clocks as u64);
        }
    }

    fn set_busy_end(&mut self, clocks: u32) {
        self.busy_end = self.time + clocks as u64;
    }

    fn is_busy(&self) -> bool {
        self.time < self.busy_end
    }

    fn update_irq(&mut self, asserted: bool) {
        self.irq = asserted;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClockedYm3438 {
    chip: Ym3438,
    intf: YmIntf,
    /// Nombre d'échantillons générés.
    samples_done: u64,
    /// Échantillons accumulés [gauche, droite].
    out: Vec<[i32; 2]>,
}

impl Default for ClockedYm3438 {
    fn default() -> Self {
        Self::new()
    }
}

impl ClockedYm3438 {
    pub fn new() -> Self {
        let mut chip = Ym3438::new();
        let mut intf = YmIntf {
            time: 0,
            deadlines: [None, None],
            busy_end: 0,
            irq: false,
        };
        chip.reset(&mut intf);

        ClockedYm3438 {
            chip,
            intf,
            samples_done: 0,
            out: Vec::new(),
        }
    }

    pub fn reset(&mut self) {
        self.chip.reset(&mut self.intf);
        self.intf.time = 0;
        self.intf.deadlines = [None, None];
        self.intf.busy_end = 0;
        self.intf.irq = false;
        self.samples_done = 0;
        self.out.clear();
    }

    /// Puce (débogueur).
    pub fn chip(&self) -> &Ym3438 {
        &self.chip
    }

    /// Puce modifiable (débogueur).
    pub fn chip_mut(&mut self) -> &mut Ym3438 {
        &mut self.chip
    }

    pub fn time(&self) -> u64 {
        self.intf.time
    }

    /// Fait avancer la puce jusqu'à `t` (horloges YM).
    /// Traite les timers et échantillons dans l'ordre chronologique.
    /// En cas d'égalité timer/échantillon : le timer est traité en premier.
    pub fn advance_to(&mut self, t: u64) {
        loop {
            let ns = self.next_sample_clock();

            // Trouver la plus petite échéance de timer
            let mut nt: Option<u64> = None;
            for &d in self.intf.deadlines.iter() {
                if let Some(d) = d {
                    if nt.is_none() || d < nt.unwrap() {
                        nt = Some(d);
                    }
                }
            }

            // Décider quel événement traiter en premier
            if let Some(nt_val) = nt {
                if nt_val <= ns && nt_val <= t {
                    // Timer expire avant ou à l'égalité de l'échantillon suivant
                    self.intf.time = nt_val;
                    // Trouver quel timer a expiré et le traiter
                    for i in 0..2usize {
                        if self.intf.deadlines[i] == Some(nt_val) {
                            self.intf.deadlines[i] = None;
                            self.chip.fm.engine_timer_expired(i as u32, &mut self.intf);
                        }
                    }
                    continue;
                }
            }

            // Échantillon suivant avant ou à l'égalité de t
            if ns <= t {
                self.intf.time = ns;
                let out = self.chip.generate();
                self.out.push(out.map(|v| v.clamp(-32768, 32767)));
                self.samples_done += 1;
            } else {
                break;
            }
        }

        // Avancer le temps au-delà du dernier événement traité
        if t > self.intf.time {
            self.intf.time = t;
        }
    }

    pub fn write(&mut self, offset: u8, data: u8) {
        self.chip.write(offset as u32, data, &mut self.intf);
    }

    pub fn read(&mut self, offset: u8) -> u8 {
        self.chip.read(u32::from(offset), &self.intf)
    }

    pub fn irq(&self) -> bool {
        self.intf.irq
    }

    /// Horloge YM du prochain échantillon à générer.
    pub fn next_sample_clock(&self) -> u64 {
        (self.samples_done + 1) * SAMPLE_PERIOD
    }

    /// Récupère tous les échantillons accumulés et vide le tampon.
    pub fn take_samples(&mut self) -> Vec<[i32; 2]> {
        std::mem::take(&mut self.out)
    }
}

#[cfg(test)]
#[path = "clocked_tests.rs"]
mod tests;
