//! Construction des régions mémoire à partir des instructions de chargement.
//! spec: docs/spec/05-romsets.md §Construction

use crate::error::CartError;
use crate::romset::{Load, Region};
use crate::source::FileSource;

/// Construit une région mémoire en suivant les instructions de chargement.
pub fn build_region(
    _set: &str,
    region: &Region,
    src: &dyn FileSource,
    allow_bad_crc: bool,
) -> Result<Vec<u8>, CartError> {
    build_region_with_erase(_set, region, src, allow_bad_crc, 0)
}

/// Variante de build_region avec valeur d'effacement personnalisée (MAME ROMREGION_ERASE*).
pub fn build_region_with_erase(
    _set: &str,
    region: &Region,
    src: &dyn FileSource,
    allow_bad_crc: bool,
    erase: u8,
) -> Result<Vec<u8>, CartError> {
    let mut buf = vec![erase; region.size as usize];

    // Instructions sont traitées séquentiellement ; Continue reprend le fichier précédent.
    let mut current_file: Option<&'static str> = None;
    let mut current_data: Option<Vec<u8>> = None;
    let mut consumed: u32 = 0;
    let mut mode_is_byte16 = false;

    for load in region.loads {
        match *load {
            Load::Bytes {
                file,
                offset,
                len,
                crc,
            } => {
                current_file = Some(file);
                current_data = None;
                consumed = 0;
                mode_is_byte16 = false;

                let data = src.fetch(file, crc)?;
                if !allow_bad_crc && s16_common::crc::crc32(&data) != crc {
                    return Err(CartError::BadCrc {
                        file: file.to_string(),
                        expected: crc,
                        got: s16_common::crc::crc32(&data),
                    });
                }

                if data.len() < (len as usize) + consumed as usize {
                    return Err(CartError::BadSize {
                        file: file.to_string(),
                        expected: (len as usize) + consumed as usize,
                        got: data.len(),
                    });
                }

                let slice = &data[consumed as usize..(consumed + len) as usize];
                if offset as usize + len as usize > buf.len() {
                    return Err(CartError::OutOfRegion {
                        file: file.to_string(),
                    });
                }
                buf[offset as usize..(offset + len) as usize].copy_from_slice(slice);
                consumed += len;
            }

            Load::Byte16 {
                file,
                offset,
                len,
                crc,
            } => {
                current_file = Some(file);
                current_data = None;
                consumed = 0;
                mode_is_byte16 = true;

                let data = src.fetch(file, crc)?;
                if !allow_bad_crc && s16_common::crc::crc32(&data) != crc {
                    return Err(CartError::BadCrc {
                        file: file.to_string(),
                        expected: crc,
                        got: s16_common::crc::crc32(&data),
                    });
                }

                if data.len() < (len as usize) + consumed as usize {
                    return Err(CartError::BadSize {
                        file: file.to_string(),
                        expected: (len as usize) + consumed as usize,
                        got: data.len(),
                    });
                }

                let slice = &data[consumed as usize..(consumed + len) as usize];
                for (k, byte) in slice.iter().enumerate() {
                    let dest = offset as usize + 2 * k;
                    if dest >= buf.len() {
                        return Err(CartError::OutOfRegion {
                            file: file.to_string(),
                        });
                    }
                    buf[dest] = *byte;
                }
                consumed += len;
            }

            Load::Continue { offset, len } => {
                let file = current_file.ok_or_else(|| {
                    CartError::Config("Continue sans fichier précédent".to_string())
                })?;

                if current_data.is_none() {
                    let data = src.fetch(file, 0)?;
                    current_data = Some(data);
                }

                let data = current_data.as_ref().unwrap();
                if data.len() < (len as usize) + consumed as usize {
                    return Err(CartError::BadSize {
                        file: file.to_string(),
                        expected: (len as usize) + consumed as usize,
                        got: data.len(),
                    });
                }

                let slice = &data[consumed as usize..(consumed + len) as usize];

                if mode_is_byte16 {
                    for (k, byte) in slice.iter().enumerate() {
                        let dest = offset as usize + 2 * k;
                        if dest >= buf.len() {
                            return Err(CartError::OutOfRegion {
                                file: file.to_string(),
                            });
                        }
                        buf[dest] = *byte;
                    }
                } else {
                    if offset as usize + len as usize > buf.len() {
                        return Err(CartError::OutOfRegion {
                            file: file.to_string(),
                        });
                    }
                    buf[offset as usize..(offset + len) as usize].copy_from_slice(slice);
                }

                consumed += len;
            }
        }
    }

    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::{ChainSource, DirSource};
    use std::fs;
    use tempfile::TempDir;

    fn make_source(data: &[u8]) -> (ChainSource, TempDir) {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("test.bin"), data).unwrap();
        let src = ChainSource {
            sources: vec![Box::new(DirSource {
                dir: tmp.path().to_path_buf(),
            })],
        };
        (src, tmp)
    }

    #[test]
    fn byte16_basic() {
        let region = Region {
            name: "test",
            size: 8,
            loads: &[Load::Byte16 {
                file: "test.bin",
                offset: 1,
                len: 2,
                crc: 0,
            }],
        };

        let (src, _tmp) = make_source(&[0xA, 0xB]);
        let result = build_region("test", &region, &src, true).unwrap();
        assert_eq!(result, vec![0, 0xA, 0, 0xB, 0, 0, 0, 0]);
    }

    #[test]
    fn byte16_with_continue() {
        let region = Region {
            name: "test",
            size: 8,
            loads: &[
                Load::Byte16 {
                    file: "test.bin",
                    offset: 1,
                    len: 2,
                    crc: 0,
                },
                Load::Continue { offset: 5, len: 2 },
            ],
        };

        let (src, _tmp) = make_source(&[1, 2, 3, 4]);
        let result = build_region("test", &region, &src, true).unwrap();
        assert_eq!(result, vec![0, 1, 0, 2, 0, 3, 0, 4]);
    }

    #[test]
    fn out_of_region() {
        let region = Region {
            name: "test",
            size: 4,
            loads: &[Load::Bytes {
                file: "test.bin",
                offset: 10,
                len: 2,
                crc: 0,
            }],
        };

        let (src, _tmp) = make_source(&[1, 2]);
        let result = build_region("test", &region, &src, true);
        assert!(matches!(result, Err(CartError::OutOfRegion { .. })));
    }

    #[test]
    fn bad_size() {
        let region = Region {
            name: "test",
            size: 8,
            loads: &[Load::Bytes {
                file: "test.bin",
                offset: 0,
                len: 5,
                crc: 0,
            }],
        };

        let (src, _tmp) = make_source(&[1, 2, 3]);
        let result = build_region("test", &region, &src, true);
        assert!(matches!(result, Err(CartError::BadSize { .. })));
    }

    #[test]
    fn continue_without_file() {
        let region = Region {
            name: "test",
            size: 8,
            loads: &[Load::Continue { offset: 0, len: 2 }],
        };

        let (src, _tmp) = make_source(&[1, 2]);
        let result = build_region("test", &region, &src, true);
        assert!(matches!(result, Err(CartError::Config(_))));
    }
}
