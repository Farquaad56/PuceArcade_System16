//! `S16Driver` : catalogue et chargement des jeux System 16 pour le frontal JAMMA (T602).

use std::path::PathBuf;
use std::sync::OnceLock;

use puce_jamma::board::JammaBoard;
use puce_jamma::driver::{BoardDriver, GameEntry, GameKind};
use s16_cart::catalog::{catalog, rom_present, CatalogGame};
use s16_cart::config::Config;
use s16_cart::game::{load_game, supported_games};

use crate::board::S16Board;

pub struct S16Driver {
    cfg: Config,
    /// Catalogue calculé une seule fois : le frontal appelle `games()` à chaque image
    /// tant que la liste des jeux est ouverte, et vérifier les CRC relit toutes les ROM.
    catalogue: OnceLock<Vec<GameEntry>>,
}

impl S16Driver {
    pub fn new(cfg: Config) -> S16Driver {
        S16Driver {
            cfg,
            catalogue: OnceLock::new(),
        }
    }

    /// Jeu jouable : disponible quand toutes ses ROM sont trouvées et passent le CRC.
    /// Autre jeu : disponible quand son archive est là (« non pris en charge » dans la liste).
    fn entry(&self, game: &CatalogGame) -> GameEntry {
        let supported = supported_games().contains(&game.name);
        let parent = game.parent.unwrap_or_default();
        let available = if supported {
            load_game(&self.cfg, game.name).is_ok()
        } else {
            rom_present(&self.cfg, game.name)
        };
        GameEntry {
            name: game.name.into(),
            title: game.title.into(),
            parent: parent.into(),
            available,
            supported,
            kind: GameKind::from_mame(parent, game.maker, game.title),
            system: game.system.label().into(),
        }
    }
}

/// Ordre d'affichage : les jeux jouables dans l'ordre de `supported_games()` (Shinobi en
/// tête), puis les autres par famille, le parent avant ses clones.
fn ordered_catalog() -> Vec<&'static CatalogGame> {
    let supported = supported_games();
    let mut games: Vec<&CatalogGame> = catalog().iter().collect();
    games.sort_by_key(|g| {
        let rank = supported.iter().position(|n| *n == g.name);
        (
            rank.unwrap_or(supported.len()),
            g.parent.unwrap_or(g.name),
            g.parent.is_some(),
            g.name,
        )
    });
    games
}

impl BoardDriver for S16Driver {
    fn system_name(&self) -> &str {
        "Sega System 16"
    }

    /// Tous les jeux des pilotes System 16A et 16B, les jouables en tête.
    fn games(&self) -> Vec<GameEntry> {
        self.catalogue
            .get_or_init(|| ordered_catalog().iter().map(|g| self.entry(g)).collect())
            .clone()
    }

    fn default_game(&self) -> Option<String> {
        Some(self.cfg.game.clone()).filter(|g| !g.is_empty())
    }

    fn load(&self, name: &str) -> Result<Box<dyn JammaBoard>, String> {
        let known = supported_games().contains(&name);
        if !known {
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
        let head: Vec<&str> = g.iter().take(5).map(|e| e.name.as_str()).collect();
        assert_eq!(head, supported_games()[..5]);
        // T901 : 41 S16A + 141 S16B + 2 S16C + 52 S18 = 236 jeux au catalogue.
        assert_eq!(g.len(), 236);
        assert!(g.iter().all(|e| !e.available));
        // T920 : les trois sets de Shadow Dancer (System 18) s'ajoutent.
        assert_eq!(g.iter().filter(|e| e.supported).count(), 152);
        assert_eq!(g[0].kind, GameKind::Original);
        assert_eq!(d.default_game().as_deref(), Some("shinobi"));
        assert_eq!(d.saves_dir(), dir.join("saves"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn systems_are_told_apart_and_clones_follow_their_parent() {
        let (d, dir) = driver("sys");
        let g = d.games();
        let count = |s: &str| g.iter().filter(|e| e.system == s).count();
        // T901 : System 18 ajouté au catalogue.
        let counts = [
            count("System 16A"),
            count("System 16B"),
            count("System 16C"),
            count("System 18"),
        ];
        assert_eq!(counts, [41, 141, 2, 52]);
        let at = |n: &str| g.iter().position(|e| e.name == n).unwrap();
        assert_eq!(at("quarteta"), at("quartet") + 1);
        assert_eq!(g[at("quarteta")].parent, "quartet");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_present_but_unsupported_game_is_listed_and_not_loadable() {
        let (d, dir) = driver("uns");
        std::fs::write(dir.join("hwchamp.zip"), b"x").unwrap();
        let g = d.games();
        let champ = g.iter().find(|e| e.name == "hwchamp").unwrap();
        assert!(champ.available && !champ.supported);
        assert_eq!(g.iter().filter(|e| e.available).count(), 1);
        let err = d.load("hwchamp").err().unwrap();
        assert!(err.contains("non pris en charge"), "{err}");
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
