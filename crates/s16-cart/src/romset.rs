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
