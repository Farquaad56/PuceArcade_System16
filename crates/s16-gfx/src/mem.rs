//! Structures de mémoire vidéo System 16 (gelées, voir ARCHITECTURE.md).

/// Mémoire vidéo complète : tuiles, texte, sprites, palette.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct VideoMem {
    pub tileram: Vec<u16>,    // 0x8000 mots (32 Ko)
    pub textram: Vec<u16>,    // 0x800 mots (4 Ko)
    pub spriteram: Vec<u16>,  // 0x400 mots (2 Ko)
    pub paletteram: Vec<u16>, // 0x800 mots (4 Ko)
}

impl VideoMem {
    /// Crée une mémoire vidéo vide (tous les mots à zéro).
    pub fn new() -> Self {
        Self {
            tileram: vec![0; 0x8000],
            textram: vec![0; 0x800],
            spriteram: vec![0; 0x400],
            paletteram: vec![0; 0x800],
        }
    }
}

impl Default for VideoMem {
    fn default() -> Self {
        Self::new()
    }
}

/// Contrôles vidéo (mis à jour via les ports PPI).
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct VideoCtl {
    pub display: bool,      // affichage actif (false = image noire)
    pub flip: bool,         // écran retourné
    pub rowscroll: bool,    // défilement par ligne
    pub colscroll: bool,    // défilement par colonne
    pub tile_bank: [u8; 2], // banques de tuiles (défaut [0,1])
    /// Couches dessinées (débogueur) : bits `layer::*`. Hors savestate.
    #[serde(skip, default = "all_layers")]
    pub layer_mask: u8,
}

fn all_layers() -> u8 {
    0xFF
}

impl VideoCtl {
    /// Contrôles par défaut : tout false, tile_bank [0,1].
    pub fn new() -> Self {
        Self {
            display: false,
            flip: false,
            rowscroll: false,
            colscroll: false,
            tile_bank: [0, 1],
            layer_mask: all_layers(),
        }
    }
}

impl Default for VideoCtl {
    fn default() -> Self {
        Self::new()
    }
}

/// Latches de défilement 16B (page, yscroll, xscroll par plan).
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Latch16B {
    pub page: [u16; 4],
    pub yscroll: [u16; 4],
    pub xscroll: [u16; 4],
}

impl Latch16B {
    /// Latches à zéro.
    pub fn new() -> Self {
        Self {
            page: [0; 4],
            yscroll: [0; 4],
            xscroll: [0; 4],
        }
    }
}

impl Default for Latch16B {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_mem_sizes() {
        let mem = VideoMem::new();
        assert_eq!(mem.tileram.len(), 0x8000);
        assert_eq!(mem.textram.len(), 0x800);
        assert_eq!(mem.spriteram.len(), 0x400);
        assert_eq!(mem.paletteram.len(), 0x800);
    }

    #[test]
    fn video_ctl_defaults() {
        let ctl = VideoCtl::new();
        assert!(!ctl.display);
        assert!(!ctl.flip);
        assert!(!ctl.rowscroll);
        assert!(!ctl.colscroll);
        assert_eq!(ctl.tile_bank, [0, 1]);
        assert_eq!(ctl.layer_mask, 0xFF);
    }

    #[test]
    fn latch_16b_defaults() {
        let latch = Latch16B::new();
        for i in 0..4 {
            assert_eq!(latch.page[i], 0);
            assert_eq!(latch.yscroll[i], 0);
            assert_eq!(latch.xscroll[i], 0);
        }
    }
}
