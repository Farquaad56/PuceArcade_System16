//! s16-gui — PuceArcade System16 sur le frontal JAMMA (T603).
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;

use puce_jamma_gui::about::About;
use puce_jamma_gui::AppOptions;
use s16_cart::config::Config;
use s16_gui::S16Driver;

/// Nom affiché dans la fenêtre et dans « À propos ».
const NAME: &str = "PuceArcade System16";

fn main() -> ExitCode {
    let cfg = match Config::load(Path::new(Config::DEFAULT_PATH)) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("Configuration illisible ({}) : {e}", Config::DEFAULT_PATH);
            eprintln!("Copier s16.example.toml en s16.toml et y indiquer le dossier des ROM.");
            return ExitCode::FAILURE;
        }
    };
    let opts = AppOptions {
        window_title: NAME.into(),
        config_dir: ".".into(),
        bezels_dir: Some("bezels".into()),
        about: Some(About {
            name: NAME.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            text: "Projet d'émulateur en Rust Par Le Garrec Sebastien".into(),
            license_name: "PuceArcade — usage non commercial, tous droits réservés".into(),
            license_text: include_str!("../../../LICENSE").into(),
        }),
    };
    match puce_jamma_gui::run(Box::new(S16Driver::new(cfg)), opts) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Erreur du frontal : {e}");
            ExitCode::FAILURE
        }
    }
}
