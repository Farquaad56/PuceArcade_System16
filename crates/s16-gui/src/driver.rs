//! `S16Driver` : catalogue et chargement des jeux System 16 pour le frontal JAMMA (T602).

use std::path::PathBuf;
use std::sync::OnceLock;

use puce_jamma::board::JammaBoard;
use puce_jamma::driver::{BoardDriver, GameEntry, GameKind};
use s16_cart::config::Config;
use s16_cart::game::{load_game, supported_games};
use s16_cart::romset::{find_set, RomSet};
use s16_common::Board;

use crate::board::S16Board;

pub struct S16Driver {
    cfg: Config,
    /// Catalogue calculé une seule fois : le frontal appelle `games()` à chaque image
    /// tant que la liste des jeux est ouverte, et vérifier les CRC relit toutes les ROM.
    catalogue: OnceLock<Vec<GameEntry>>,
}

/// Cartes émulées pour l'instant : le System 16B arrive avec les cartes T700.
fn playable(set: &RomSet) -> bool {
    set.board == Board::System16A
}

impl S16Driver {
    pub fn new(cfg: Config) -> S16Driver {
        S16Driver {
            cfg,
            catalogue: OnceLock::new(),
        }
    }

    /// Un jeu est disponible quand toutes ses ROM sont trouvées et passent le CRC.
    fn entry(&self, name: &str) -> Option<GameEntry> {
        let set = find_set(name)?;
        let parent = set.parent.unwrap_or_default();
        Some(GameEntry {
            name: set.name.into(),
            title: set.title.into(),
            parent: parent.into(),
            available: load_game(&self.cfg, name).is_ok(),
            supported: playable(set),
            kind: GameKind::from_mame(parent, "Sega", set.title),
            system: match set.board {
                Board::System16A => "System 16A",
                Board::System16B => "System 16B",
            }
            .into(),
        })
    }
}

impl BoardDriver for S16Driver {
    fn system_name(&self) -> &str {
        "Sega System 16"
    }

    /// Les jeux de `supported_games()`, Shinobi en tête.
    fn games(&self) -> Vec<GameEntry> {
        self.catalogue
            .get_or_init(|| {
                supported_games()
                    .iter()
                    .filter_map(|n| self.entry(n))
                    .collect()
            })
            .clone()
    }

    fn default_game(&self) -> Option<String> {
        Some(self.cfg.game.clone()).filter(|g| !g.is_empty())
    }

    fn load(&self, name: &str) -> Result<Box<dyn JammaBoard>, String> {
        let known = supported_games().contains(&name);
        if !known || !find_set(name).is_some_and(playable) {
            return Err(format!("{name} : jeu non pris en charge"));
        }
        let game = load_game(&self.cfg, name).map_err(|e| format!("{name} : {e}"))?;
        Ok(Box::new(S16Board::new(game)))
    }

    fn saves_dir(&self) -> PathBuf {
        self.cfg.saves_dir.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::synthetic_board;

    /// Dossier de ROM vide, propre au test.
    fn driver(tag: &str) -> (S16Driver, PathBuf) {
        let dir = std::env::temp_dir().join(format!("s16_driver_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = |p: PathBuf| p.display().to_string().replace('\\', "/");
        let cfg = Config::parse(&format!(
            "[paths]\nroms_dir = \"{}\"\nsaves_dir = \"{}\"\n",
            path(dir.clone()),
            path(dir.join("saves"))
        ))
        .unwrap();
        (S16Driver::new(cfg), dir)
    }

    #[test]
    fn shinobi_comes_first() {
        let (d, dir) = driver("cat");
        let g = d.games();
        assert_eq!(g[0].name, "shinobi");
        assert_eq!(g.len(), supported_games().len());
        assert!(g.iter().all(|e| !e.available));
        let b: Vec<&str> = g
            .iter()
            .filter(|e| !e.supported)
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(b, ["shinobi5", "shinobi2d", "shinobi6"]);
        assert!(g.iter().all(|e| e.supported == (e.system == "System 16A")));
        assert_eq!(g[0].kind, GameKind::Original);
        assert_eq!(d.default_game().as_deref(), Some("shinobi"));
        assert_eq!(d.saves_dir(), dir.join("saves"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_zip_with_wrong_content_is_not_available() {
        let (d, dir) = driver("bad");
        std::fs::write(dir.join("shinobi.zip"), b"pas un zip").unwrap();
        assert!(!d.games()[0].available);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_errors_name_the_game() {
        let (d, dir) = driver("err");
        for name in ["shinobi", "shinobi5", "zzz"] {
            let err = d.load(name).err().unwrap();
            assert!(err.starts_with(name), "{err}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn savestate_through_the_contract() {
        let mut b: Box<dyn JammaBoard> = Box::new(synthetic_board());
        b.set_dips(&[0xF0, 0x7C]);
        b.run_frame();
        let state = b.save_state();
        b.run_frame();
        b.set_dips(&[0xFF, 0xFC]);
        b.load_state(&state).unwrap();
        assert_eq!(b.frame_count(), 1);
        assert_eq!(b.save_state(), state);
    }

    #[test]
    fn driver_is_send_and_sync() {
        fn check<T: Send + Sync>() {}
        check::<S16Driver>();
    }
}
