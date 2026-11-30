//! Types des romsets (interface GELÉE, utilisée par le fichier généré `romsets_data.rs`).
//! spec: docs/spec/05-romsets.md

use s16_common::Board;

/// Une instruction de chargement, dans l'ordre des macros ROM_* de MAME.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    /// ROM_LOAD : `len` octets contigus à `offset`.
    Bytes {
        file: &'static str,
        offset: u32,
        len: u32,
        crc: u32,
    },
    /// ROM_LOAD16_BYTE : un octet sur deux à partir de `offset`.
    Byte16 {
        file: &'static str,
        offset: u32,
        len: u32,
        crc: u32,
    },
    /// ROM_CONTINUE : suite du fichier précédent, même mode, nouvel offset.
    Continue { offset: u32, len: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    /// "maincpu", "tiles", "sprites", "soundcpu", "upd7751", "upd7751data", "key".
    pub name: &'static str,
    pub size: u32,
    pub loads: &'static [Load],
}

/// Carte ROM d'un System 16B (None sur 16A).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RomBoard {
    None,
    /// 171-5358 avec petites ROM programme (fenêtres à 0, 0x10000 et 0x20000).
    B5358Small,
    B5358,
    B5521,
    /// 171-5704 : câblé comme la 5521.
    B5704,
    B5797,
    /// Shadow Dancer (System 18).
    S18Shadow,
}

/// Variante du 68000 chiffré Hitachi FD1089.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fd1089Kind {
    A,
    B,
}

/// Protection du 68000 émulée.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    None,
    Fd1089(Fd1089Kind),
    Fd1094,
    /// 68000 en clair, Z80 son chiffré NEC MC-8123.
    Mc8123,
    /// 68000 en clair, microcontrôleur i8751 sur la carte.
    I8751,
    /// i8751 remplacé par une simulation, comme dans MAME.
    I8751Sim(McuSim),
}

/// Jeux dont le i8751 est simulé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McuSim {
    ToughTurf,
    WonderBoy3,
    DumpMatsumoto,
}

/// Panneau de commandes. `Standard` : manche et 3 boutons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Controls {
    Standard,
    /// Passing Shot 4 joueurs, 16A : un seul port lu à tour de rôle.
    PassingShot16A,
    /// Passing Shot 4 joueurs, 16B : un port par joueur.
    PassingShotJ,
    /// SDI / Defense : manche, trackball et un bouton.
    Sdi,
    /// Dunk Shot : un trackball et deux boutons par joueur.
    DunkShot,
    /// Quartet : quatre manettes à deux boutons, une pièce et un service chacune.
    Quartet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RomSet {
    pub name: &'static str,
    pub parent: Option<&'static str>,
    pub title: &'static str,
    pub board: Board,
    pub rom_board: RomBoard,
    /// 16A : le uPD7751 est monté (échantillons).
    pub has_upd7751: bool,
    /// 16B : décodage « alternatif » des mots de tuile (MAME TILEMAP_16B_ALT).
    pub alt_tiles: bool,
    /// Écran vertical (MAME ROT270).
    pub vertical: bool,
    pub protection: Protection,
    pub controls: Controls,
    pub regions: &'static [Region],
}

pub fn find_set(name: &str) -> Option<&'static RomSet> {
    crate::romsets_data::SETS.iter().find(|s| s.name == name)
}

impl RomSet {
    pub fn region(&self, name: &str) -> Option<&'static Region> {
        self.regions.iter().find(|r| r.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shdancer_romset_regions() {
        let set = find_set("shdancer").unwrap();
        assert_eq!(set.board, Board::System18);
        assert_eq!(set.rom_board, RomBoard::S18Shadow);
        assert_eq!(set.protection, Protection::None);

        // maincpu: 0x80000 (2 ROMs)
        let main = set.region("maincpu").unwrap();
        assert_eq!(main.size, 0x80000);
        assert_eq!(main.loads.len(), 2);

        // tiles: 0xC0000 (3 ROMs)
        let tiles = set.region("tiles").unwrap();
        assert_eq!(tiles.size, 0xC0000);
        assert_eq!(tiles.loads.len(), 3);

        // sprites: 0x200000 (8 ROMs)
        let sprites = set.region("sprites").unwrap();
        assert_eq!(sprites.size, 0x200000);
        assert_eq!(sprites.loads.len(), 8);

        // soundcpu: 0x200000 (2 ROMs)
        let sound = set.region("soundcpu").unwrap();
        assert_eq!(sound.size, 0x200000);
        assert_eq!(sound.loads.len(), 2);
    }

    #[test]
    fn shdancer_variants_have_parent() {
        let j = find_set("shdancerj").unwrap();
        let us = find_set("shdancer1").unwrap();
        assert_eq!(j.parent, Some("shdancer"));
        assert_eq!(us.parent, Some("shdancer"));
    }

    #[test]
    fn shdancer_dips() {
        let dips = crate::dips::game_dips("shdancer").unwrap();
        // Bank 1 (coinage): default 0xFF
        assert_eq!(dips.default1, 0xFF);
        // Bank 2 (DSW): default 0xFD (bits: 0x01|0x00|0x0c|0x30|0xc0)
        assert_eq!(dips.default2, 0xFD);

        // Lives switch has mask 0x0C
        let lives = dips.dsw2.iter().find(|s| s.name == "Lives").unwrap();
        assert_eq!(lives.mask, 0x0C);
    }

    #[test]
    fn catalog_system18_count() {
        use crate::catalog::{catalog, CatalogSystem};
        let count = |s| catalog().iter().filter(|g| g.system == s).count();
        assert_eq!(count(CatalogSystem::S16A), 41);
        assert_eq!(count(CatalogSystem::S16B), 141);
        assert_eq!(count(CatalogSystem::S18), 52);
    }

    #[test]
    fn shdancer_soundcpu_eraseff() {
        // Without ROMs, we can't actually load the region. This test verifies
        // that the romset definition has the correct soundcpu size for System 18.
        let set = find_set("shdancer").unwrap();
        assert_eq!(set.board, Board::System18);
        let sound = set.region("soundcpu").unwrap();
        assert_eq!(sound.size, 0x200000);
    }

    #[test]
    #[ignore]
    fn shdancer_soundcpu_eraseff_with_roms() {
        // With ROMs present, verify that unloaded areas are filled with 0xFF.
        let cfg = crate::config::Config {
            roms_dir: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../roms"),
            saves_dir: std::path::PathBuf::from("saves"),
            mame: None,
            game: "shdancer".to_string(),
            allow_bad_crc: true,
            dips: Default::default(),
        };
        let game = crate::game::load_game(&cfg, "shdancer").unwrap();
        // Bytes outside loaded ROM intervals should be 0xFF (ROMREGION_ERASEFF)
        assert_eq!(game.soundcpu[0x20000], 0xFF);
        assert_eq!(game.soundcpu[0x1FFFFF], 0xFF);
    }
}
