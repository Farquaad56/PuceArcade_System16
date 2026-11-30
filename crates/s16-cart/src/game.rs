//! Chargement d'un jeu complet à partir des ROMs et de la configuration.
//! spec: T102 — construction du Game à partir des régions.

use crate::config::Config;
use crate::dips::game_dips;
use crate::error::CartError;
use crate::regions::{build_region, build_region_with_erase};
use crate::romset::{find_set, Protection, RomSet};
use crate::source::sources_for;
use s16_common::{Board, Dips};

/// Jeu chargé en mémoire avec toutes ses régions.
pub struct Game {
    pub set: &'static RomSet,
    /// ROM programme 68000 (256 Ko pour Shinobi 16A).
    pub maincpu: Vec<u8>,
    /// Tuiles graphiques.
    pub tiles: Vec<u8>,
    /// Sprites (gros-boutiste selon spec 05).
    pub sprites: Vec<u16>,
    /// ROM programme Z80 (son).
    pub soundcpu: Vec<u8>,
    /// Programme uPD7751 (échantillons, 16A uniquement).
    pub upd7751: Vec<u8>,
    /// Données uPD7751.
    pub upd7751data: Vec<u8>,
    /// Clé du processeur chiffré, 68000 ou Z80 son (vide si le jeu n'en a pas).
    pub key: Vec<u8>,
    /// Programme du microcontrôleur i8751 (vide si la carte n'en a pas).
    pub mcu: Vec<u8>,
    /// Réglages DIP chargés de la configuration.
    pub dips: Dips,
}

/// Jeux jouables, Shinobi en tête. Chacun a passé l'essai `examples/smoke.rs` avec ses ROM
/// et un contrôle visuel des captures.
pub fn supported_games() -> &'static [&'static str] {
    &[
        "shinobi",
        "shinobi1d",
        "shinobi5",
        "shinobi2d",
        "shinobi6",
        "shinobls",
        "shinoblb",
        "shinobi1",
        "shinobi2",
        "afighter",
        "afightera",
        "afighterc",
        "afighterg",
        "afighterh",
        "alexkidd",
        "alexkidd1",
        "aliensyn",
        "aliensyn2",
        "aliensyn3",
        "aliensyn5",
        "aliensynj",
        "aliensynjo",
        "altbeast5",
        "altbeast5d",
        "altbeastj1",
        "altbeastj3",
        "altbeastj3d",
        "aurail",
        "aurail1",
        "aurail1d",
        "aurailj",
        "aurailjd",
        "bayroute",
        "bayroute1",
        "bayrouted",
        "bayroutej",
        "bayroutejd",
        "bullet",
        "bulletd",
        "cotton",
        "cottond",
        "cottonj",
        "cottonja",
        "cottonjad",
        "cottonjd",
        "cottonu",
        "cottonud",
        "ddux",
        "dduxd",
        "dduxj",
        "dduxjd",
        "eswat",
        "eswatd",
        "eswatj",
        "eswatj1",
        "eswatj1d",
        "eswatjd",
        "eswatu",
        "eswatud",
        "fantzone",
        "fantzone1",
        "fantzonee",
        "fantzonepr",
        "fantzoneta",
        "fpoint",
        "fpoint1",
        "fpoint1d",
        "fpointd",
        "goldnaxe1",
        "goldnaxe1d",
        "goldnaxe3",
        "goldnaxe3d",
        "goldnaxej",
        "goldnaxejd",
        "goldnaxeu",
        "goldnaxeud",
        "mvp",
        "mvpd",
        "mvpj",
        "mvpjd",
        "passsht",
        "passshtd",
        "quartet2a",
        "riotcity",
        "ryukyu",
        "ryukyua",
        "ryukyud",
        "sonicbom",
        "sonicbomd",
        "tetris",
        "tetris1",
        "tetris1d",
        "tetris2",
        "tetris2d",
        "tetris3",
        "tetris3d",
        "tetrisd",
        "timescan",
        "timescan1",
        "timescan3",
        "toryumon",
        "wb31",
        "wb31d",
        "wb32",
        "wb32d",
        "wb33",
        "wb33d",
        "wb34",
        "wb34d",
        "wb35",
        "wb35d",
        "wrestwar1",
        "wrestwar1d",
        "wrestwar2",
        "wrestwar2d",
        "passsht16a",
        "passshta",
        "passshtj",
        "passshtad",
        "passshtjd",
        "sdi",
        "sdia",
        "defense",
        "sdib",
        "sdibl",
        "dunkshot",
        "dunkshota",
        "dunkshoto",
        "altbeast",
        "altbeastj",
        "altbeast6",
        "ddux1",
        "goldnaxe",
        "goldnaxe2",
        "tturfu",
        "wrestwar",
        "tturf",
        "wb3",
        "dumpmtmt",
        "bodyslam",
        "quartet",
        "quarteta",
        "quartet2",
        "shinobi3",
        "shinobi4",
        "altbeast2",
        "altbeast4",
        "aliensyn7",
        "cencourt",
        // System 18
        "shdancer",
        "shdancer1",
        "shdancerj",
    ]
}

/// Charge un jeu complet à partir de la configuration et du nom.
pub fn load_game(cfg: &Config, name: &str) -> Result<Game, CartError> {
    let set = find_set(name).ok_or_else(|| CartError::UnknownGame(name.to_string()))?;

    // Sources de fichiers (dossier ou zip avec repli CRC+taille).
    let src = sources_for(cfg, set);

    // Construire chaque région.
    let maincpu_region = set
        .region("maincpu")
        .ok_or_else(|| CartError::Config(format!("{}: région maincpu manquante", name)))?;
    let maincpu = build_region(name, maincpu_region, &src, cfg.allow_bad_crc)?;

    let tiles_region = set
        .region("tiles")
        .ok_or_else(|| CartError::Config(format!("{}: région tiles manquante", name)))?;
    let tiles = build_region(name, tiles_region, &src, cfg.allow_bad_crc)?;

    // Sprites : charger comme octets puis convertir en u16 gros-boutiste.
    let sprites_region = set
        .region("sprites")
        .ok_or_else(|| CartError::Config(format!("{}: région sprites manquante", name)))?;
    let sprites_bytes = build_region(name, sprites_region, &src, cfg.allow_bad_crc)?;
    let mut sprites = Vec::with_capacity(sprites_bytes.len() / 2);
    for chunk in sprites_bytes.chunks(2) {
        if chunk.len() == 2 {
            sprites.push(u16::from_be_bytes([chunk[0], chunk[1]]));
        }
    }

    let soundcpu_region = set
        .region("soundcpu")
        .ok_or_else(|| CartError::Config(format!("{}: région soundcpu manquante", name)))?;
    // T901 : System 18 utilise ROMREGION_ERASEFF (remplissage à 0xFF).
    let soundcpu = if set.board == Board::System18 {
        build_region_with_erase(name, soundcpu_region, &src, cfg.allow_bad_crc, 0xFF)?
    } else {
        build_region(name, soundcpu_region, &src, cfg.allow_bad_crc)?
    };

    // uPD7751 : optionnel (présent sur 16A).
    let upd7751 = if set.has_upd7751 {
        let region = set
            .region("upd7751")
            .ok_or_else(|| CartError::Config(format!("{}: région upd7751 manquante", name)))?;
        build_region(name, region, &src, cfg.allow_bad_crc)?
    } else {
        Vec::new()
    };

    let upd7751data = if set.has_upd7751 {
        let region = set
            .region("upd7751data")
            .ok_or_else(|| CartError::Config(format!("{}: région upd7751data manquante", name)))?;
        build_region(name, region, &src, cfg.allow_bad_crc)?
    } else {
        Vec::new()
    };

    let key = match set.protection {
        Protection::None | Protection::I8751 | Protection::I8751Sim(_) => Vec::new(),
        Protection::Fd1089(_) | Protection::Fd1094 | Protection::Mc8123 => {
            let region = set
                .region("key")
                .ok_or_else(|| CartError::Config(format!("{name}: région key manquante")))?;
            build_region(name, region, &src, cfg.allow_bad_crc)?
        }
    };

    let mcu = if set.protection == Protection::I8751 {
        let region = set
            .region("mcu")
            .ok_or_else(|| CartError::Config(format!("{name}: région mcu manquante")))?;
        build_region(name, region, &src, cfg.allow_bad_crc)?
    } else {
        Vec::new()
    };

    // DIPs : configuration prioritaire, sinon défauts MAME du jeu.
    let dips = match cfg.dips.get(name).copied() {
        Some(d) => d,
        None => game_dips(name)
            .ok_or_else(|| CartError::Config(format!("{name}: DIP inconnus")))?
            .defaults(),
    };

    Ok(Game {
        set,
        maincpu,
        tiles,
        sprites,
        soundcpu,
        upd7751,
        upd7751data,
        key,
        mcu,
        dips,
    })
}
