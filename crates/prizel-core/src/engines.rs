use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostPlatform {
    Windows,
    Macos,
    LinuxArch,
    LinuxDebian,
    LinuxFedora,
    LinuxSuse,
    LinuxOther,
}

pub fn parse_linux_os_release(content: &str) -> HostPlatform {
    let mut id_tokens: Vec<String> = Vec::new();
    let mut id_like_tokens: Vec<String> = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if let Some(rest) = line.strip_prefix("ID=") {
            let cleaned = rest.trim_matches(|c| c == '"' || c == '\'').to_ascii_lowercase();
            id_tokens.extend(cleaned.split_whitespace().map(ToOwned::to_owned));
        } else if let Some(rest) = line.strip_prefix("ID_LIKE=") {
            let cleaned = rest.trim_matches(|c| c == '"' || c == '\'').to_ascii_lowercase();
            id_like_tokens.extend(cleaned.split_whitespace().map(ToOwned::to_owned));
        }
    }

    for token in id_tokens.iter().chain(id_like_tokens.iter()) {
        match token.as_str() {
            "arch" | "cachyos" | "endeavouros" | "manjaro" | "garuda" | "artix" => {
                return HostPlatform::LinuxArch;
            }
            "debian" | "ubuntu" | "linuxmint" | "pop" | "elementary" | "zorin" | "kali"
            | "raspbian" => {
                return HostPlatform::LinuxDebian;
            }
            "fedora" | "rhel" | "centos" | "rocky" | "almalinux" | "nobara" | "bazzite" => {
                return HostPlatform::LinuxFedora;
            }
            "opensuse" | "opensuse-tumbleweed" | "opensuse-leap" | "suse" | "sles" => {
                return HostPlatform::LinuxSuse;
            }
            _ => {}
        }
    }

    HostPlatform::LinuxOther
}

pub fn detect_host_platform() -> HostPlatform {
    #[cfg(target_os = "windows")]
    {
        HostPlatform::Windows
    }
    #[cfg(target_os = "macos")]
    {
        HostPlatform::Macos
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/etc/os-release")
            .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
            .map(|content| parse_linux_os_release(&content))
            .unwrap_or(HostPlatform::LinuxOther)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        HostPlatform::LinuxOther
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineId {
    NativeRust,
    LibreOffice,
    Pandoc,
    PdfToText,
    PdfToPpm,
    Ffmpeg,
    Ffprobe,
    RsvgConvert,
    HeifConvert,
    AvifDec,
    AvifEnc,
    Unrar,
}

impl EngineId {
    pub fn display_name(self) -> &'static str {
        match self {
            EngineId::NativeRust => "Yerleşik Rust",
            EngineId::LibreOffice => "LibreOffice",
            EngineId::Pandoc => "Pandoc",
            EngineId::PdfToText => "pdftotext",
            EngineId::PdfToPpm => "pdftoppm",
            EngineId::Ffmpeg => "FFmpeg",
            EngineId::Ffprobe => "ffprobe",
            EngineId::RsvgConvert => "rsvg-convert",
            EngineId::HeifConvert => "heif-convert",
            EngineId::AvifDec => "avifdec",
            EngineId::AvifEnc => "avifenc",
            EngineId::Unrar => "unrar",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineInfo {
    pub id: EngineId,
    pub name: String,
    pub available: bool,
    pub version: Option<String>,
    pub path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct EngineRegistry {
    engines: Vec<EngineInfo>,
}

impl EngineRegistry {
    pub fn detect_all() -> Self {
        let engines = vec![
            EngineInfo {
                id: EngineId::NativeRust,
                name: EngineId::NativeRust.display_name().to_string(),
                available: true,
                version: Some(crate::branding::APP_VERSION.to_string()),
                path: None,
            },
            detect_libreoffice(),
            detect_pandoc(),
            detect_pdftotext(),
            detect_pdftoppm(),
            detect_ffmpeg(),
            detect_ffprobe(),
            detect_rsvg_convert(),
            detect_heif_convert(),
            detect_avifdec(),
            detect_avifenc(),
            detect_unrar(),
        ];

        Self { engines }
    }

    pub fn native_only() -> Self {
        Self {
            engines: vec![
                EngineInfo {
                    id: EngineId::NativeRust,
                    name: EngineId::NativeRust.display_name().to_string(),
                    available: true,
                    version: Some(crate::branding::APP_VERSION.to_string()),
                    path: None,
                },
                unavailable(EngineId::LibreOffice),
                unavailable(EngineId::Pandoc),
                unavailable(EngineId::PdfToText),
                unavailable(EngineId::PdfToPpm),
                unavailable(EngineId::Ffmpeg),
                unavailable(EngineId::Ffprobe),
                unavailable(EngineId::RsvgConvert),
                unavailable(EngineId::HeifConvert),
                unavailable(EngineId::AvifDec),
                unavailable(EngineId::AvifEnc),
                unavailable(EngineId::Unrar),
            ],
        }
    }

    pub fn list(&self) -> &[EngineInfo] {
        &self.engines
    }

    pub fn get(&self, id: EngineId) -> Option<&EngineInfo> {
        self.engines.iter().find(|e| e.id == id)
    }

    pub fn is_available(&self, id: EngineId) -> bool {
        self.get(id).is_some_and(|e| e.available)
    }

    pub fn path_of(&self, id: EngineId) -> Option<&PathBuf> {
        self.get(id)
            .filter(|e| e.available)
            .and_then(|e| e.path.as_ref())
    }
}

fn unavailable(id: EngineId) -> EngineInfo {
    EngineInfo {
        id,
        name: id.display_name().to_string(),
        available: false,
        version: None,
        path: None,
    }
}

#[cfg(all(feature = "external-tools", windows))]
fn find_windows_program(rel_paths: &[&str]) -> Option<PathBuf> {
    let mut roots = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(val) = std::env::var_os(var) {
            if !val.is_empty() {
                roots.push(PathBuf::from(val));
            }
        }
    }
    let default_pf = PathBuf::from(r"C:\Program Files");
    if !roots.contains(&default_pf) {
        roots.push(default_pf);
    }
    for root in roots {
        for rel in rel_paths {
            let candidate = root.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(feature = "external-tools")]
fn detect_libreoffice() -> EngineInfo {
    let bin = which::which("soffice")
        .or_else(|_| which::which("libreoffice"))
        .ok();
    #[cfg(windows)]
    let bin = bin.or_else(|| find_windows_program(&[r"LibreOffice\program\soffice.exe"]));
    detect_external(EngineId::LibreOffice, bin, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_libreoffice() -> EngineInfo {
    unavailable(EngineId::LibreOffice)
}

#[cfg(feature = "external-tools")]
fn detect_pandoc() -> EngineInfo {
    let bin = which::which("pandoc").ok();
    #[cfg(windows)]
    let bin = bin.or_else(|| find_windows_program(&[r"Pandoc\pandoc.exe"]));
    detect_external(EngineId::Pandoc, bin, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_pandoc() -> EngineInfo {
    unavailable(EngineId::Pandoc)
}

#[cfg(feature = "external-tools")]
fn detect_pdftotext() -> EngineInfo {
    let bin = which::which("pdftotext").ok();
    detect_external(EngineId::PdfToText, bin, &["-v"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_pdftotext() -> EngineInfo {
    unavailable(EngineId::PdfToText)
}

#[cfg(feature = "external-tools")]
fn detect_pdftoppm() -> EngineInfo {
    let bin = which::which("pdftoppm").ok();
    detect_external(EngineId::PdfToPpm, bin, &["-v"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_pdftoppm() -> EngineInfo {
    unavailable(EngineId::PdfToPpm)
}

#[cfg(feature = "external-tools")]
fn detect_ffmpeg() -> EngineInfo {
    let bin = which::which("ffmpeg").ok();
    detect_external(EngineId::Ffmpeg, bin, &["-version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_ffmpeg() -> EngineInfo {
    unavailable(EngineId::Ffmpeg)
}

#[cfg(feature = "external-tools")]
fn detect_ffprobe() -> EngineInfo {
    let bin = which::which("ffprobe").ok();
    detect_external(EngineId::Ffprobe, bin, &["-version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_ffprobe() -> EngineInfo {
    unavailable(EngineId::Ffprobe)
}

#[cfg(feature = "external-tools")]
fn detect_rsvg_convert() -> EngineInfo {
    let bin = which::which("rsvg-convert").ok();
    detect_external(EngineId::RsvgConvert, bin, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_rsvg_convert() -> EngineInfo {
    unavailable(EngineId::RsvgConvert)
}

#[cfg(feature = "external-tools")]
fn detect_heif_convert() -> EngineInfo {
    let bin = which::which("heif-convert").ok();
    detect_external(EngineId::HeifConvert, bin, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_heif_convert() -> EngineInfo {
    unavailable(EngineId::HeifConvert)
}

#[cfg(feature = "external-tools")]
fn detect_avifdec() -> EngineInfo {
    let bin = which::which("avifdec").ok();
    detect_external(EngineId::AvifDec, bin, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_avifdec() -> EngineInfo {
    unavailable(EngineId::AvifDec)
}

#[cfg(feature = "external-tools")]
fn detect_avifenc() -> EngineInfo {
    let bin = which::which("avifenc").ok();
    detect_external(EngineId::AvifEnc, bin, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_avifenc() -> EngineInfo {
    unavailable(EngineId::AvifEnc)
}

#[cfg(feature = "external-tools")]
fn detect_unrar() -> EngineInfo {
    let bin = which::which("unrar").ok();
    #[cfg(windows)]
    let bin = bin.or_else(|| find_windows_program(&[r"WinRAR\UnRAR.exe"]));
    detect_external(EngineId::Unrar, bin, &[])
}

#[cfg(not(feature = "external-tools"))]
fn detect_unrar() -> EngineInfo {
    unavailable(EngineId::Unrar)
}

#[cfg(feature = "external-tools")]
fn detect_external(id: EngineId, bin: Option<PathBuf>, args: &[&str]) -> EngineInfo {
    let Some(path) = bin else {
        return unavailable(id);
    };

    let version = probe_version(&path, args);
    EngineInfo {
        id,
        name: id.display_name().to_string(),
        available: true,
        version,
        path: Some(path),
    }
}

#[cfg(feature = "external-tools")]
fn probe_version(path: &PathBuf, args: &[&str]) -> Option<String> {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let mut cmd = Command::new(path);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().ok()?;

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }

    let output = child.wait_with_output().ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    // pdftotext -v and pdftoppm -v print version info to stderr
    stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(ToOwned::to_owned)
}
