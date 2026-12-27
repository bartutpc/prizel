use crate::error::{ErrorPayload, PrizelError};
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
    Spreadsheet,
    Presentation,
    Image,
    Video,
    Audio,
    Data,
    Subtitle,
    Archive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    // Documents & E-Books
    Pdf,
    Docx,
    Doc,
    Odt,
    Rtf,
    Markdown,
    Html,
    Txt,
    Epub,
    // Spreadsheets
    Xlsx,
    Ods,
    Xls,
    // Presentations
    Pptx,
    Odp,
    Ppt,
    // Images & Vector
    Png,
    Jpg,
    Webp,
    Bmp,
    Tiff,
    Ico,
    Svg,
    Heic,
    Avif,
    // Video
    Mp4,
    Mkv,
    Webm,
    Mov,
    Avi,
    Flv,
    Wmv,
    Ts,
    Gif,
    // Audio
    Mp3,
    Wav,
    Flac,
    Ogg,
    M4a,
    Opus,
    Aac,
    Aiff,
    Wma,
    // Data
    Json,
    Yaml,
    Toml,
    Csv,
    Tsv,
    Xml,
    // Subtitles
    Srt,
    Vtt,
    Ass,
    // Archive
    Zip,
    TarGz,
    Tar,
    #[serde(rename = "7z")]
    SevenZ,
    Rar,
}

impl Format {
    pub const ALL: &'static [Format] = &[
        Format::Pdf,
        Format::Docx,
        Format::Doc,
        Format::Odt,
        Format::Rtf,
        Format::Markdown,
        Format::Html,
        Format::Txt,
        Format::Epub,
        Format::Xlsx,
        Format::Ods,
        Format::Xls,
        Format::Pptx,
        Format::Odp,
        Format::Ppt,
        Format::Png,
        Format::Jpg,
        Format::Webp,
        Format::Bmp,
        Format::Tiff,
        Format::Ico,
        Format::Svg,
        Format::Heic,
        Format::Avif,
        Format::Mp4,
        Format::Mkv,
        Format::Webm,
        Format::Mov,
        Format::Avi,
        Format::Flv,
        Format::Wmv,
        Format::Ts,
        Format::Gif,
        Format::Mp3,
        Format::Wav,
        Format::Flac,
        Format::Ogg,
        Format::M4a,
        Format::Opus,
        Format::Aac,
        Format::Aiff,
        Format::Wma,
        Format::Json,
        Format::Yaml,
        Format::Toml,
        Format::Csv,
        Format::Tsv,
        Format::Xml,
        Format::Srt,
        Format::Vtt,
        Format::Ass,
        Format::Zip,
        Format::TarGz,
        Format::Tar,
        Format::SevenZ,
        Format::Rar,
    ];

    /// Pure-Rust decodable & encodable raster formats (no external CLI needed).
    pub const NATIVE_IMAGE_FORMATS: &'static [Format] = &[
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
        Format::Flv,
        Format::Wmv,
        Format::Ts,
    ];

    pub const AUDIO_FORMATS: &'static [Format] = &[
        Format::Mp3,
        Format::Wav,
        Format::Flac,
        Format::Ogg,
        Format::M4a,
        Format::Opus,
        Format::Aac,
        Format::Aiff,
        Format::Wma,
    ];

    pub const DATA_FORMATS: &'static [Format] = &[
        Format::Json,
        Format::Yaml,
        Format::Toml,
        Format::Csv,
        Format::Tsv,
        Format::Xml,
    ];

    pub const SUBTITLE_FORMATS: &'static [Format] = &[Format::Srt, Format::Vtt, Format::Ass];

    pub const NATIVE_ARCHIVE_FORMATS: &'static [Format] = &[
        Format::Zip,
        Format::TarGz,
        Format::Tar,
        Format::SevenZ,
    ];

    pub fn category(self) -> FormatCategory {
        match self {
            Format::Pdf
            | Format::Docx
            | Format::Doc
            | Format::Odt
            | Format::Rtf
            | Format::Markdown
            | Format::Html
            | Format::Txt
            | Format::Epub => FormatCategory::Document,
            Format::Xlsx | Format::Ods | Format::Xls => FormatCategory::Spreadsheet,
            Format::Pptx | Format::Odp | Format::Ppt => FormatCategory::Presentation,
            Format::Png
            | Format::Jpg
            | Format::Webp
            | Format::Bmp
            | Format::Tiff
            | Format::Ico
            | Format::Svg
            | Format::Heic
            | Format::Avif => FormatCategory::Image,
            Format::Mp4
            | Format::Mkv
            | Format::Webm
            | Format::Mov
            | Format::Avi
            | Format::Flv
            | Format::Wmv
            | Format::Ts
            | Format::Gif => FormatCategory::Video,
            Format::Mp3
            | Format::Wav
            | Format::Flac
            | Format::Ogg
            | Format::M4a
            | Format::Opus
            | Format::Aac
            | Format::Aiff
            | Format::Wma => FormatCategory::Audio,
            Format::Json | Format::Yaml | Format::Toml | Format::Csv | Format::Tsv | Format::Xml => {
                FormatCategory::Data
            }
            Format::Srt | Format::Vtt | Format::Ass => FormatCategory::Subtitle,
            Format::Zip | Format::TarGz | Format::Tar | Format::SevenZ | Format::Rar => {
                FormatCategory::Archive
            }
        }
    }

    pub fn is_image(self) -> bool {
        self.category() == FormatCategory::Image
    }

    pub fn is_native_raster_image(self) -> bool {
        Self::NATIVE_IMAGE_FORMATS.contains(&self)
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

    pub fn is_subtitle(self) -> bool {
        self.category() == FormatCategory::Subtitle
    }

    pub fn is_archive(self) -> bool {
        self.category() == FormatCategory::Archive
    }

    pub fn is_lossy_audio(self) -> bool {
        matches!(
            self,
            Format::Mp3 | Format::M4a | Format::Ogg | Format::Opus | Format::Aac | Format::Wma
        )
    }

    pub fn supports_same_format_processing(self) -> bool {
        matches!(self, Format::Jpg | Format::Png | Format::Mp4)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Docx => "docx",
            Format::Doc => "doc",
            Format::Odt => "odt",
            Format::Rtf => "rtf",
            Format::Markdown => "md",
            Format::Html => "html",
            Format::Txt => "txt",
            Format::Epub => "epub",
            Format::Xlsx => "xlsx",
            Format::Ods => "ods",
            Format::Xls => "xls",
            Format::Pptx => "pptx",
            Format::Odp => "odp",
            Format::Ppt => "ppt",
            Format::Png => "png",
            Format::Jpg => "jpg",
            Format::Webp => "webp",
            Format::Bmp => "bmp",
            Format::Tiff => "tiff",
            Format::Ico => "ico",
            Format::Svg => "svg",
            Format::Heic => "heic",
            Format::Avif => "avif",
            Format::Mp4 => "mp4",
            Format::Mkv => "mkv",
            Format::Webm => "webm",
            Format::Mov => "mov",
            Format::Avi => "avi",
            Format::Flv => "flv",
            Format::Wmv => "wmv",
            Format::Ts => "ts",
            Format::Gif => "gif",
            Format::Mp3 => "mp3",
            Format::Wav => "wav",
            Format::Flac => "flac",
            Format::Ogg => "ogg",
            Format::M4a => "m4a",
            Format::Opus => "opus",
            Format::Aac => "aac",
            Format::Aiff => "aiff",
            Format::Wma => "wma",
            Format::Json => "json",
            Format::Yaml => "yaml",
            Format::Toml => "toml",
            Format::Csv => "csv",
            Format::Tsv => "tsv",
            Format::Xml => "xml",
            Format::Srt => "srt",
            Format::Vtt => "vtt",
            Format::Ass => "ass",
            Format::Zip => "zip",
            Format::TarGz => "tar.gz",
            Format::Tar => "tar",
            Format::SevenZ => "7z",
            Format::Rar => "rar",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Format::Pdf => "PDF",
            Format::Docx => "DOCX",
            Format::Doc => "DOC",
            Format::Odt => "ODT",
            Format::Rtf => "RTF",
            Format::Markdown => "MD",
            Format::Html => "HTML",
            Format::Txt => "TXT",
            Format::Epub => "EPUB",
            Format::Xlsx => "XLSX",
            Format::Ods => "ODS",
            Format::Xls => "XLS",
            Format::Pptx => "PPTX",
            Format::Odp => "ODP",
            Format::Ppt => "PPT",
            Format::Png => "PNG",
            Format::Jpg => "JPG",
            Format::Webp => "WebP",
            Format::Bmp => "BMP",
            Format::Tiff => "TIFF",
            Format::Ico => "ICO",
            Format::Svg => "SVG",
            Format::Heic => "HEIC",
            Format::Avif => "AVIF",
            Format::Mp4 => "MP4",
            Format::Mkv => "MKV",
            Format::Webm => "WebM",
            Format::Mov => "MOV",
            Format::Avi => "AVI",
            Format::Flv => "FLV",
            Format::Wmv => "WMV",
            Format::Ts => "TS",
            Format::Gif => "GIF",
            Format::Mp3 => "MP3",
            Format::Wav => "WAV",
            Format::Flac => "FLAC",
            Format::Ogg => "OGG",
            Format::M4a => "M4A",
            Format::Opus => "OPUS",
            Format::Aac => "AAC",
            Format::Aiff => "AIFF",
            Format::Wma => "WMA",
            Format::Json => "JSON",
            Format::Yaml => "YAML",
            Format::Toml => "TOML",
            Format::Csv => "CSV",
            Format::Tsv => "TSV",
            Format::Xml => "XML",
            Format::Srt => "SRT",
            Format::Vtt => "VTT",
            Format::Ass => "ASS",
            Format::Zip => "ZIP",
            Format::TarGz => "TAR.GZ",
            Format::Tar => "TAR",
            Format::SevenZ => "7Z",
            Format::Rar => "RAR",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

impl FromStr for Format {
    type Err = PrizelError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "pdf" => Ok(Format::Pdf),
            "docx" => Ok(Format::Docx),
            "doc" => Ok(Format::Doc),
            "odt" => Ok(Format::Odt),
            "rtf" => Ok(Format::Rtf),
            "md" | "markdown" => Ok(Format::Markdown),
            "html" | "htm" => Ok(Format::Html),
            "txt" | "text" => Ok(Format::Txt),
            "epub" => Ok(Format::Epub),
            "xlsx" => Ok(Format::Xlsx),
            "ods" => Ok(Format::Ods),
            "xls" => Ok(Format::Xls),
            "pptx" => Ok(Format::Pptx),
            "odp" => Ok(Format::Odp),
            "ppt" => Ok(Format::Ppt),
            "png" => Ok(Format::Png),
            "jpg" | "jpeg" => Ok(Format::Jpg),
            "webp" => Ok(Format::Webp),
            "bmp" => Ok(Format::Bmp),
            "tif" | "tiff" => Ok(Format::Tiff),
            "ico" => Ok(Format::Ico),
            "svg" => Ok(Format::Svg),
            "heic" | "heif" => Ok(Format::Heic),
            "avif" => Ok(Format::Avif),
            "mp4" => Ok(Format::Mp4),
            "mkv" => Ok(Format::Mkv),
            "webm" => Ok(Format::Webm),
            "mov" => Ok(Format::Mov),
            "avi" => Ok(Format::Avi),
            "flv" => Ok(Format::Flv),
            "wmv" => Ok(Format::Wmv),
            "ts" | "mpegts" => Ok(Format::Ts),
            "gif" => Ok(Format::Gif),
            "mp3" => Ok(Format::Mp3),
            "wav" => Ok(Format::Wav),
            "flac" => Ok(Format::Flac),
            "ogg" => Ok(Format::Ogg),
            "m4a" => Ok(Format::M4a),
            "opus" => Ok(Format::Opus),
            "aac" => Ok(Format::Aac),
            "aiff" | "aif" => Ok(Format::Aiff),
            "wma" => Ok(Format::Wma),
            "json" => Ok(Format::Json),
            "yaml" | "yml" => Ok(Format::Yaml),
            "toml" => Ok(Format::Toml),
            "csv" => Ok(Format::Csv),
            "tsv" => Ok(Format::Tsv),
            "xml" => Ok(Format::Xml),
            "srt" => Ok(Format::Srt),
            "vtt" | "webvtt" => Ok(Format::Vtt),
            "ass" | "ssa" => Ok(Format::Ass),
            "zip" => Ok(Format::Zip),
            "tar.gz" | "tgz" | "targz" => Ok(Format::TarGz),
            "tar" => Ok(Format::Tar),
            "7z" | "sevenz" => Ok(Format::SevenZ),
            "rar" => Ok(Format::Rar),
            other => Err(PrizelError::InvalidInput(format!(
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

const OLE2_MAGIC: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const ASF_MAGIC: &[u8] = &[
    0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C,
];

pub fn detect_from_path(path: &Path) -> Result<Format, PrizelError> {
    let display = path.display().to_string();
    let meta = std::fs::metadata(path).map_err(|source| PrizelError::Io {
        path: display.clone(),
        source,
    })?;
    if !meta.is_file() {
        return Err(PrizelError::structured(
            ErrorPayload::PathNotAFile {
                path: display.clone(),
            },
            format!("Yol bir dosya değil: {display}"),
        ));
    }

    let mut file = File::open(path).map_err(|source| PrizelError::Io {
        path: display.clone(),
        source,
    })?;

    let mut header = vec![0u8; 4096];
    let n = file.read(&mut header).map_err(|source| PrizelError::Io {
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
        return Err(PrizelError::UnsupportedFormat { path: display });
    }

    // Legacy Microsoft Office OLE2 compound files (before NUL rejection)
    if header.starts_with(OLE2_MAGIC) {
        return match ext.as_deref() {
            Some("doc") => Ok(Format::Doc),
            Some("xls") => Ok(Format::Xls),
            Some("ppt") => Ok(Format::Ppt),
            _ => Err(PrizelError::UnsupportedFormat { path: display }),
        };
    }

    // 7-Zip & RAR archives (before NUL rejection)
    if header.starts_with(b"7z\xBC\xAF\x27\x1C") {
        return Ok(Format::SevenZ);
    }
    if header.starts_with(b"Rar!\x1A\x07\x00") || header.starts_with(b"Rar!\x1A\x07\x01\x00") {
        return Ok(Format::Rar);
    }

    // Uncompressed POSIX ustar TAR (headers contain NUL padding, MUST precede NUL rejection)
    if header.len() >= 262 && &header[257..262] == b"ustar" {
        return Ok(Format::Tar);
    }

    // Image & Media magic bytes (checked before NUL rejection)
    if let Some(media_fmt) = detect_binary_media_magic(&header, ext.as_deref()) {
        return Ok(media_fmt);
    }

    // Reject arbitrary binary files containing NUL bytes
    if header.contains(&0) {
        return Err(PrizelError::UnsupportedFormat { path: display });
    }

    let text = String::from_utf8_lossy(&header);
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    let lower = trimmed.to_ascii_lowercase();

    match ext.as_deref() {
        Some("html") | Some("htm") => return Ok(Format::Html),
        Some("md") | Some("markdown") => return Ok(Format::Markdown),
        Some("txt") => return Ok(Format::Txt),
        Some("json") => return Ok(Format::Json),
        Some("yaml") | Some("yml") => return Ok(Format::Yaml),
        Some("toml") => return Ok(Format::Toml),
        Some("csv") => return Ok(Format::Csv),
        Some("tsv") => return Ok(Format::Tsv),
        Some("xml") => return Ok(Format::Xml),
        Some("svg") => {
            if lower.contains("<svg") {
                return Ok(Format::Svg);
            }
            return Err(PrizelError::UnsupportedFormat { path: display });
        }
        Some("srt") => return Ok(Format::Srt),
        Some("vtt") => return Ok(Format::Vtt),
        Some("ass") | Some("ssa") => return Ok(Format::Ass),
        // Binary/media/archive extensions must match magic bytes above; reject spoofed files.
        // Note: `.ts` text files (TypeScript) also safely land here and get rejected instead of misdetected as MPEG-TS.
        Some("pdf")
        | Some("docx")
        | Some("doc")
        | Some("odt")
        | Some("rtf")
        | Some("epub")
        | Some("xlsx")
        | Some("ods")
        | Some("xls")
        | Some("pptx")
        | Some("odp")
        | Some("ppt")
        | Some("png")
        | Some("jpg")
        | Some("jpeg")
        | Some("webp")
        | Some("bmp")
        | Some("tif")
        | Some("tiff")
        | Some("ico")
        | Some("heic")
        | Some("heif")
        | Some("avif")
        | Some("mp4")
        | Some("mkv")
        | Some("webm")
        | Some("mov")
        | Some("avi")
        | Some("flv")
        | Some("wmv")
        | Some("ts")
        | Some("gif")
        | Some("mp3")
        | Some("wav")
        | Some("flac")
        | Some("ogg")
        | Some("m4a")
        | Some("opus")
        | Some("aac")
        | Some("aiff")
        | Some("aif")
        | Some("wma")
        | Some("zip")
        | Some("gz")
        | Some("tgz")
        | Some("tar")
        | Some("7z")
        | Some("rar") => {
            return Err(PrizelError::UnsupportedFormat { path: display });
        }
        _ => {}
    }

    if lower.starts_with("<!doctype html") || lower.starts_with("<html") {
        return Ok(Format::Html);
    }
    if trimmed.starts_with("WEBVTT") {
        return Ok(Format::Vtt);
    }
    if lower.contains("<svg") {
        return Ok(Format::Svg);
    }

    Err(PrizelError::UnsupportedFormat { path: display })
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

    // FLV
    if header.starts_with(b"FLV\x01") {
        return Some(Format::Flv);
    }

    // ASF container (WMV / WMA)
    if header.starts_with(ASF_MAGIC) {
        return match ext {
            Some("wma") => Some(Format::Wma),
            Some("wmv") => Some(Format::Wmv),
            _ => None,
        };
    }

    // AIFF / AIFC
    if header.len() >= 12
        && &header[0..4] == b"FORM"
        && (&header[8..12] == b"AIFF" || &header[8..12] == b"AIFC")
    {
        return Some(Format::Aiff);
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
    // ADTS AAC (MUST precede MP3 frame sync check)
    if header.len() >= 2 && header[0] == 0xFF && (header[1] & 0xF6) == 0xF0 && ext == Some("aac") {
        return Some(Format::Aac);
    }
    if header.len() >= 3
        && header[0] == 0xFF
        && (header[1] & 0xE0) == 0xE0
        && !header.starts_with(b"\xFF\xD8\xFF")
        && ext == Some("mp3")
    {
        return Some(Format::Mp3);
    }

    // MPEG-TS (requires 0x47 sync bytes at 188-byte intervals so TypeScript .ts text files are never matched)
    if ext == Some("ts")
        && header.len() >= 189
        && header[0] == 0x47
        && header[188] == 0x47
        && (header.len() < 377 || header[376] == 0x47)
    {
        return Some(Format::Ts);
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

    // ISO Base Media (AVIF / HEIC checked BEFORE MOV / M4A / MP4)
    if header.len() >= 12 && &header[4..8] == b"ftyp" {
        let brand = &header[8..12];
        let compat = &header[8..header.len().min(64)];
        if matches!(brand, b"avif" | b"avis") || contains_bytes(compat, b"avif") || ext == Some("avif")
        {
            return Some(Format::Avif);
        }
        if matches!(
            brand,
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1"
        ) || contains_bytes(compat, b"heic")
            || contains_bytes(compat, b"heix")
            || matches!(ext, Some("heic") | Some("heif"))
        {
            return Some(Format::Heic);
        }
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
) -> Result<Format, PrizelError> {
    let file = File::open(path).map_err(|source| PrizelError::Io {
        path: display.to_string(),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| PrizelError::UnsupportedFormat {
        path: display.to_string(),
    })?;

    if archive.by_name("word/document.xml").is_ok() {
        return Ok(Format::Docx);
    }
    if archive.by_name("xl/workbook.xml").is_ok() {
        return Ok(Format::Xlsx);
    }
    if archive.by_name("ppt/presentation.xml").is_ok() {
        return Ok(Format::Pptx);
    }

    if let Ok(mut mime_file) = archive.by_name("mimetype") {
        let mut mime = String::new();
        let _ = mime_file.read_to_string(&mut mime);
        match mime.trim() {
            "application/vnd.oasis.opendocument.text" => return Ok(Format::Odt),
            "application/vnd.oasis.opendocument.spreadsheet" => return Ok(Format::Ods),
            "application/vnd.oasis.opendocument.presentation" => return Ok(Format::Odp),
            "application/epub+zip" => return Ok(Format::Epub),
            _ => {}
        }
    }

    // Do not accept spoofed office or e-book files as generic ZIP
    if matches!(
        ext,
        Some("docx")
            | Some("odt")
            | Some("xlsx")
            | Some("ods")
            | Some("pptx")
            | Some("odp")
            | Some("epub")
    ) {
        return Err(PrizelError::UnsupportedFormat {
            path: display.to_string(),
        });
    }

    Ok(Format::Zip)
}
