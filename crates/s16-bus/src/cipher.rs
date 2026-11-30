//! Le 68000 chiffré d'un jeu, quel qu'il soit. La ROM reste chiffrée : chaque lecture passe ici.

use s16_cart::game::Game;
use s16_cart::romset::Protection;

use crate::fd1089::Fd1089;
use crate::fd1094::{Fd1094, Fd1094State};

#[derive(Clone, Debug)]
pub enum Cipher {
    Fd1089(Fd1089),
    Fd1094(Box<Fd1094>),
}

impl Cipher {
    /// La puce du jeu, s'il en a une ; la clé est retirée de `game`.
    pub fn for_game(game: &mut Game) -> Option<Self> {
        let mut key = || std::mem::take(&mut game.key);
        match game.set.protection {
            // la clé du MC-8123 est celle du Z80 son : elle reste dans `game`
            Protection::None | Protection::Mc8123 => None,
            Protection::I8751 | Protection::I8751Sim(_) => None,
            Protection::Fd1089(kind) => Fd1089::new(kind, key()).map(Self::Fd1089),
            Protection::Fd1094 => Fd1094::new(key()).map(|c| Self::Fd1094(Box::new(c))),
        }
    }

    /// Mot de ROM `word` lu à l'adresse `addr`, comme instruction ou comme donnée.
    pub fn rom_word(&self, addr: u32, word: u16, opcode: bool) -> u16 {
        match self {
            Self::Fd1089(chip) => chip.decrypt(addr, word, opcode),
            Self::Fd1094(chip) if opcode => chip.decrypt(addr, word),
            Self::Fd1094(_) => word,
        }
    }

    pub fn fd1094_mut(&mut self) -> Option<&mut Fd1094> {
        match self {
            Self::Fd1094(chip) => Some(chip),
            Self::Fd1089(_) => None,
        }
    }

    /// État à sauvegarder (le FD1089 n'en a pas).
    pub fn saved_state(&self) -> Option<Fd1094State> {
        match self {
            Self::Fd1094(chip) => Some(chip.state),
            Self::Fd1089(_) => None,
        }
    }
}
