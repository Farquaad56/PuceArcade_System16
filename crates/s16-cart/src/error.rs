//! Erreurs de chargement et configuration des cartouches System 16.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CartError {
    Io(String),
    Config(String),
    MissingFile {
        set: String,
        file: String,
        crc: u32,
    },
    BadSize {
        file: String,
        expected: usize,
        got: usize,
    },
    BadCrc {
        file: String,
        expected: u32,
        got: u32,
    },
    OutOfRegion {
        file: String,
    },
    UnknownGame(String),
}

impl std::fmt::Display for CartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CartError::Io(msg) => write!(f, "erreur E/S : {}", msg),
            CartError::Config(msg) => write!(f, "configuration invalide : {}", msg),
            CartError::MissingFile { set, file, crc } => {
                write!(
                    f,
                    "fichier manquant dans le romset {} : {} (CRC {:08X})",
                    set, file, crc
                )
            }
            CartError::BadSize {
                file,
                expected,
                got,
            } => {
                write!(
                    f,
                    "taille incorrecte pour {} : attendu {} octets, obtenu {}",
                    file, expected, got
                )
            }
            CartError::BadCrc {
                file,
                expected,
                got,
            } => {
                write!(
                    f,
                    "CRC incorrect pour {} : attendu {:08X}, obtenu {:08X}",
                    file, expected, got
                )
            }
            CartError::OutOfRegion { file } => {
                write!(f, "déplacement hors de la région du fichier {}", file)
            }
            CartError::UnknownGame(name) => write!(f, "jeu inconnu : {}", name),
        }
    }
}

impl std::error::Error for CartError {}
