use crate::engines::EngineId;
use crate::error::MorphoError;
use crate::format::Format;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Cursor, Read, Write};
use std::path::{Component, Path};
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

#[derive(Debug, Clone)]
pub struct ArchiveEntry {
    pub path: String,
    pub is_dir: bool,
    pub data: Vec<u8>,
}

pub fn convert_archive_sync(
    input: &Path,
    source: Format,
    target: Format,
    staged_out: &Path,
) -> Result<(), MorphoError> {
    if !matches!(
        source,
        Format::Zip | Format::TarGz | Format::Tar | Format::SevenZ
    ) || !matches!(
        target,
        Format::Zip | Format::TarGz | Format::Tar | Format::SevenZ
    ) || source == target
    {
        return Err(MorphoError::InvalidInput(format!(
            "Desteklenmeyen arşiv dönüşümü: {} → {}",
            source.label(),
            target.label()
        )));
    }

    let entries = read_archive_entries(input, source)?;
    write_archive_entries(&entries, target, staged_out)
}

/// Walks an extracted directory (skipping symlinks for safety) and packs it into a target archive.
pub fn pack_directory_to_archive_sync(
    dir: &Path,
    target: Format,
    staged_out: &Path,
) -> Result<(), MorphoError> {
    let mut entries = Vec::new();
    collect_dir_entries(dir, dir, &mut entries)?;
    write_archive_entries(&entries, target, staged_out)
}

fn collect_dir_entries(
    root: &Path,
    current: &Path,
    entries: &mut Vec<ArchiveEntry>,
) -> Result<(), MorphoError> {
    let read_dir = fs::read_dir(current).map_err(|source| MorphoError::Io {
        path: current.display().to_string(),
        source,
    })?;

    for item in read_dir {
        let item = item.map_err(|source| MorphoError::Io {
            path: current.display().to_string(),
            source,
        })?;
        let path = item.path();
        // Use symlink_metadata so symlinks are skipped and never traversed.
        let meta = fs::symlink_metadata(&path).map_err(|source| MorphoError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let rel = match path.strip_prefix(root) {
            Ok(r) => r.to_string_lossy().into_owned(),
            Err(_) => continue,
        };
        let Some(clean_name) = sanitize_archive_path(&rel) else {
            continue;
        };

        if meta.is_dir() {
            entries.push(ArchiveEntry {
                path: clean_name,
                is_dir: true,
                data: Vec::new(),
            });
            collect_dir_entries(root, &path, entries)?;
        } else if meta.is_file() {
            let data = fs::read(&path).map_err(|source| MorphoError::Io {
                path: path.display().to_string(),
                source,
            })?;
            entries.push(ArchiveEntry {
                path: clean_name,
                is_dir: false,
                data,
            });
        }
    }

    Ok(())
}

/// Normalizes an archive entry path to prevent zip-slip / path traversal.
fn sanitize_archive_path(raw: &str) -> Option<String> {
    let normalized = raw.replace('\\', "/");
    let mut parts = Vec::new();
    for component in Path::new(&normalized).components() {
        match component {
            Component::Normal(seg) => {
                let s = seg.to_string_lossy();
                if !s.is_empty() {
                    parts.push(s.into_owned());
                }
            }
            Component::RootDir | Component::Prefix(_) | Component::CurDir | Component::ParentDir => {
                continue;
            }
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn read_archive_entries(input: &Path, source: Format) -> Result<Vec<ArchiveEntry>, MorphoError> {
    match source {
        Format::Zip => read_zip_entries(input),
        Format::TarGz => {
            let file = File::open(input).map_err(|err| MorphoError::Io {
                path: input.display().to_string(),
                source: err,
            })?;
            read_tar_entries(GzDecoder::new(BufReader::new(file)), "TAR.GZ")
        }
        Format::Tar => {
            let file = File::open(input).map_err(|err| MorphoError::Io {
                path: input.display().to_string(),
                source: err,
            })?;
            read_tar_entries(BufReader::new(file), "TAR")
        }
        Format::SevenZ => read_7z_entries(input),
        _ => Err(MorphoError::InvalidInput(format!(
            "Desteklenmeyen arşiv kaynak formatı: {}",
            source.label()
        ))),
    }
}

fn write_archive_entries(
    entries: &[ArchiveEntry],
    target: Format,
    staged_out: &Path,
) -> Result<(), MorphoError> {
    match target {
        Format::Zip => write_zip_entries(entries, staged_out),
        Format::TarGz => {
            let dst_file = File::create(staged_out).map_err(|source| MorphoError::Io {
                path: staged_out.display().to_string(),
                source,
            })?;
            let encoder = GzEncoder::new(BufWriter::new(dst_file), Compression::default());
            let encoder = write_tar_entries(entries, encoder, "TAR.GZ")?;
            let mut writer = encoder.finish().map_err(|err| MorphoError::ConversionFailed {
                engine: EngineId::NativeRust.display_name().to_string(),
                detail: format!("Gzip sıkıştırması tamamlanamadı: {err}"),
            })?;
            writer.flush().map_err(|source| MorphoError::Io {
                path: staged_out.display().to_string(),
                source,
            })
        }
        Format::Tar => {
            let dst_file = File::create(staged_out).map_err(|source| MorphoError::Io {
                path: staged_out.display().to_string(),
                source,
            })?;
            let mut writer = write_tar_entries(entries, BufWriter::new(dst_file), "TAR")?;
            writer.flush().map_err(|source| MorphoError::Io {
                path: staged_out.display().to_string(),
                source,
            })
        }
        Format::SevenZ => write_7z_entries(entries, staged_out),
        _ => Err(MorphoError::InvalidInput(format!(
            "Desteklenmeyen arşiv hedef formatı: {}",
            target.label()
        ))),
    }
}

fn read_zip_entries(input: &Path) -> Result<Vec<ArchiveEntry>, MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let src_file = File::open(input).map_err(|source| MorphoError::Io {
        path: input.display().to_string(),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(BufReader::new(src_file)).map_err(|err| {
        MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("ZIP arşivi okunamadı: {err}"),
        }
    })?;

    let mut out = Vec::with_capacity(archive.len());
    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx).map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("ZIP öğesi okunamadı: {err}"),
        })?;

        let Some(clean_name) = sanitize_archive_path(entry.name()) else {
            continue;
        };

        if entry.is_dir() {
            out.push(ArchiveEntry {
                path: clean_name,
                is_dir: true,
                data: Vec::new(),
            });
        } else {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|err| MorphoError::ConversionFailed {
                engine: engine.clone(),
                detail: format!("ZIP dosya içeriği okunamadı: {err}"),
            })?;
            out.push(ArchiveEntry {
                path: clean_name,
                is_dir: false,
                data,
            });
        }
    }

    Ok(out)
}

fn read_tar_entries<R: Read>(reader: R, label: &str) -> Result<Vec<ArchiveEntry>, MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let mut archive = tar::Archive::new(reader);
    let entries = archive.entries().map_err(|err| MorphoError::ConversionFailed {
        engine: engine.clone(),
        detail: format!("{label} arşivi okunamadı: {err}"),
    })?;

    let mut out = Vec::new();
    for entry_res in entries {
        let mut entry = entry_res.map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("{label} öğesi okunamadı: {err}"),
        })?;
        let entry_type = entry.header().entry_type();
        let raw_path = entry
            .path()
            .map_err(|err| MorphoError::ConversionFailed {
                engine: engine.clone(),
                detail: format!("{label} yolu çözülemedi: {err}"),
            })?
            .to_string_lossy()
            .into_owned();

        let Some(clean_name) = sanitize_archive_path(&raw_path) else {
            continue;
        };

        if entry_type.is_dir() {
            out.push(ArchiveEntry {
                path: clean_name,
                is_dir: true,
                data: Vec::new(),
            });
        } else if entry_type.is_file() {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|err| MorphoError::ConversionFailed {
                engine: engine.clone(),
                detail: format!("{label} dosya içeriği okunamadı: {err}"),
            })?;
            out.push(ArchiveEntry {
                path: clean_name,
                is_dir: false,
                data,
            });
        }
        // Symlinks, hardlinks, and device nodes are intentionally skipped for safety.
    }

    Ok(out)
}

fn read_7z_entries(input: &Path) -> Result<Vec<ArchiveEntry>, MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let mut reader = sevenz_rust2::ArchiveReader::open(input, sevenz_rust2::Password::empty())
        .map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("7Z arşivi okunamadı: {err}"),
        })?;

    let mut out = Vec::new();
    reader
        .for_each_entries(|entry, data_reader| {
            let Some(clean_name) = sanitize_archive_path(entry.name()) else {
                return Ok(true);
            };
            if entry.is_directory() {
                out.push(ArchiveEntry {
                    path: clean_name,
                    is_dir: true,
                    data: Vec::new(),
                });
            } else if !entry.is_anti_item() {
                let mut data = Vec::new();
                data_reader.read_to_end(&mut data)?;
                out.push(ArchiveEntry {
                    path: clean_name,
                    is_dir: false,
                    data,
                });
            }
            Ok(true)
        })
        .map_err(|err| MorphoError::ConversionFailed {
            engine,
            detail: format!("7Z içeriği okunamadı: {err}"),
        })?;

    Ok(out)
}

fn write_zip_entries(entries: &[ArchiveEntry], staged_out: &Path) -> Result<(), MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let dst_file = File::create(staged_out).map_err(|source| MorphoError::Io {
        path: staged_out.display().to_string(),
        source,
    })?;
    let mut zip_writer = zip::ZipWriter::new(BufWriter::new(dst_file));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for entry in entries {
        if entry.is_dir {
            let dir_name = if entry.path.ends_with('/') {
                entry.path.clone()
            } else {
                format!("{}/", entry.path)
            };
            zip_writer
                .add_directory(dir_name, options)
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("ZIP klasörü eklenemedi: {err}"),
                })?;
        } else {
            zip_writer
                .start_file(&entry.path, options)
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("ZIP dosyası başlatılamadı: {err}"),
                })?;
            zip_writer
                .write_all(&entry.data)
                .map_err(|source| MorphoError::Io {
                    path: staged_out.display().to_string(),
                    source,
                })?;
        }
    }

    let mut writer = zip_writer.finish().map_err(|err| MorphoError::ConversionFailed {
        engine,
        detail: format!("ZIP arşivi tamamlanamadı: {err}"),
    })?;
    writer.flush().map_err(|source| MorphoError::Io {
        path: staged_out.display().to_string(),
        source,
    })
}

fn write_tar_entries<W: Write>(
    entries: &[ArchiveEntry],
    writer: W,
    label: &str,
) -> Result<W, MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let mut tar_builder = tar::Builder::new(writer);

    for entry in entries {
        let mut header = tar::Header::new_gnu();
        if entry.is_dir {
            header.set_entry_type(tar::EntryType::Directory);
            header.set_size(0);
            header.set_mode(0o755);
            header.set_cksum();
            tar_builder
                .append_data(&mut header, &entry.path, std::io::empty())
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("{label} klasörü eklenemedi: {err}"),
                })?;
        } else {
            header.set_entry_type(tar::EntryType::Regular);
            header.set_size(entry.data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar_builder
                .append_data(&mut header, &entry.path, entry.data.as_slice())
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("{label} dosyası eklenemedi: {err}"),
                })?;
        }
    }

    tar_builder.into_inner().map_err(|err| MorphoError::ConversionFailed {
        engine,
        detail: format!("{label} arşivi tamamlanamadı: {err}"),
    })
}

fn write_7z_entries(entries: &[ArchiveEntry], staged_out: &Path) -> Result<(), MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let mut writer = sevenz_rust2::ArchiveWriter::create(staged_out).map_err(|err| {
        MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("7Z arşivi oluşturulamadı: {err}"),
        }
    })?;

    for entry in entries {
        if entry.is_dir {
            writer
                .push_archive_entry(
                    sevenz_rust2::ArchiveEntry::new_directory(&entry.path),
                    None::<std::io::Empty>,
                )
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("7Z klasörü eklenemedi: {err}"),
                })?;
        } else {
            writer
                .push_archive_entry(
                    sevenz_rust2::ArchiveEntry::new_file(&entry.path),
                    Some(Cursor::new(entry.data.as_slice())),
                )
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("7Z dosyası eklenemedi: {err}"),
                })?;
        }
    }

    writer.finish().map_err(|err| MorphoError::Io {
        path: staged_out.display().to_string(),
        source: err,
    })?;
    Ok(())
}
