use crate::error::{ErrorPayload, MorphoError};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatCategory {
    Document,
    Image,
    Video,
    Audio,
    Data,
    Archive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    // Documents
    Pdf,
    Docx,
    Odt,
    Rtf,
    Markdown,
    Html,
    Txt,
    // Images
    Png,
    Jpg,
    Webp,
    Bmp,
    Tiff,
    Ico,
    // Video
    Mp4,
    Mkv,
    Webm,
    Mov,
    Avi,
    Gif,
    // Audio
    Mp3,
    Wav,
    Flac,
    Ogg,
    M4a,
    Opus,
    // Data
    Json,
    Yaml,
    Toml,
    Csv,
    // Archive
    Zip,
    TarGz,
}

impl Format {
    pub const ALL: &'static [Format] = &[
        Format::Pdf,
        Format::Docx,
        Format::Odt,
        Format::Rtf,
        Format::Markdown,
        Format::Html,
        Format::Txt,
        Format::Png,
        Format::Jpg,
        Format::Webp,
        Format::Bmp,
        Format::Tiff,
        Format::Ico,
        Format::Mp4,
        Format::Mkv,
        Format::Webm,
        Format::Mov,
        Format::Avi,
        Format::Gif,
        Format::Mp3,
        Format::Wav,
        Format::Flac,
        Format::Ogg,
        Format::M4a,
        Format::Opus,
        Format::Json,
        Format::Yaml,
        Format::Toml,
        Format::Csv,
        Format::Zip,
        Format::TarGz,
    ];

    pub const IMAGE_FORMATS: &'static [Format] = &[
        Format::Png,
        Format::Jpg,
        Format::Webp,
        Format::Bmp,
        Format::Tiff,
        Format::Ico,
    ];

    pub const VIDEO_FORMATS: &'static [Format] = &[
        Format::Mp4,
        Format::Mkv,
        Format::Webm,
        Format::Mov,
        Format::Avi,
    ];

    pub const AUDIO_FORMATS: &'static [Format] = &[
        Format::Mp3,
        Format::Wav,
        Format::Flac,
        Format::Ogg,
        Format::M4a,
        Format::Opus,
    ];

    pub const DATA_FORMATS: &'static [Format] = &[
        Format::Json,
        Format::Yaml,
        Format::Toml,
        Format::Csv,
    ];

    pub const ARCHIVE_FORMATS: &'static [Format] = &[Format::Zip, Format::TarGz];

    pub fn category(self) -> FormatCategory {
        match self {
            Format::Pdf
            | Format::Docx
            | Format::Odt
            | Format::Rtf
            | Format::Markdown
            | Format::Html
            | Format::Txt => FormatCategory::Document,
            Format::Png
            | Format::Jpg
            | Format::Webp
            | Format::Bmp
            | Format::Tiff
            | Format::Ico => FormatCategory::Image,
            Format::Mp4 | Format::Mkv | Format::Webm | Format::Mov | Format::Avi | Format::Gif => {
                FormatCategory::Video
            }
            Format::Mp3 | Format::Wav | Format::Flac | Format::Ogg | Format::M4a | Format::Opus => {
                FormatCategory::Audio
            }
            Format::Json | Format::Yaml | Format::Toml | Format::Csv => FormatCategory::Data,
            Format::Zip | Format::TarGz => FormatCategory::Archive,
        }
    }

    pub fn is_image(self) -> bool {
        self.category() == FormatCategory::Image
    }

    pub fn is_video(self) -> bool {
        self.category() == FormatCategory::Video
    }

    pub fn is_audio(self) -> bool {
        self.category() == FormatCategory::Audio
    }

    pub fn is_data(self) -> bool {
        self.category() == FormatCategory::Data
    }

    pub fn is_archive(self) -> bool {
        self.category() == FormatCategory::Archive
    }

    pub fn is_lossy_audio(self) -> bool {
        matches!(self, Format::Mp3 | Format::M4a | Format::Ogg | Format::Opus)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Docx => "docx",
            Format::Odt => "odt",
            Format::Rtf => "rtf",
            Format::Markdown => "md",
            Format::Html => "html",
            Format::Txt => "txt",
            Format::Png => "png",
            Format::Jpg => "jpg",
            Format::Webp => "webp",
            Format::Bmp => "bmp",
            Format::Tiff => "tiff",
            Format::Ico => "ico",
            Format::Mp4 => "mp4",
            Format::Mkv => "mkv",
            Format::Webm => "webm",
            Format::Mov => "mov",
            Format::Avi => "avi",
            Format::Gif => "gif",
            Format::Mp3 => "mp3",
            Format::Wav => "wav",
            Format::Flac => "flac",
            Format::Ogg => "ogg",
            Format::M4a => "m4a",
            Format::Opus => "opus",
            Format::Json => "json",
            Format::Yaml => "yaml",
            Format::Toml => "toml",
            Format::Csv => "csv",
            Format::Zip => "zip",
            Format::TarGz => "tar.gz",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Pdf => "PDF",
            Format::Docx => "DOCX",
            Format::Odt => "ODT",
            Format::Rtf => "RTF",
            Format::Markdown => "MD",
            Format::Html => "HTML",
            Format::Txt => "TXT",
            Format::Png => "PNG",
            Format::Jpg => "JPG",
            Format::Webp => "WebP",
            Format::Bmp => "BMP",
            Format::Tiff => "TIFF",
            Format::Ico => "ICO",
            Format::Mp4 => "MP4",
            Format::Mkv => "MKV",
            Format::Webm => "WebM",
            Format::Mov => "MOV",
            Format::Avi => "AVI",
            Format::Gif => "GIF",
            Format::Mp3 => "MP3",
            Format::Wav => "WAV",
            Format::Flac => "FLAC",
            Format::Ogg => "OGG",
            Format::M4a => "M4A",
            Format::Opus => "OPUS",
            Format::Json => "JSON",
            Format::Yaml => "YAML",
            Format::Toml => "TOML",
            Format::Csv => "CSV",
            Format::Zip => "ZIP",
            Format::TarGz => "TAR.GZ",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

impl FromStr for Format {
    type Err = MorphoError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "pdf" => Ok(Format::Pdf),
            "docx" => Ok(Format::Docx),
            "odt" => Ok(Format::Odt),
            "rtf" => Ok(Format::Rtf),
            "md" | "markdown" => Ok(Format::Markdown),
            "html" | "htm" => Ok(Format::Html),
            "txt" | "text" => Ok(Format::Txt),
            "png" => Ok(Format::Png),
            "jpg" | "jpeg" => Ok(Format::Jpg),
            "webp" => Ok(Format::Webp),
            "bmp" => Ok(Format::Bmp),
            "tif" | "tiff" => Ok(Format::Tiff),
            "ico" => Ok(Format::Ico),
            "mp4" => Ok(Format::Mp4),
            "mkv" => Ok(Format::Mkv),
            "webm" => Ok(Format::Webm),
            "mov" => Ok(Format::Mov),
            "avi" => Ok(Format::Avi),
            "gif" => Ok(Format::Gif),
            "mp3" => Ok(Format::Mp3),
            "wav" => Ok(Format::Wav),
            "flac" => Ok(Format::Flac),
            "ogg" => Ok(Format::Ogg),
            "m4a" => Ok(Format::M4a),
            "opus" => Ok(Format::Opus),
            "json" => Ok(Format::Json),
            "yaml" | "yml" => Ok(Format::Yaml),
            "toml" => Ok(Format::Toml),
            "csv" => Ok(Format::Csv),
            "zip" => Ok(Format::Zip),
            "tar.gz" | "tgz" | "targz" => Ok(Format::TarGz),
            other => Err(MorphoError::InvalidInput(format!(
                "Bilinmeyen hedef format: {other}"
            ))),
        }
    }
}

/// Strips single or compound `.tar.gz` extensions cleanly.
pub fn clean_file_stem(path: &Path) -> String {
    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".tar.gz") && file_name.len() > ".tar.gz".len() {
        return file_name[..file_name.len() - ".tar.gz".len()].to_string();
    }
    path.file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "cikti".to_string())
}

pub fn detect_from_path(path: &Path) -> Result<Format, MorphoError> {
    let display = path.display().to_string();
    let meta = std::fs::metadata(path).map_err(|source| MorphoError::Io {
        path: display.clone(),
        source,
    })?;
    if !meta.is_file() {
        return Err(MorphoError::structured(
            ErrorPayload::PathNotAFile {
                path: display.clone(),
            },
            format!("Yol bir dosya değil: {display}"),
        ));
    }

    let mut file = File::open(path).map_err(|source| MorphoError::Io {
        path: display.clone(),
        source,
    })?;

    let mut header = vec![0u8; 4096];
    let n = file.read(&mut header).map_err(|source| MorphoError::Io {
        path: display.clone(),
        source,
    })?;
    header.truncate(n);

    let file_name_lower = path
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());

    // Document binary magic bytes
    if header.starts_with(b"%PDF-") {
        return Ok(Format::Pdf);
    }

    if header.starts_with(b"{\\rtf") {
        return Ok(Format::Rtf);
    }

    if header.starts_with(b"PK\x03\x04") {
        return detect_zip_container(path, ext.as_deref(), &display);
    }

    if header.starts_with(b"\x1F\x8B") {
        if file_name_lower.ends_with(".tar.gz")
            || ext.as_deref() == Some("tgz")
            || is_gzipped_tar(path)
        {
            return Ok(Format::TarGz);
        }
        return Err(MorphoError::UnsupportedFormat { path: display });
    }

    // Image & Media magic bytes (checked before NUL rejection)
    if let Some(media_fmt) = detect_binary_media_magic(&header, ext.as_deref()) {
        return Ok(media_fmt);
    }

    // Reject arbitrary binary files containing NUL bytes
    if header.contains(&0) {
        return Err(MorphoError::UnsupportedFormat { path: display });
    }

    match ext.as_deref() {
        Some("html") | Some("htm") => return Ok(Format::Html),
        Some("md") | Some("markdown") => return Ok(Format::Markdown),
        Some("txt") => return Ok(Format::Txt),
        Some("json") => return Ok(Format::Json),
        Some("yaml") | Some("yml") => return Ok(Format::Yaml),
        Some("toml") => return Ok(Format::Toml),
        Some("csv") => return Ok(Format::Csv),
        // Binary/media/archive extensions must match magic bytes above; reject spoofed files
        Some("pdf")
        | Some("docx")
        | Some("odt")
        | Some("rtf")
        | Some("png")
        | Some("jpg")
        | Some("jpeg")
        | Some("webp")
        | Some("bmp")
        | Some("tif")
        | Some("tiff")
        | Some("ico")
        | Some("mp4")
        | Some("mkv")
        | Some("webm")
        | Some("mov")
        | Some("avi")
        | Some("gif")
        | Some("mp3")
        | Some("wav")
        | Some("flac")
        | Some("ogg")
        | Some("m4a")
        | Some("opus")
        | Some("zip")
        | Some("gz")
        | Some("tgz") => {
            return Err(MorphoError::UnsupportedFormat { path: display });
        }
        _ => {}
    }

    let text = String::from_utf8_lossy(&header);
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("<!doctype html") || lower.starts_with("<html") {
        return Ok(Format::Html);
    }

    Err(MorphoError::UnsupportedFormat { path: display })
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn detect_binary_media_magic(header: &[u8], ext: Option<&str>) -> Option<Format> {
    // Images
    if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(Format::Png);
    }
    if header.starts_with(b"\xFF\xD8\xFF") {
        return Some(Format::Jpg);
    }
    if header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a") {
        return Some(Format::Gif);
    }
    if header.starts_with(b"II*\x00") || header.starts_with(b"MM\x00*") {
        return Some(Format::Tiff);
    }
    if header.len() >= 6 && &header[0..4] == b"\x00\x00\x01\x00" {
        let count = u16::from_le_bytes([header[4], header[5]]);
        if count > 0 {
            return Some(Format::Ico);
        }
    }
    if header.len() >= 18 && &header[0..2] == b"BM" {
        let dib_size = u32::from_le_bytes([header[14], header[15], header[16], header[17]]);
        if matches!(dib_size, 12 | 40 | 52 | 56 | 108 | 124) {
            return Some(Format::Bmp);
        }
    }

    // RIFF containers: WebP / WAV / AVI
    if header.len() >= 12 && &header[0..4] == b"RIFF" {
        return match &header[8..12] {
            b"WEBP" => Some(Format::Webp),
            b"WAVE" => Some(Format::Wav),
            b"AVI " => Some(Format::Avi),
            _ => None,
        };
    }

    // Audio
    if header.starts_with(b"fLaC") {
        return Some(Format::Flac);
    }
    if header.starts_with(b"OggS") {
        let probe = &header[..header.len().min(128)];
        if contains_bytes(probe, b"OpusHead") || ext == Some("opus") {
            return Some(Format::Opus);
        }
        return Some(Format::Ogg);
    }
    if header.starts_with(b"ID3") {
        return Some(Format::Mp3);
    }
    if header.len() >= 3
        && header[0] == 0xFF
        && (header[1] & 0xE0) == 0xE0
        && !header.starts_with(b"\xFF\xD8\xFF")
        && ext == Some("mp3")
    {
        return Some(Format::Mp3);
    }

    // Matroska / WebM (EBML)
    if header.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        let probe = &header[..header.len().min(128)];
        if contains_bytes(probe, b"webm") {
            return Some(Format::Webm);
        }
        if contains_bytes(probe, b"matroska") {
            return Some(Format::Mkv);
        }
        return match ext {
            Some("webm") => Some(Format::Webm),
            _ => Some(Format::Mkv),
        };
    }

    // ISO Base Media (MP4 / MOV / M4A)
    if header.len() >= 12 && &header[4..8] == b"ftyp" {
        let brand = &header[8..12];
        let compat = &header[8..header.len().min(64)];
        if brand == b"qt  " || ext == Some("mov") {
            return Some(Format::Mov);
        }
        if matches!(brand, b"M4A " | b"M4B " | b"m4a ")
            || contains_bytes(compat, b"M4A ")
            || ext == Some("m4a")
        {
            return Some(Format::M4a);
        }
        return Some(Format::Mp4);
    }

    None
}

fn is_gzipped_tar(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let mut decoder = GzDecoder::new(file);
    let mut buf = [0u8; 512];
    let mut read = 0usize;
    while read < buf.len() {
        match decoder.read(&mut buf[read..]) {
            Ok(0) => break,
            Ok(n) => read += n,
            Err(_) => return false,
        }
    }
    read >= 262 && &buf[257..262] == b"ustar"
}

fn detect_zip_container(
    path: &Path,
    ext: Option<&str>,
    display: &str,
) -> Result<Format, MorphoError> {
    let file = File::open(path).map_err(|source| MorphoError::Io {
        path: display.to_string(),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| MorphoError::UnsupportedFormat {
        path: display.to_string(),
    })?;

    if archive.by_name("word/document.xml").is_ok() {
        return Ok(Format::Docx);
    }

    if let Ok(mut mime_file) = archive.by_name("mimetype") {
        let mut mime = String::new();
        let _ = mime_file.read_to_string(&mut mime);
        if mime.trim() == "application/vnd.oasis.opendocument.text" {
            return Ok(Format::Odt);
        }
    }

    // Do not accept spoofed office files as generic ZIP
    if matches!(ext, Some("docx") | Some("odt")) {
        return Err(MorphoError::UnsupportedFormat {
            path: display.to_string(),
        });
    }

    Ok(Format::Zip)
}
