//! Carte mémoire System 16A — décodage des adresses du bus 68000.
//! Voir docs/spec/01-memory-map-16a.md.

use crate::cipher::Cipher;
use crate::i8255::Ppi;
use crate::mainbus::{BusEffect, MainBus};
use crate::special_io::SpecialIo;
use s16_common::{Dips, InputState};
use s16_gfx::mem::{VideoCtl, VideoMem};

/// Bus principal System 16A avec décodage mémoire.
pub struct Bus16A {
    pub rom: Vec<u8>,
    /// 68000 chiffré : la ROM reste chiffrée, chaque lecture est déchiffrée.
    pub cipher: Option<Cipher>,
    pub workram: Vec<u16>, // 0x2000 mots (16 Ko)
    pub video: VideoMem,
    pub ctl: VideoCtl,
    pub inputs: InputState,
    pub special: SpecialIo,
    pub dips: Dips,
    pub ppi: Ppi,
}

impl Bus16A {
    /// Crée un bus 16A avec ROM vide et mémoires initialisées.
    pub fn new(rom_size: usize) -> Self {
        Self {
            rom: vec![0xFF; rom_size],
            cipher: None,
            workram: vec![0; 0x2000],
            video: VideoMem::new(),
            ctl: VideoCtl::new(),
            inputs: InputState::default(),
            special: SpecialIo::default(),
            dips: Dips {
                dsw1: 0xFF,
                dsw2: 0xFC,
            },
            ppi: Ppi::new(),
        }
    }

    /// Charge le contenu de la ROM programme.
    pub fn load_rom(&mut self, data: &[u8]) {
        let size = std::cmp::min(data.len(), self.rom.len());
        self.rom[..size].copy_from_slice(&data[..size]);
    }

    /// Décodage d'adresse : applique le masque de miroir et retourne l'offset dans la région.
    fn decode_region(addr: u32, start: u32, end: u32, mirror: u32) -> Option<u32> {
        let masked = (addr & 0xFFFFFF) & !mirror;
        if masked >= start && masked <= end {
            Some(masked - start)
        } else {
            None
        }
    }

    /// Écriture d'un mot avec sélection d'octets (uds = octet haut, lds = octet bas).
    fn write_word(&mut self, addr: u32, uds: bool, lds: bool, data: u16) -> BusEffect {
        // ROM programme : écriture ignorée
        if Self::decode_region(addr, 0x000000, 0x03FFFF, 0x380000).is_some() {
            return BusEffect::None;
        }

        // tileram (0x4000 mots)
        if let Some(offset) = Self::decode_region(addr, 0x400000, 0x407FFF, 0xB88000) {
            let word_addr = offset >> 1;
            Self::write_word_to(&mut self.video.tileram, word_addr as usize, uds, lds, data);
            return BusEffect::None;
        }

        // textram (0x800 mots)
        if let Some(offset) = Self::decode_region(addr, 0x410000, 0x410FFF, 0xB8F000) {
            let word_addr = offset >> 1;
            Self::write_word_to(&mut self.video.textram, word_addr as usize, uds, lds, data);
            return BusEffect::None;
        }

        // sprite RAM (0x400 mots)
        if let Some(offset) = Self::decode_region(addr, 0x440000, 0x4407FF, 0x3BF800) {
            let word_addr = offset >> 1;
            Self::write_word_to(
                &mut self.video.spriteram,
                word_addr as usize,
                uds,
                lds,
                data,
            );
            return BusEffect::None;
        }

        // palette RAM (0x800 mots)
        if let Some(offset) = Self::decode_region(addr, 0x840000, 0x840FFF, 0x3BF000) {
            let word_addr = offset >> 1;
            Self::write_word_to(
                &mut self.video.paletteram,
                word_addr as usize,
                uds,
                lds,
                data,
            );
            return BusEffect::None;
        }

        // E/S (T202, io16a.rs)
        if let Some(offset) = Self::decode_region(addr, 0xC40000, 0xC43FFF, 0x39C000) {
            return self.io_write(offset, lds, data as u8);
        }

        // watchdog : sans effet
        if Self::decode_region(addr, 0xC60000, 0xC6FFFF, 0x000000).is_some() {
            return BusEffect::None;
        }

        // RAM de travail sauvegardée (0x2000 mots)
        if let Some(offset) = Self::decode_region(addr, 0xC70000, 0xC73FFF, 0x38C000) {
            let word_addr = offset >> 1;
            Self::write_word_to(&mut self.workram, word_addr as usize, uds, lds, data);
            return BusEffect::None;
        }

        // Écriture non mappée : ignorée
        BusEffect::None
    }

    /// Écrit un mot dans une région mémoire avec sélection d'octets.
    fn write_word_to(mem: &mut [u16], addr: usize, uds: bool, lds: bool, data: u16) {
        if addr >= mem.len() {
            return;
        }
        let old = mem[addr];
        let mut new_val = old;
        if uds {
            // Octet haut (bits 8-15)
            new_val = (new_val & 0x00FF) | (data & 0xFF00);
        }
        if lds {
            // Octet bas (bits 0-7)
            new_val = (new_val & 0xFF00) | (data & 0x00FF);
        }
        mem[addr] = new_val;
    }

    /// Lecture d'un mot avec décodage d'adresse.
    fn read_word(&mut self, addr: u32) -> u16 {
        if let Some(word) = self.peek_word(addr) {
            return word;
        }

        // E/S (T202, io16a.rs)
        if let Some(offset) = Self::decode_region(addr, 0xC40000, 0xC43FFF, 0x39C000) {
            return self.io_read(offset);
        }

        // watchdog : lecture 0xFFFF ; toute autre lecture non mappée aussi
        0xFFFF
    }

    /// Mot des mémoires (ROM et RAM), sans effet de bord ; `None` ailleurs (E/S comprises).
    pub fn peek_word(&self, addr: u32) -> Option<u16> {
        // ROM programme
        if let Some(offset) = Self::decode_region(addr, 0x000000, 0x03FFFF, 0x380000) {
            return Some(self.read_rom_word(offset, false));
        }

        // tileram
        if let Some(offset) = Self::decode_region(addr, 0x400000, 0x407FFF, 0xB88000) {
            let word_addr = offset >> 1;
            return Some(self.video.tileram[word_addr as usize]);
        }

        // textram
        if let Some(offset) = Self::decode_region(addr, 0x410000, 0x410FFF, 0xB8F000) {
            let word_addr = offset >> 1;
            return Some(self.video.textram[word_addr as usize]);
        }

        // sprite RAM
        if let Some(offset) = Self::decode_region(addr, 0x440000, 0x4407FF, 0x3BF800) {
            let word_addr = offset >> 1;
            return Some(self.video.spriteram[word_addr as usize]);
        }

        // palette RAM
        if let Some(offset) = Self::decode_region(addr, 0x840000, 0x840FFF, 0x3BF000) {
            let word_addr = offset >> 1;
            return Some(self.video.paletteram[word_addr as usize]);
        }

        // RAM de travail sauvegardée
        if let Some(offset) = Self::decode_region(addr, 0xC70000, 0xC73FFF, 0x38C000) {
            let word_addr = offset >> 1;
            return Some(self.workram[word_addr as usize]);
        }

        None
    }

    /// Lecture d'une instruction (codes fonction « programme » du 68000).
    pub fn fetch16(&mut self, addr: u32) -> u16 {
        let word = match Self::decode_region(addr, 0x000000, 0x03FFFF, 0x380000) {
            Some(offset) if self.cipher.is_some() => self.read_rom_word(offset, true),
            _ => self.read16(addr),
        };
        if let Some(chip) = self.cipher.as_mut().and_then(Cipher::fd1094_mut) {
            chip.fetched(addr, word);
        }
        word
    }

    /// Mot de ROM, déchiffré comme instruction ou comme donnée.
    fn read_rom_word(&self, byte_offset: u32, opcode: bool) -> u16 {
        let word = self.raw_rom_word(byte_offset);
        match &self.cipher {
            Some(chip) => chip.rom_word(byte_offset, word, opcode),
            None => word,
        }
    }

    /// Lecture d'un mot ROM (octets adjacents).
    fn raw_rom_word(&self, byte_offset: u32) -> u16 {
        let idx = byte_offset as usize;
        if idx + 1 >= self.rom.len() {
            return 0xFFFF;
        }
        ((self.rom[idx] as u16) << 8) | (self.rom[idx + 1] as u16)
    }
}

impl MainBus for Bus16A {
    fn read16(&mut self, addr: u32) -> u16 {
        self.read_word(addr)
    }

    fn write16(&mut self, addr: u32, uds: bool, lds: bool, data: u16) -> BusEffect {
        self.write_word(addr, uds, lds, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rom_read_and_mirror() {
        let mut bus = Bus16A::new(0x40000);
        // Écrire un mot dans la ROM (pour le test)
        bus.rom[0] = 0xDE;
        bus.rom[1] = 0xAD;

        // Lecture directe
        assert_eq!(bus.read_word(0x000000), 0xDEAD);

        // Miroir à 0x380000
        assert_eq!(bus.read_word(0x380000), 0xDEAD);
    }

    #[test]
    fn rom_write_ignored() {
        let mut bus = Bus16A::new(0x40000);
        bus.rom[0] = 0xFF;
        bus.write_word(0x000000, true, true, 0xBEEF);
        assert_eq!(bus.read_word(0x000000), 0xFFFF); // Inchangé (ROM)
    }

    #[test]
    fn tileram_write_and_mirror() {
        let mut bus = Bus16A::new(0x40000);

        // Écriture dans la tileram
        bus.write_word(0x400000, true, true, 0xBEEF);

        // Lecture directe
        assert_eq!(bus.read_word(0x400000), 0xBEEF);

        // Miroir à 0xF80000 (0xB80000 | 0x400000)
        assert_eq!(bus.read_word(0xF80000), 0xBEEF);
    }

    #[test]
    fn byte_write_selection() {
        let mut bus = Bus16A::new(0x40000);

        // Initialiser à zéro
        bus.write_word(0xC70000, true, true, 0x0000);

        // Écriture octet bas seulement (lds=true, uds=false)
        bus.write_word(0xC70002, false, true, 0x1234);
        assert_eq!(bus.read_word(0xC70002), 0x0034);

        // Écriture octet haut seulement (uds=true, lds=false)
        bus.write_word(0xC70004, true, false, 0xABCD);
        assert_eq!(bus.read_word(0xC70004), 0xAB00);
    }

    #[test]
    fn unmapped_read_returns_ffff() {
        let mut bus = Bus16A::new(0x40000);
        // Adresse non mappée (dans le gap entre ROM et tileram)
        assert_eq!(bus.read_word(0x100000), 0xFFFF);
    }

    #[test]
    fn workram_write_and_read() {
        let mut bus = Bus16A::new(0x40000);

        // Écriture dans la RAM de travail sauvegardée
        bus.write_word(0xC70000, true, true, 0xCAFE);
        assert_eq!(bus.read_word(0xC70000), 0xCAFE);

        // Miroir à 0xFFC000 (0x38C000 | 0xC70000)
        assert_eq!(bus.read_word(0xFFC000), 0xCAFE);
    }

    #[test]
    fn watchdog_read_returns_ffff() {
        let mut bus = Bus16A::new(0x40000);
        // Lecture du watchdog : toujours 0xFFFF
        assert_eq!(bus.read_word(0xC60000), 0xFFFF);
    }

    #[test]
    fn io_area_is_wired_to_io_chips() {
        let mut bus = Bus16A::new(0x40000);
        // PPI : latch du port A à 0, octet haut à 0xFF ; zone non décodée : 0xFFFF.
        assert_eq!(bus.read_word(0xC40000), 0xFF00);
        assert_eq!(bus.read_word(0xC41002), 0xFF00 | u16::from(bus.inputs.p1));
        assert_eq!(bus.read_word(0xC43000), 0xFFFF);
    }

    #[test]
    fn sprite_ram_write_and_read() {
        let mut bus = Bus16A::new(0x40000);

        // Écriture dans la sprite RAM
        bus.write_word(0x440000, true, true, 0x1234);
        assert_eq!(bus.read_word(0x440000), 0x1234);

        // Miroir à 0x7F8000 (0x3BF800 | 0x440000)
        assert_eq!(bus.read_word(0x7F8000), 0x1234);
    }

    #[test]
    fn palette_ram_write_and_read() {
        let mut bus = Bus16A::new(0x40000);

        // Écriture dans la palette RAM
        bus.write_word(0x840000, true, true, 0x5678);
        assert_eq!(bus.read_word(0x840000), 0x5678);

        // Miroir à 0xBF0000 (0x3BF000 | 0x840000)
        assert_eq!(bus.read_word(0xBF0000), 0x5678);
    }

    #[test]
    fn textram_write_and_read() {
        let mut bus = Bus16A::new(0x40000);

        // Écriture dans la textram
        bus.write_word(0x410000, true, true, 0x9ABC);
        assert_eq!(bus.read_word(0x410000), 0x9ABC);

        // Miroir à 0xF9F000 (0xB8F000 | 0x410000)
        assert_eq!(bus.read_word(0xF9F000), 0x9ABC);
    }
}
