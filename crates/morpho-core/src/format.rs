use crate::error::MorphoError;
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Pdf,
    Docx,
    Odt,
    Rtf,
    Markdown,
    Html,
    Txt,
    Png,
    Jpg,
    Webp,
    Bmp,
    Tiff,
    Ico,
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
    ];

    pub const IMAGE_FORMATS: &'static [Format] = &[
        Format::Png,
        Format::Jpg,
        Format::Webp,
        Format::Bmp,
        Format::Tiff,
        Format::Ico,
    ];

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
        }
    }

    pub fn is_image(self) -> bool {
        self.category() == FormatCategory::Image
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
            other => Err(MorphoError::InvalidInput(format!(
                "Bilinmeyen hedef format: {other}"
            ))),
        }
    }
}

pub fn detect_from_path(path: &Path) -> Result<Format, MorphoError> {
    let display = path.display().to_string();
    let meta = std::fs::metadata(path).map_err(|source| MorphoError::Io {
        path: display.clone(),
        source,
    })?;
    if !meta.is_file() {
        return Err(MorphoError::InvalidInput(format!(
            "Yol bir dosya değil: {display}"
        )));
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

    // Document binary magic bytes
    if header.starts_with(b"%PDF-") {
        return Ok(Format::Pdf);
    }

    if header.starts_with(b"{\\rtf") {
        return Ok(Format::Rtf);
    }

    if header.starts_with(b"PK\x03\x04") {
        return detect_zip_document(path, &display);
    }

    // Image magic bytes (checked before NUL rejection)
    if let Some(img_fmt) = detect_image_magic(&header) {
        return Ok(img_fmt);
    }

    // Reject arbitrary binary files containing NUL bytes
    if header.contains(&0) {
        return Err(MorphoError::UnsupportedFormat { path: display });
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());

    match ext.as_deref() {
        Some("html") | Some("htm") => return Ok(Format::Html),
        Some("md") | Some("markdown") => return Ok(Format::Markdown),
        Some("txt") => return Ok(Format::Txt),
        // These extensions must match magic bytes above; reject mismatched files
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
        | Some("ico") => {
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

fn detect_image_magic(header: &[u8]) -> Option<Format> {
    if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(Format::Png);
    }
    if header.starts_with(b"\xFF\xD8\xFF") {
        return Some(Format::Jpg);
    }
    if header.len() >= 12 && &header[0..4] == b"RIFF" && &header[8..12] == b"WEBP" {
        return Some(Format::Webp);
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
    None
}

fn detect_zip_document(path: &Path, display: &str) -> Result<Format, MorphoError> {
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

    Err(MorphoError::UnsupportedFormat {
        path: display.to_string(),
    })
}
