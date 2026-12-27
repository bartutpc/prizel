use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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

/// Returns Prizel's managed engines directory where one-click downloaded engines live.
pub fn managed_engines_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(|d| PathBuf::from(d).join(crate::branding::APP_ID).join("engines"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|d| {
                PathBuf::from(d)
                    .join("Library/Application Support")
                    .join(crate::branding::APP_ID)
                    .join("engines")
            })
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".local/share"))
            })
            .map(|base| base.join(crate::branding::APP_ID).join("engines"))
    }
    #[cfg(not(any(target_os = "windows", unix)))]
    {
        None
    }
}

/// Expands `%VAR%` Windows environment variable tokens using `lookup`.
/// Unknown variables are left intact.
pub fn expand_windows_env_vars<F>(input: &str, lookup: F) -> String
where
    F: Fn(&str) -> Option<String>,
{
    let mut out = String::with_capacity(input.len());
    let mut chars = input.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if ch == '%' {
            let mut end = None;
            for (next_idx, next_ch) in chars.clone() {
                if next_ch == '%' {
                    end = Some(next_idx);
                    break;
                }
            }
            if let Some(close_idx) = end {
                let name = &input[idx + 1..close_idx];
                if !name.is_empty() {
                    if let Some(val) = lookup(name) {
                        out.push_str(&val);
                    } else {
                        out.push_str(&input[idx..=close_idx]);
                    }
                } else {
                    out.push_str(&input[idx..=close_idx]);
                }
                for (c_idx, _) in chars.by_ref() {
                    if c_idx == close_idx {
                        break;
                    }
                }
                continue;
            }
        }
        out.push(ch);
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineInfo {
    pub id: EngineId,
    pub name: String,
    pub available: bool,
    pub version: Option<String>,
    pub path: Option<PathBuf>,
    #[serde(default)]
    pub managed: bool,
}

#[derive(Debug, Clone)]
pub struct EngineRegistry {
    engines: Vec<EngineInfo>,
}

impl EngineRegistry {
    pub fn detect_all() -> Self {
        Self::detect_all_with_managed_dir(managed_engines_dir().as_deref())
    }

    pub fn detect_all_with_managed_dir(managed_dir: Option<&Path>) -> Self {
        let engines = vec![
            EngineInfo {
                id: EngineId::NativeRust,
                name: EngineId::NativeRust.display_name().to_string(),
                available: true,
                version: Some(crate::branding::APP_VERSION.to_string()),
                path: None,
                managed: false,
            },
            detect_libreoffice(managed_dir),
            detect_pandoc(managed_dir),
            detect_pdftotext(managed_dir),
            detect_pdftoppm(managed_dir),
            detect_ffmpeg(managed_dir),
            detect_ffprobe(managed_dir),
            detect_heif_convert(managed_dir),
            detect_avifdec(managed_dir),
            detect_avifenc(managed_dir),
            detect_unrar(managed_dir),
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
                    managed: false,
                },
                unavailable(EngineId::LibreOffice),
                unavailable(EngineId::Pandoc),
                unavailable(EngineId::PdfToText),
                unavailable(EngineId::PdfToPpm),
                unavailable(EngineId::Ffmpeg),
                unavailable(EngineId::Ffprobe),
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
        managed: false,
    }
}

#[cfg(feature = "external-tools")]
fn managed_subdirs(id: EngineId) -> &'static [&'static str] {
    match id {
        EngineId::Ffmpeg | EngineId::Ffprobe => &["ffmpeg"],
        EngineId::PdfToPpm | EngineId::PdfToText => &["poppler"],
        EngineId::Pandoc => &["pandoc"],
        EngineId::AvifDec | EngineId::AvifEnc => &["libavif"],
        EngineId::HeifConvert => &["libheif"],
        EngineId::LibreOffice => &["libreoffice"],
        EngineId::Unrar => &["unrar"],
        _ => &[],
    }
}

#[cfg(feature = "external-tools")]
fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(feature = "external-tools")]
fn matches_bin_name(file_name: &str, bin_names: &[&str]) -> bool {
    #[cfg(windows)]
    {
        bin_names.iter().any(|b| file_name.eq_ignore_ascii_case(b))
    }
    #[cfg(not(windows))]
    {
        bin_names.contains(&file_name)
    }
}

#[cfg(feature = "external-tools")]
fn search_dir_for_bin(dir: &Path, bin_names: &[&str], depth: usize) -> Option<PathBuf> {
    if depth > 4 {
        return None;
    }
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return None;
    };
    let mut entries: Vec<PathBuf> = read_dir.flatten().map(|e| e.path()).collect();
    entries.sort();

    let mut subdirs = Vec::new();
    for entry in entries {
        let Ok(file_type) = std::fs::symlink_metadata(&entry).map(|m| m.file_type()) else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_file() {
            if let Some(name) = entry.file_name().and_then(|n| n.to_str()) {
                if matches_bin_name(name, bin_names) && is_executable_file(&entry) {
                    return Some(entry);
                }
            }
        } else if file_type.is_dir() {
            subdirs.push(entry);
        }
    }

    for sub in subdirs {
        if let Some(found) = search_dir_for_bin(&sub, bin_names, depth + 1) {
            return Some(found);
        }
    }

    None
}

#[cfg(feature = "external-tools")]
fn find_in_managed_dir(
    managed_dir: &Path,
    subdirs: &[&str],
    bin_names: &[&str],
) -> Option<PathBuf> {
    for sub in subdirs {
        let root = managed_dir.join(sub);
        if root.is_dir() {
            if let Some(found) = search_dir_for_bin(&root, bin_names, 0) {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(all(feature = "external-tools", windows))]
fn read_windows_live_path_dirs() -> Vec<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let mut dirs = Vec::new();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let sources = [
        (
            &hklm,
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
        ),
        (&hkcu, "Environment"),
    ];

    for (root, subkey) in sources {
        if let Ok(key) = root.open_subkey(subkey) {
            if let Ok(raw_path) = key.get_value::<String, _>("Path") {
                let expanded =
                    expand_windows_env_vars(&raw_path, |name| std::env::var(name).ok());
                for segment in expanded.split(';') {
                    let trimmed = segment.trim().trim_matches('"');
                    if !trimmed.is_empty() {
                        dirs.push(PathBuf::from(trimmed));
                    }
                }
            }
        }
    }

    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(local_app_data).join(r"Microsoft\WinGet\Links"));
    }

    dirs
}

#[cfg(all(feature = "external-tools", windows))]
fn find_in_windows_live_path(bin_names: &[&str]) -> Option<PathBuf> {
    for dir in read_windows_live_path_dirs() {
        for name in bin_names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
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
pub fn macos_fallback_search_dirs(home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/opt/local/bin"),
        PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS"),
    ];
    if let Some(h) = home {
        dirs.push(h.join("Applications/LibreOffice.app/Contents/MacOS"));
    }
    dirs
}

#[cfg(feature = "external-tools")]
fn resolve_external_bin(
    id: EngineId,
    managed_dir: Option<&Path>,
    which_names: &[&str],
    win_bin_names: &[&str],
    extra_win_rel_paths: &[&str],
) -> (Option<PathBuf>, bool) {
    if let Some(dir) = managed_dir {
        let candidates = if cfg!(windows) {
            win_bin_names
        } else {
            which_names
        };
        if let Some(path) = find_in_managed_dir(dir, managed_subdirs(id), candidates) {
            return (Some(path), true);
        }
    }

    for name in which_names {
        if let Ok(path) = which::which(name) {
            return (Some(path), false);
        }
    }

    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        for dir in macos_fallback_search_dirs(home.as_deref()) {
            for name in which_names {
                let candidate = dir.join(name);
                if is_executable_file(&candidate) {
                    return (Some(candidate), false);
                }
            }
        }
    }

    #[cfg(windows)]
    {
        if let Some(path) = find_in_windows_live_path(win_bin_names) {
            return (Some(path), false);
        }
        if !extra_win_rel_paths.is_empty() {
            if let Some(path) = find_windows_program(extra_win_rel_paths) {
                return (Some(path), false);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (win_bin_names, extra_win_rel_paths);
    }

    (None, false)
}

#[cfg(feature = "external-tools")]
fn detect_libreoffice(managed_dir: Option<&Path>) -> EngineInfo {
    let (bin, managed) = resolve_external_bin(
        EngineId::LibreOffice,
        managed_dir,
        &["soffice", "libreoffice"],
        &["soffice.exe", "libreoffice.exe"],
        &[r"LibreOffice\program\soffice.exe"],
    );
    detect_external(EngineId::LibreOffice, bin, managed, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_libreoffice(_managed_dir: Option<&Path>) -> EngineInfo {
    unavailable(EngineId::LibreOffice)
}

#[cfg(feature = "external-tools")]
fn detect_pandoc(managed_dir: Option<&Path>) -> EngineInfo {
    let (bin, managed) = resolve_external_bin(
        EngineId::Pandoc,
        managed_dir,
        &["pandoc"],
        &["pandoc.exe"],
        &[r"Pandoc\pandoc.exe"],
    );
    detect_external(EngineId::Pandoc, bin, managed, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_pandoc(_managed_dir: Option<&Path>) -> EngineInfo {
    unavailable(EngineId::Pandoc)
}

#[cfg(feature = "external-tools")]
fn detect_pdftotext(managed_dir: Option<&Path>) -> EngineInfo {
    let (bin, managed) = resolve_external_bin(
        EngineId::PdfToText,
        managed_dir,
        &["pdftotext"],
        &["pdftotext.exe"],
        &[],
    );
    detect_external(EngineId::PdfToText, bin, managed, &["-v"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_pdftotext(_managed_dir: Option<&Path>) -> EngineInfo {
    unavailable(EngineId::PdfToText)
}

#[cfg(feature = "external-tools")]
fn detect_pdftoppm(managed_dir: Option<&Path>) -> EngineInfo {
    let (bin, managed) = resolve_external_bin(
        EngineId::PdfToPpm,
        managed_dir,
        &["pdftoppm"],
        &["pdftoppm.exe"],
        &[],
    );
    detect_external(EngineId::PdfToPpm, bin, managed, &["-v"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_pdftoppm(_managed_dir: Option<&Path>) -> EngineInfo {
    unavailable(EngineId::PdfToPpm)
}

#[cfg(feature = "external-tools")]
fn detect_ffmpeg(managed_dir: Option<&Path>) -> EngineInfo {
    let (bin, managed) = resolve_external_bin(
        EngineId::Ffmpeg,
        managed_dir,
        &["ffmpeg"],
        &["ffmpeg.exe"],
        &[],
    );
    detect_external(EngineId::Ffmpeg, bin, managed, &["-version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_ffmpeg(_managed_dir: Option<&Path>) -> EngineInfo {
    unavailable(EngineId::Ffmpeg)
}

#[cfg(feature = "external-tools")]
fn detect_ffprobe(managed_dir: Option<&Path>) -> EngineInfo {
    let (bin, managed) = resolve_external_bin(
        EngineId::Ffprobe,
        managed_dir,
        &["ffprobe"],
        &["ffprobe.exe"],
        &[],
    );
    detect_external(EngineId::Ffprobe, bin, managed, &["-version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_ffprobe(_managed_dir: Option<&Path>) -> EngineInfo {
    unavailable(EngineId::Ffprobe)
}

#[cfg(feature = "external-tools")]
fn detect_heif_convert(managed_dir: Option<&Path>) -> EngineInfo {
    let (bin, managed) = resolve_external_bin(
        EngineId::HeifConvert,
        managed_dir,
        &["heif-convert"],
        &["heif-convert.exe"],
        &[],
    );
    detect_external(EngineId::HeifConvert, bin, managed, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_heif_convert(_managed_dir: Option<&Path>) -> EngineInfo {
    unavailable(EngineId::HeifConvert)
}

#[cfg(feature = "external-tools")]
fn detect_avifdec(managed_dir: Option<&Path>) -> EngineInfo {
    let (bin, managed) = resolve_external_bin(
        EngineId::AvifDec,
        managed_dir,
        &["avifdec"],
        &["avifdec.exe"],
        &[],
    );
    detect_external(EngineId::AvifDec, bin, managed, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_avifdec(_managed_dir: Option<&Path>) -> EngineInfo {
    unavailable(EngineId::AvifDec)
}

#[cfg(feature = "external-tools")]
fn detect_avifenc(managed_dir: Option<&Path>) -> EngineInfo {
    let (bin, managed) = resolve_external_bin(
        EngineId::AvifEnc,
        managed_dir,
        &["avifenc"],
        &["avifenc.exe"],
        &[],
    );
    detect_external(EngineId::AvifEnc, bin, managed, &["--version"])
}

#[cfg(not(feature = "external-tools"))]
fn detect_avifenc(_managed_dir: Option<&Path>) -> EngineInfo {
    unavailable(EngineId::AvifEnc)
}

#[cfg(feature = "external-tools")]
fn detect_unrar(managed_dir: Option<&Path>) -> EngineInfo {
    let (bin, managed) = resolve_external_bin(
        EngineId::Unrar,
        managed_dir,
        &["unrar"],
        &["UnRAR.exe", "unrar.exe"],
        &[r"WinRAR\UnRAR.exe"],
    );
    detect_external(EngineId::Unrar, bin, managed, &[])
}

#[cfg(not(feature = "external-tools"))]
fn detect_unrar(_managed_dir: Option<&Path>) -> EngineInfo {
    unavailable(EngineId::Unrar)
}

#[cfg(feature = "external-tools")]
fn detect_external(
    id: EngineId,
    bin: Option<PathBuf>,
    managed: bool,
    args: &[&str],
) -> EngineInfo {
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
        managed,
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
