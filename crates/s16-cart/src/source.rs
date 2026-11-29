//! Sources de fichiers ROM (dossier, zip, chaîne).
//! spec: docs/spec/05 §Recherche des fichiers

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::error::CartError;
use crate::romset::RomSet;

/// Source de fichiers ROM.
pub trait FileSource: std::fmt::Debug {
    fn fetch(&self, file: &str, crc: u32) -> Result<Vec<u8>, CartError>;
}

/// Source : dossier local (recherche insensible à la casse, puis CRC récursif).
#[derive(Debug)]
pub struct DirSource {
    pub dir: PathBuf,
}

impl FileSource for DirSource {
    fn fetch(&self, file: &str, crc: u32) -> Result<Vec<u8>, CartError> {
        // 1. Recherche par nom exact (insensible à la casse) dans le dossier racine.
        let path = self.dir.join(file);
        if path.exists() && path.is_file() {
            return fs::read(&path).map_err(|e| CartError::Io(e.to_string()));
        }

        // Recherche insensible à la casse dans le dossier racine uniquement.
        if let Ok(entries) = fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                    continue;
                }
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.eq_ignore_ascii_case(file) {
                    return fs::read(entry.path()).map_err(|e| {
                        CartError::Io(format!("lecture de {} : {}", entry.path().display(), e))
                    });
                }
            }
        }

        // 2. Repli CRC + taille sur TOUTES les entrées (sous-dossiers compris).
        let mut candidates = Vec::new();
        collect_files(&self.dir, &mut candidates);
        candidates.sort(); // déterministe

        for path in &candidates {
            if !path.is_file() {
                continue;
            }
            match fs::read(path) {
                Ok(data) => {
                    let file_crc = s16_common::crc::crc32(&data);
                    if file_crc == crc && !data.is_empty() {
                        return Ok(data);
                    }
                }
                Err(_) => continue,
            }
        }

        Err(CartError::MissingFile {
            set: String::new(),
            file: file.to_string(),
            crc,
        })
    }
}

/// Collecte tous les fichiers (récursif) dans un dossier.
fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                out.push(path);
            } else if path.is_dir() {
                collect_files(&path, out);
            }
        }
    }
}

/// Source : fichier zip (recherche par nom insensible à la casse, puis CRC).
#[derive(Debug)]
pub struct ZipSource {
    pub path: PathBuf,
}

impl FileSource for ZipSource {
    fn fetch(&self, file: &str, crc: u32) -> Result<Vec<u8>, CartError> {
        let mut archive =
            zip::ZipArchive::new(fs::File::open(&self.path).map_err(|e| {
                CartError::Io(format!("ouverture de {} : {}", self.path.display(), e))
            })?)
            .map_err(|e| {
                CartError::Io(format!(
                    "archive zip {} invalide : {}",
                    self.path.display(),
                    e
                ))
            })?;

        // 1. Recherche par nom insensible à la casse.
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| CartError::Io(e.to_string()))?;
            if !entry.is_dir() {
                let name = entry.name().to_owned();
                if name.eq_ignore_ascii_case(file) {
                    let mut data = Vec::new();
                    entry
                        .read_to_end(&mut data)
                        .map_err(|e| CartError::Io(e.to_string()))?;
                    return Ok(data);
                }
            }
        }

        // 2. Recherche par CRC32 + taille sur toutes les entrées (sous-dossiers compris).
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| CartError::Io(e.to_string()))?;
            if !entry.is_dir() && entry.crc32() == crc {
                let mut data = Vec::new();
                entry
                    .read_to_end(&mut data)
                    .map_err(|e| CartError::Io(e.to_string()))?;
                return Ok(data);
            }
        }

        Err(CartError::MissingFile {
            set: String::new(),
            file: file.to_string(),
            crc,
        })
    }
}

/// Source en chaîne : essaie chaque source dans l'ordre.
#[derive(Debug)]
pub struct ChainSource {
    pub sources: Vec<Box<dyn FileSource>>,
}

impl FileSource for ChainSource {
    fn fetch(&self, file: &str, crc: u32) -> Result<Vec<u8>, CartError> {
        let mut last_err = None;
        for source in &self.sources {
            match source.fetch(file, crc) {
                Ok(data) => return Ok(data),
                Err(CartError::MissingFile { .. }) => continue,
                Err(e) => {
                    last_err = Some(e);
                    break;
                }
            }
        }

        if let Some(err) = last_err {
            Err(err)
        } else {
            Err(CartError::MissingFile {
                set: String::new(),
                file: file.to_string(),
                crc,
            })
        }
    }
}

/// Construit la chaîne de sources pour un jeu donné.
/// Ordre : <roms>/<name>.zip, <roms>/<name>/, puis parent si non vide.
pub fn sources_for(cfg: &Config, info: &RomSet) -> ChainSource {
    let mut sources: Vec<Box<dyn FileSource>> = Vec::new();

    // Zip du jeu.
    let game_zip = cfg.roms_dir.join(format!("{}.zip", info.name));
    if game_zip.exists() {
        sources.push(Box::new(ZipSource { path: game_zip }));
    }

    // Dossier du jeu.
    let game_dir = cfg.roms_dir.join(info.name);
    if game_dir.is_dir() {
        sources.push(Box::new(DirSource { dir: game_dir }));
    }

    // Parent (si non vide).
    if let Some(parent) = info.parent {
        let parent_zip = cfg.roms_dir.join(format!("{}.zip", parent));
        if parent_zip.exists() {
            sources.push(Box::new(ZipSource { path: parent_zip }));
        }

        let parent_dir = cfg.roms_dir.join(parent);
        if parent_dir.is_dir() {
            sources.push(Box::new(DirSource { dir: parent_dir }));
        }
    }

    ChainSource { sources }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::romset::RomBoard;
    use std::io::Write;
    use tempfile::TempDir;

    fn make_config(roms_dir: PathBuf) -> Config {
        Config {
            roms_dir,
            saves_dir: PathBuf::from("saves"),
            mame: None,
            game: "test".to_string(),
            allow_bad_crc: false,
            dips: std::collections::BTreeMap::new(),
        }
    }

    fn make_romset(name: &'static str, parent: Option<&'static str>) -> RomSet {
        RomSet {
            name,
            parent,
            title: "Test",
            board: s16_common::Board::System16A,
            rom_board: RomBoard::None,
            has_upd7751: false,
            alt_tiles: false,
            vertical: false,
            protection: crate::romset::Protection::None,
            controls: crate::romset::Controls::Standard,
            regions: &[],
        }
    }

    #[test]
    fn dir_source_case_insensitive() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("AB.BIN"), [1, 2, 3]).unwrap();

        let source = DirSource {
            dir: tmp.path().to_path_buf(),
        };
        let data = source.fetch("ab.bin", 0).unwrap();
        assert_eq!(data, vec![1, 2, 3]);
    }

    #[test]
    fn dir_source_missing_file() {
        let tmp = TempDir::new().unwrap();
        let source = DirSource {
            dir: tmp.path().to_path_buf(),
        };
        let result = source.fetch("missing.bin", 0);
        assert!(matches!(result, Err(CartError::MissingFile { .. })));
    }

    #[test]
    fn zip_source_case_insensitive() {
        let tmp = TempDir::new().unwrap();
        let zip_path = tmp.path().join("test.zip");

        {
            let file = fs::File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file::<&str, ()>(
                    "x.rom",
                    zip::write::FileOptions::default()
                        .compression_method(zip::CompressionMethod::Stored),
                )
                .unwrap();
            writer.write_all(&[1, 2, 3]).unwrap();
            writer.finish().unwrap();
        }

        let source = ZipSource { path: zip_path };
        let data = source.fetch("X.ROM", 0).unwrap();
        assert_eq!(data, vec![1, 2, 3]);
    }

    #[test]
    fn zip_source_by_crc() {
        let tmp = TempDir::new().unwrap();
        let zip_path = tmp.path().join("test.zip");

        {
            let file = fs::File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file::<&str, ()>(
                    "x.rom",
                    zip::write::FileOptions::default()
                        .compression_method(zip::CompressionMethod::Stored),
                )
                .unwrap();
            writer.write_all(&[1, 2, 3]).unwrap();
            writer.finish().unwrap();
        }

        let source = ZipSource { path: zip_path };
        let crc = s16_common::crc::crc32(&[1, 2, 3]);
        let data = source.fetch("autre", crc).unwrap();
        assert_eq!(data, vec![1, 2, 3]);
    }

    #[test]
    fn chain_source_fallback() {
        let tmp1 = TempDir::new().unwrap();
        let tmp2 = TempDir::new().unwrap();

        fs::write(tmp2.path().join("file.bin"), [4, 5, 6]).unwrap();

        let chain = ChainSource {
            sources: vec![
                Box::new(DirSource {
                    dir: tmp1.path().to_path_buf(),
                }),
                Box::new(DirSource {
                    dir: tmp2.path().to_path_buf(),
                }),
            ],
        };

        let data = chain.fetch("file.bin", 0).unwrap();
        assert_eq!(data, vec![4, 5, 6]);
    }

    #[test]
    fn sources_for_builds_chain() {
        let tmp = TempDir::new().unwrap();
        let cfg = make_config(tmp.path().to_path_buf());

        fs::write(tmp.path().join("mygame.zip"), []).unwrap();

        let info = make_romset("mygame", None);
        let chain = sources_for(&cfg, &info);
        assert_eq!(chain.sources.len(), 1); // Seulement le zip du jeu.
    }

    #[test]
    fn sources_for_with_parent() {
        let tmp = TempDir::new().unwrap();
        let cfg = make_config(tmp.path().to_path_buf());

        fs::write(tmp.path().join("child.zip"), []).unwrap();
        fs::create_dir(tmp.path().join("parent")).unwrap();

        let info = make_romset("child", Some("parent"));
        let chain = sources_for(&cfg, &info);
        assert_eq!(chain.sources.len(), 2); // Zip enfant + dossier parent.
    }

    #[test]
    fn dir_source_recursive_crc_fallback() {
        // Test spec: fichier dans sous-dossier trouvé par CRC
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("shinobi2d")).unwrap();
        fs::write(tmp.path().join("shinobi2d/bootleg.bin"), [1, 2, 3, 4]).unwrap();

        let source = DirSource {
            dir: tmp.path().to_path_buf(),
        };
        // Demande par nom inexistant mais CRC correct -> doit trouver le fichier dans shinobi2d/
        let crc = s16_common::crc::crc32(&[1, 2, 3, 4]);
        let data = source.fetch("epr-x.a4", crc).unwrap();
        assert_eq!(data, vec![1, 2, 3, 4]);
    }

    #[test]
    fn dir_source_exact_name_wins_over_crc() {
        // Test spec: nom exact présent avec mauvais contenu et bon CRC ailleurs -> nom exact gagne si son CRC est bon
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("epr-x.a4"), [1, 2, 3, 4]).unwrap();
        fs::create_dir_all(tmp.path().join("sub")).unwrap();
        fs::write(tmp.path().join("sub/other.bin"), [5, 6, 7, 8]).unwrap();

        let source = DirSource {
            dir: tmp.path().to_path_buf(),
        };
        // Nom exact présent -> doit le retourner même si CRC ne correspond pas (le CRC est vérifié plus tard)
        let crc_other = s16_common::crc::crc32(&[5, 6, 7, 8]);
        let data = source.fetch("epr-x.a4", crc_other).unwrap();
        assert_eq!(data, vec![1, 2, 3, 4]); // Nom exact gagne
    }

    #[test]
    fn zip_source_subdir_crc_fallback() {
        // Test spec: fichier dans sous-dossier du zip trouvé par CRC
        let tmp = TempDir::new().unwrap();
        let zip_path = tmp.path().join("shinobi.zip");

        {
            let file = fs::File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            // Fichier dans sous-dossier du zip
            writer
                .start_file::<&str, ()>(
                    "shinobi2d/bootleg.bin",
                    zip::write::FileOptions::default()
                        .compression_method(zip::CompressionMethod::Stored),
                )
                .unwrap();
            writer.write_all(&[1, 2, 3, 4]).unwrap();
            writer.finish().unwrap();
        }

        let source = ZipSource { path: zip_path };
        // Demande par nom inexistant mais CRC correct -> doit trouver le fichier dans shinobi2d/ du zip
        let crc = s16_common::crc::crc32(&[1, 2, 3, 4]);
        let data = source.fetch("epr-x.a4", crc).unwrap();
        assert_eq!(data, vec![1, 2, 3, 4]);
    }
}
