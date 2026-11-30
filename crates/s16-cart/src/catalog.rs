//! Catalogue de tous les jeux des pilotes MAME System 16A / 16B (jouables ou non).
//! La table `catalog_data.rs` est générée par tools/gen_romsets.py.

use crate::config::Config;

/// Système d'un jeu, d'après son pilote (et sa machine) MAME.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogSystem {
    S16A,
    S16B,
    S16C,
    S18,
}

impl CatalogSystem {
    pub fn label(self) -> &'static str {
        match self {
            CatalogSystem::S16A => "System 16A",
            CatalogSystem::S16B => "System 16B",
            CatalogSystem::S16C => "System 16C",
            CatalogSystem::S18 => "System 18",
        }
    }
}

/// Une ligne `GAME` de MAME.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalogGame {
    pub name: &'static str,
    pub parent: Option<&'static str>,
    pub title: &'static str,
    pub maker: &'static str,
    pub system: CatalogSystem,
}

/// Les jeux, dans l'ordre des pilotes MAME.
pub fn catalog() -> &'static [CatalogGame] {
    crate::catalog_data::GAMES
}

/// L'archive `<jeu>.zip` ou le dossier `<jeu>/` est présent (contenu non vérifié).
pub fn rom_present(cfg: &Config, name: &str) -> bool {
    cfg.roms_dir.join(format!("{name}.zip")).is_file() || cfg.roms_dir.join(name).is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::supported_games;
    use crate::romset::find_set;
    use s16_common::Board;

    fn get(name: &str) -> &'static CatalogGame {
        catalog().iter().find(|g| g.name == name).unwrap()
    }

    #[test]
    fn both_mame_drivers_are_listed() {
        let count = |s| catalog().iter().filter(|g| g.system == s).count();
        assert_eq!(catalog().len(), 236);
        assert_eq!(count(CatalogSystem::S16A), 41);
        assert_eq!(count(CatalogSystem::S16B), 141);
        assert_eq!(count(CatalogSystem::S16C), 2);
        assert_eq!(count(CatalogSystem::S18), 52);
        assert_eq!(get("bodyslam").system, CatalogSystem::S16A);
        assert_eq!(get("goldnaxe").system, CatalogSystem::S16B);
        assert_eq!(get("fantzn2x").system, CatalogSystem::S16C);
        assert_eq!(get("quartet2a").parent, Some("quartet"));
    }

    #[test]
    fn names_are_unique_and_parents_exist() {
        let mut names: Vec<_> = catalog().iter().map(|g| g.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), catalog().len());
        for parent in catalog().iter().filter_map(|g| g.parent) {
            assert!(names.binary_search(&parent).is_ok(), "{parent}");
        }
    }

    #[test]
    fn supported_games_agree_with_their_romsets() {
        assert_eq!(supported_games().len(), 152);
        for name in ["shdancer", "shdancer1", "shdancerj"] {
            assert!(supported_games().contains(&name), "{name}");
        }
        for name in supported_games() {
            let (g, set) = (get(name), find_set(name).unwrap());
            assert_eq!(g.title, set.title);
            assert_eq!(g.parent, set.parent);
            let system = match set.board {
                Board::System16A => CatalogSystem::S16A,
                // T917 : System 18 est mappé sur S18 dans le catalogue.
                Board::System16B => CatalogSystem::S16B,
                Board::System18 => CatalogSystem::S18,
            };
            assert_eq!(g.system, system, "{name}");
        }
    }
}
