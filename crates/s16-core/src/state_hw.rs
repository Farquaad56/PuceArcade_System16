//! Partie d'un savestate propre à la carte mère (16A : PPI et uPD7751 ; 16B : mapper,
//! uPD7759, latch de défilement, reset tenu et IRQ du mapper).

use s16_bus::i8255::Ppi;
use s16_bus::mapper5195::Mapper;
use s16_bus::sound16a::Sound16AState;
use s16_bus::sound16b::Sound16BState;
use s16_bus::upd7751::Upd7751State;
use s16_common::Tick;
use s16_gfx::mem::Latch16B;
use serde::{Deserialize, Serialize};

use crate::hw::Hw;
use crate::state::check;

#[derive(Serialize, Deserialize)]
pub(crate) enum HwState {
    A {
        sound: Box<Sound16AState>,
        samples: Box<Upd7751State>,
        ppi: Ppi,
    },
    B {
        sound: Box<Sound16BState>,
        mapper: Mapper,
        latch: Latch16B,
        /// latch_done, cpu_held, cpu_release
        flags: [bool; 3],
        mapper_irq: u8,
    },
}

impl HwState {
    pub(crate) fn capture(hw: &Hw) -> Self {
        match hw {
            Hw::A(h) => HwState::A {
                sound: Box::new(h.sound.io.save_state()),
                samples: Box::new(h.sound.io.sample.save_state()),
                ppi: h.bus.ppi.clone(),
            },
            Hw::B(h) => HwState::B {
                sound: Box::new(h.sound.io.save_state()),
                mapper: h.bus.mapper.clone(),
                latch: h.latch,
                flags: [h.latch_done, h.cpu_held, h.cpu_release],
                mapper_irq: h.mapper_irq,
            },
        }
    }

    /// Même carte mère, RAM du Z80 de la bonne taille et horloges plausibles.
    pub(crate) fn validate(&self, hw: &Hw, sound_time: Tick) -> Result<(), String> {
        match (self, hw) {
            (HwState::A { sound, .. }, Hw::A(h)) => {
                check("RAM son", sound.ram.len(), h.sound.io.ram.len())
            }
            (HwState::B { sound, .. }, Hw::B(h)) => {
                check("RAM son", sound.ram.len(), h.sound.io.ram.len())?;
                if sound.is_coherent(sound_time) {
                    Ok(())
                } else {
                    Err("savestate : horloge du uPD7759 incohérente".to_string())
                }
            }
            _ => Err("savestate : autre carte mère".to_string()),
        }
    }

    /// Applique un état validé pour ce matériel.
    pub(crate) fn apply(self, hw: &mut Hw) {
        match (self, hw) {
            (
                HwState::A {
                    sound,
                    samples,
                    ppi,
                },
                Hw::A(h),
            ) => {
                h.sound.io.load_state(*sound);
                h.sound.io.sample.load_state(*samples);
                h.bus.ppi = ppi;
            }
            (
                HwState::B {
                    sound,
                    mapper,
                    latch,
                    flags,
                    mapper_irq,
                },
                Hw::B(h),
            ) => {
                h.sound.io.load_state(*sound);
                h.bus.mapper = mapper;
                h.latch = latch;
                [h.latch_done, h.cpu_held, h.cpu_release] = flags;
                h.mapper_irq = mapper_irq;
            }
            // exclu par `validate`
            _ => {}
        }
    }
}
