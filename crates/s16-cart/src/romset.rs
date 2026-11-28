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
    /// "maincpu", "tiles", "sprites", "soundcpu", "upd7751", "upd7751data".
    pub name: &'static str,
    pub size: u32,
    pub loads: &'static [Load],
}

/// Carte ROM d'un System 16B (None sur 16A).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RomBoard {
    None,
    B5358,
    B5521,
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
