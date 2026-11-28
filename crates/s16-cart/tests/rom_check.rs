//! Test de chargement des ROMs (ignoré par défaut, nécessite s16.toml et les fichiers).
//! spec: T102 — test d'exécution avec ROMs réelles.

use s16_cart::config::Config;
use s16_cart::game::{load_game, supported_games};
use std::path::PathBuf;

#[test]
#[ignore]
fn all_games_load_with_roms() {
    // CARGO_MANIFEST_DIR points to crates/s16-cart during tests.
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let project_root = manifest_dir.parent().unwrap().parent().unwrap();
    let cfg_path = project_root.join("s16.toml");

    let cfg = Config::load(&cfg_path).expect("s16.toml doit exister");

    for name in supported_games() {
        let game = load_game(&cfg, name).unwrap_or_else(|e| panic!("{}: {}", name, e));

        // Vérification de base : maincpu non vide pour tous les jeux
        assert!(!game.maincpu.is_empty(), "{}: maincpu vide", name);

        if *name == "shinobi" {
            // Shinobi 16A : maincpu = 0x40000 octets (256 Ko)
            assert_eq!(
                game.maincpu.len(),
                0x40000,
                "shinobi: maincpu doit faire 0x40000 octets"
            );

            // Les 8 premiers mots forment SSP/PC pairs non nuls (vecteurs de reset)
            let ssp = u16::from_be_bytes([game.maincpu[0], game.maincpu[1]]);
            let pc = u16::from_be_bytes([game.maincpu[2], game.maincpu[3]]);
            assert_ne!(ssp, 0, "shinobi: SSP initial nul");
            assert_ne!(pc, 0, "shinobi: PC initial nul");

            // Sprites : 0x40000 octets (256 Ko) pour Shinobi 16A
            assert_eq!(
                game.sprites.len(),
                0x40000,
                "shinobi: sprites doivent faire 0x40000 octets"
            );
        }
    }
}
