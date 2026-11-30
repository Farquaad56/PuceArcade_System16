//! Partie d'un savestate propre à la carte mère (16A : PPI et uPD7751 ; 16B : mapper,
//! uPD7759, latch de défilement, reset tenu et IRQ du mapper).

use s16_bus::cipher::Cipher;
use s16_bus::fd1094::Fd1094State;
use s16_bus::i8255::Ppi;
use s16_bus::map16b::RomBoard16B;
use s16_bus::mapper5195::Mapper;
use s16_bus::math5797::Math5797;
use s16_bus::sound16a::Sound16AState;
use s16_bus::sound16b::Sound16BState;
use s16_bus::upd7751::Upd7751State;
use s16_common::Tick;
use s16_gfx::mem::Latch16B;
use serde::{Deserialize, Serialize};

use crate::board18::Hw18State;
use crate::hw::Hw;
use crate::mcu::McuState;
use crate::mcu16a::McuLines;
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
    /// Carte 171-5797 : l'état 16B et les puces de calcul. Variante ajoutée en fin d'énumération
    /// pour que les savestates antérieurs restent lisibles.
    B5797(Box<HwState>, Math5797),
    /// 68000 FD1094 : l'état de la carte et celui de la puce (variante ajoutée en fin).
    Fd1094(Box<HwState>, Fd1094State),
    /// Carte avec microcontrôleur i8751 (variante ajoutée en fin).
    Mcu(Box<HwState>, McuState),
    /// Carte 16A avec i8751 : la puce et les lignes qu'elle commande (variante ajoutée en fin).
    Mcu16A(Box<HwState>, McuState, McuLines),
    /// System 18 (variante ajoutée en fin).
    S18(Box<Hw18State>),
}

impl HwState {
    pub(crate) fn capture(hw: &Hw) -> Self {
        let board = Self::capture_mcu(hw);
        match hw.cipher().and_then(Cipher::saved_state) {
            Some(chip) => HwState::Fd1094(Box::new(board), chip),
            None => board,
        }
    }

    fn capture_mcu(hw: &Hw) -> Self {
        let base = Self::capture_math(hw);
        match hw {
            Hw::B(h) => match &h.mcu {
                Some(mcu) => HwState::Mcu(Box::new(base), mcu.save_state()),
                None => base,
            },
            Hw::A(h) => match &h.mcu {
                Some(mcu) => HwState::Mcu16A(Box::new(base), mcu.save_state(), h.lines),
                None => base,
            },
            Hw::S(_) => base,
        }
    }

    fn capture_math(hw: &Hw) -> Self {
        let base = Self::capture_board(hw);
        match hw {
            Hw::B(h) if h.bus.rom_board == RomBoard16B::B5797 => {
                HwState::B5797(Box::new(base), h.bus.math)
            }
            _ => base,
        }
    }

    fn capture_board(hw: &Hw) -> Self {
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
            Hw::S(h) => HwState::S18(Box::new(h.save_state())),
        }
    }

    /// Même carte mère, RAM du Z80 de la bonne taille et horloges plausibles.
    pub(crate) fn validate(&self, hw: &Hw, sound_time: Tick) -> Result<(), String> {
        match (self, hw) {
            (HwState::Mcu(base, state), Hw::B(h)) if h.mcu.is_some() => {
                check_mcu(state, hw, sound_time)?;
                base.validate(hw, sound_time)
            }
            (HwState::Mcu16A(base, state, _), Hw::A(h)) if h.mcu.is_some() => {
                check_mcu(state, hw, sound_time)?;
                base.validate(hw, sound_time)
            }
            (HwState::Fd1094(base, _), _)
                if hw.cipher().and_then(Cipher::saved_state).is_some() =>
            {
                base.validate(hw, sound_time)
            }
            (HwState::B5797(base, _), Hw::B(h)) if h.bus.rom_board == RomBoard16B::B5797 => {
                base.validate(hw, sound_time)
            }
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
            (HwState::S18(state), Hw::S(_)) => state.validate(sound_time),
            _ => Err("savestate : autre carte mère".to_string()),
        }
    }

    /// Applique un état validé pour ce matériel.
    pub(crate) fn apply(self, hw: &mut Hw) {
        if let HwState::Fd1094(base, state) = self {
            if let Some(chip) = hw.fd1094() {
                chip.reset();
                chip.state = state;
            }
            return base.apply(hw);
        }
        if let HwState::Mcu(base, state) = self {
            if let Hw::B(h) = hw {
                if let Some(mcu) = &mut h.mcu {
                    mcu.load_state(state);
                }
            }
            return base.apply(hw);
        }
        if let HwState::Mcu16A(base, state, lines) = self {
            if let Hw::A(h) = hw {
                if let Some(mcu) = &mut h.mcu {
                    mcu.load_state(state);
                }
                h.lines = lines;
            }
            return base.apply(hw);
        }
        if let HwState::B5797(base, math) = self {
            if let Hw::B(h) = hw {
                h.bus.math = math;
            }
            return base.apply(hw);
        }
        self.apply_board(hw)
    }

    fn apply_board(self, hw: &mut Hw) {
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
            (HwState::S18(state), Hw::S(h)) => h.load_state(*state),
            // exclu par `validate`
            _ => {}
        }
    }
}

/// La puce suit la carte son de très près.
fn check_mcu(state: &McuState, hw: &Hw, sound_time: Tick) -> Result<(), String> {
    if state.chip.is_coherent() && state.time.abs_diff(sound_time) < hw.clock().line {
        Ok(())
    } else {
        Err("savestate : microcontrôleur incohérent".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::HwState;
    use crate::machine::Machine;
    use crate::testutil;
    use s16_cart::romset::find_set;

    #[test]
    fn the_fd1094_state_is_saved_and_restored() {
        let mut game = testutil::synthetic_game(&[0x4E, 0x71]);
        game.set = find_set("tetris").expect("jeu FD1094");
        game.key = vec![0x42; 0x2000];
        let mut m = Machine::new(game);
        m.hw.fd1094().expect("puce").change(0x0033);
        let saved = HwState::capture(&m.hw);
        let chip = m.hw.fd1094().expect("puce");
        chip.change(0x0044);
        chip.interrupt();
        saved.apply(&mut m.hw);
        let state = m.hw.fd1094().expect("puce").state;
        assert_eq!((state.selected, state.irq_mode), (0x33, false));
    }
}
