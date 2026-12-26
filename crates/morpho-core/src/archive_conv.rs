use crate::engines::EngineId;
use crate::error::MorphoError;
use crate::format::Format;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Component, Path};
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

pub fn convert_archive_sync(
    input: &Path,
    source: Format,
    target: Format,
    staged_out: &Path,
) -> Result<(), MorphoError> {
    match (source, target) {
        (Format::Zip, Format::TarGz) => zip_to_targz(input, staged_out),
        (Format::TarGz, Format::Zip) => targz_to_zip(input, staged_out),
        _ => Err(MorphoError::InvalidInput(format!(
            "Desteklenmeyen arşiv dönüşümü: {} → {}",
            source.label(),
            target.label()
        ))),
    }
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

fn zip_to_targz(input: &Path, staged_out: &Path) -> Result<(), MorphoError> {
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

    let dst_file = File::create(staged_out).map_err(|source| MorphoError::Io {
        path: staged_out.display().to_string(),
        source,
    })?;
    let encoder = GzEncoder::new(BufWriter::new(dst_file), Compression::default());
    let mut tar_builder = tar::Builder::new(encoder);

    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx).map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("ZIP öğesi okunamadı: {err}"),
        })?;

        let Some(clean_name) = sanitize_archive_path(entry.name()) else {
            continue;
        };

        let mut header = tar::Header::new_gnu();
        if entry.is_dir() {
            header.set_entry_type(tar::EntryType::Directory);
            header.set_size(0);
            header.set_mode(0o755);
            header.set_cksum();
            tar_builder
                .append_data(&mut header, &clean_name, std::io::empty())
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("TAR klasörü eklenemedi: {err}"),
                })?;
        } else {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(|err| MorphoError::ConversionFailed {
                engine: engine.clone(),
                detail: format!("ZIP dosya içeriği okunamadı: {err}"),
            })?;
            header.set_entry_type(tar::EntryType::Regular);
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar_builder
                .append_data(&mut header, &clean_name, data.as_slice())
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("TAR dosyası eklenemedi: {err}"),
                })?;
        }
    }

    let encoder = tar_builder.into_inner().map_err(|err| MorphoError::ConversionFailed {
        engine: engine.clone(),
        detail: format!("TAR arşivi tamamlanamadı: {err}"),
    })?;
    let mut writer = encoder.finish().map_err(|err| MorphoError::ConversionFailed {
        engine,
        detail: format!("Gzip sıkıştırması tamamlanamadı: {err}"),
    })?;
    writer.flush().map_err(|source| MorphoError::Io {
        path: staged_out.display().to_string(),
        source,
    })
}

fn targz_to_zip(input: &Path, staged_out: &Path) -> Result<(), MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let src_file = File::open(input).map_err(|source| MorphoError::Io {
        path: input.display().to_string(),
        source,
    })?;
    let decoder = GzDecoder::new(BufReader::new(src_file));
    let mut archive = tar::Archive::new(decoder);

    let dst_file = File::create(staged_out).map_err(|source| MorphoError::Io {
        path: staged_out.display().to_string(),
        source,
    })?;
    let mut zip_writer = zip::ZipWriter::new(BufWriter::new(dst_file));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let entries = archive.entries().map_err(|err| MorphoError::ConversionFailed {
        engine: engine.clone(),
        detail: format!("TAR.GZ arşivi okunamadı: {err}"),
    })?;

    for entry_res in entries {
        let mut entry = entry_res.map_err(|err| MorphoError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("TAR.GZ öğesi okunamadı: {err}"),
        })?;
        let entry_type = entry.header().entry_type();
        let raw_path = entry
            .path()
            .map_err(|err| MorphoError::ConversionFailed {
                engine: engine.clone(),
                detail: format!("TAR.GZ yolu çözülemedi: {err}"),
            })?
            .to_string_lossy()
            .into_owned();

        let Some(clean_name) = sanitize_archive_path(&raw_path) else {
            continue;
        };

        if entry_type.is_dir() {
            let dir_name = if clean_name.ends_with('/') {
                clean_name
            } else {
                format!("{clean_name}/")
            };
            zip_writer
                .add_directory(dir_name, options)
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("ZIP klasörü eklenemedi: {err}"),
                })?;
        } else if entry_type.is_file() {
            zip_writer
                .start_file(&clean_name, options)
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: engine.clone(),
                    detail: format!("ZIP dosyası başlatılamadı: {err}"),
                })?;
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).map_err(|err| MorphoError::ConversionFailed {
                engine: engine.clone(),
                detail: format!("TAR.GZ dosya içeriği okunamadı: {err}"),
            })?;
            zip_writer.write_all(&buf).map_err(|source| MorphoError::Io {
                path: staged_out.display().to_string(),
                source,
            })?;
        }
        // Symlinks, hardlinks and device nodes are intentionally skipped for safety.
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
