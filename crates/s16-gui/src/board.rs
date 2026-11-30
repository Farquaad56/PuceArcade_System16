//! `S16Board` : la machine System 16 derrière le connecteur JAMMA (puce-jamma).
//! T601 (BoardInfo, trame, vidéo, son, entrées) ; T602 (DIP, savestates).

use puce_jamma::audio::AudioInfo;
use puce_jamma::board::{BoardInfo, JammaBoard};
use puce_jamma::debug::BoardDebug;
use puce_jamma::dips::{DipBank, DipSetting, DipSwitch};
use puce_jamma::inputs::JammaInputs;
use puce_jamma::video::{Rotation, VideoInfo, VideoOut};
use s16_cart::game::Game;
use s16_cart::romset::{Controls, RomSet};
use s16_common::video::{HEIGHT, WIDTH};
use s16_common::Board;
use s16_common::Dips;
use s16_core::controls::ControlMapper;
use s16_core::machine::Machine;

use crate::inputs::{to_panel, to_s16_inputs};

pub struct S16Board {
    pub machine: Machine,
    info: BoardInfo,
    mapper: ControlMapper,
}

/// Les deux bancs de DIP : 0 = DSW1 (monnayeurs), 1 = DSW2 (jeu).
fn dip_switches(game: &str, dips: Dips) -> Vec<DipSwitch> {
    let Some(tables) = s16_cart::dips::game_dips(game) else {
        return Vec::new();
    };
    let banks = [(0, dips.dsw1, tables.dsw1), (1, dips.dsw2, tables.dsw2)];
    banks
        .iter()
        .flat_map(|&(bank, value, list)| {
            list.iter().map(move |sw| DipSwitch {
                bank,
                mask: sw.mask,
                label: sw.name.into(),
                default: value & sw.mask,
                settings: sw
                    .options
                    .iter()
                    .map(|&(value, label)| DipSetting {
                        label: label.into(),
                        value,
                    })
                    .collect(),
            })
        })
        .collect()
}

/// Images par seconde de la carte mère.
fn refresh_hz(board: Board) -> f64 {
    let c = board.clock();
    c.tick_hz as f64 / c.frame() as f64
}

/// Nombre de joueurs et de boutons du panneau.
fn panel_size(controls: Controls) -> (u8, u8) {
    match controls {
        Controls::Standard => (2, 3),
        Controls::PassingShot16A | Controls::PassingShotJ => (4, 4),
        // tir, puis le viseur sur les boutons 3 à 6
        Controls::Sdi => (2, 6),
        Controls::DunkShot => (4, 2),
        Controls::Quartet => (4, 2),
    }
}

/// Description du jeu pour le frontal.
pub fn board_info(set: &RomSet, dips: Dips) -> BoardInfo {
    let (players, buttons) = panel_size(set.controls);
    BoardInfo {
        system: match set.board {
            Board::System18 => "Sega System 18",
            Board::System16A | Board::System16B => "Sega System 16",
        }
        .into(),
        name: set.name.into(),
        title: set.title.into(),
        players,
        buttons,
        video: VideoInfo {
            width: WIDTH as u32,
            height: HEIGHT as u32,
            refresh_hz: refresh_hz(set.board),
            // un moniteur vertical est aussi un tube 4:3, tourné
            aspect: if set.vertical { (3, 4) } else { (4, 3) },
            rotation: if set.vertical {
                Rotation::Rot270
            } else {
                Rotation::Rot0
            },
        },
        audio: AudioInfo {
            sample_rate: f64::from(set.board.audio_hz()),
            channels: 1,
        },
        dip_banks: [("DSW1", dips.dsw1), ("DSW2", dips.dsw2)]
            .iter()
            .map(|&(name, default)| DipBank {
                name: name.into(),
                default,
            })
            .collect(),
        dips: dip_switches(set.name, dips),
        has_analog: matches!(set.controls, Controls::Sdi | Controls::DunkShot),
    }
}

impl S16Board {
    pub fn new(game: Game) -> S16Board {
        let info = board_info(game.set, game.dips);
        let mapper = ControlMapper::new(game.set.controls, game.set.board);
        S16Board {
            mapper,
            machine: Machine::new(game),
            info,
        }
    }
}

impl JammaBoard for S16Board {
    fn info(&self) -> &BoardInfo {
        &self.info
    }

    /// Reset de la machine ; les DIP en cours sont conservés.
    fn reset(&mut self) {
        self.mapper.reset();
        self.machine.reset();
    }

    fn run_frame(&mut self) {
        self.machine.run_frame();
    }

    fn frame_count(&self) -> u64 {
        self.machine.frame_count()
    }

    fn video(&self) -> VideoOut<'_> {
        VideoOut {
            info: self.info.video,
            pixels: &self.machine.framebuffer().pixels,
        }
    }

    /// Haut-parleur mono : la voie gauche du mélange (les deux sont identiques).
    fn take_audio(&mut self, out: &mut Vec<f32>) {
        out.extend(self.machine.take_audio().iter().map(|s| s[0]));
    }

    fn set_inputs(&mut self, inputs: &JammaInputs) {
        match self.mapper.map(&to_panel(inputs)) {
            Some((ports, extra)) => {
                self.machine.set_inputs(ports);
                self.machine.set_extra_inputs(extra);
            }
            None => self.machine.set_inputs(to_s16_inputs(inputs)),
        }
    }

    fn dips(&self) -> Vec<u8> {
        let d = self.machine.hw.dips();
        vec![d.dsw1, d.dsw2]
    }

    fn set_dips(&mut self, banks: &[u8]) {
        if let [dsw1, dsw2] = *banks {
            self.machine.set_dips(Dips { dsw1, dsw2 });
        }
    }

    /// Vide en cas d'échec de la sérialisation : le chargement le refusera.
    fn save_state(&mut self) -> Vec<u8> {
        self.machine.save_state().unwrap_or_default()
    }

    fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        self.machine.load_state(data)
    }

    fn debug(&mut self) -> Option<&mut dyn BoardDebug> {
        Some(self)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use s16_core::testutil::synthetic_game;

    /// BRA.S sur elle-même.
    pub(crate) fn synthetic_board() -> S16Board {
        S16Board::new(synthetic_game(&[0x60, 0xFE]))
    }

    #[test]
    fn board_info_of_shinobi() {
        let b = synthetic_board();
        let i = b.info();
        assert_eq!(
            i.video,
            VideoInfo {
                width: 320,
                height: 224,
                refresh_hz: 60.0,
                aspect: (4, 3),
                rotation: Rotation::Rot0
            }
        );
        assert_eq!((i.name.as_str(), i.players, i.buttons), ("shinobi", 2, 3));
        assert_eq!((i.audio.sample_rate, i.audio.channels), (62_500.0, 1));
        assert_eq!((i.dip_banks.len(), i.dips.len()), (2, 8));
        assert!(i.dips.iter().all(|d| d.bank < 2 && !d.settings.is_empty()));
        // le réglage par défaut de chaque switch fait partie de ses choix
        assert!(i
            .dips
            .iter()
            .all(|d| d.settings.iter().any(|s| s.value == d.default)));
    }

    #[test]
    fn board_info_of_shadow_dancer() {
        let game = s16_core::testutil::synthetic_game_18(&[0x60, 0xFE]);
        let mut b = S16Board::new(game);
        let i = b.info().clone();
        assert_eq!(
            (i.system.as_str(), i.name.as_str()),
            ("Sega System 18", "shdancer")
        );
        assert_eq!((i.video.width, i.video.height), (320, 224));
        assert!((i.video.refresh_hz - 57.23).abs() < 0.01);
        assert_eq!(i.audio.sample_rate, 55_556.0);
        b.run_frame();
        assert_eq!(b.video().pixels.len(), 320 * 224);
        assert!(!crate::debug_video::registers(&b.machine).is_empty());
    }

    #[test]
    fn vertical_game_is_rotated_on_a_portrait_screen() {
        let set = s16_cart::romset::find_set("timescan").unwrap();
        let v = board_info(
            set,
            Dips {
                dsw1: 0xFF,
                dsw2: 0xFF,
            },
        )
        .video;
        assert_eq!((v.rotation, v.aspect), (Rotation::Rot270, (3, 4)));
    }

    #[test]
    fn one_frame_gives_picture_and_audio() {
        let mut b = synthetic_board();
        b.run_frame();
        let mut a = Vec::new();
        b.take_audio(&mut a);
        // 62 500 Hz / 60 Hz = 1041,7 échantillons
        assert!((1041..=1042).contains(&a.len()), "{}", a.len());
        assert_eq!(b.frame_count(), 1);
        assert_eq!(b.video().pixels.len(), 320 * 224);
    }

    #[test]
    fn inputs_reach_the_bus() {
        let mut b = synthetic_board();
        let mut j = JammaInputs::default();
        j.coins[0] = true;
        b.set_inputs(&j);
        assert_eq!(b.machine.hw.inputs().service, 0xFE);
    }

    #[test]
    fn dips_round_trip_and_survive_reset() {
        let mut b = synthetic_board();
        assert_eq!(b.dips(), vec![0xFF, 0xFC]);
        b.set_dips(&[0x00, 0x7C]);
        b.set_dips(&[1]);
        assert_eq!(b.dips(), vec![0x00, 0x7C], "taille incorrecte ignorée");
        b.reset();
        assert_eq!(b.dips(), vec![0x00, 0x7C]);
    }

    #[test]
    fn savestate_through_the_board() {
        let mut b = synthetic_board();
        b.run_frame();
        let s = b.save_state();
        assert!(!s.is_empty());
        for _ in 0..10 {
            b.run_frame();
        }
        let image = b.machine.framebuffer().clone();
        b.load_state(&s).unwrap();
        assert_eq!(b.frame_count(), 1);
        for _ in 0..10 {
            b.run_frame();
        }
        assert_eq!(b.machine.framebuffer(), &image);
        assert!(b.load_state(b"bad").is_err());
    }
}
