use prizel_core::engines::{EngineId, EngineRegistry, HostPlatform};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Once;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 20_000;
const MAX_EXTRACTED_BYTES: u64 = 1_500_000_000;
const MAX_SEARCH_DEPTH: usize = 4;

static RUSTLS_INIT: Once = Once::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallMethod {
    PortableZip,
    Winget,
    LinuxPkexec,
    ManualOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineInstallPlanItem {
    pub pack_id: String,
    pub engine_ids: Vec<EngineId>,
    pub method: InstallMethod,
    pub recommended: bool,
    pub estimated_bytes: Option<u64>,
    pub can_auto_install: bool,
    pub available: bool,
    pub managed: bool,
    pub download_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineInstallStage {
    Starting,
    Downloading,
    Verifying,
    Extracting,
    Installing,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineInstallProgress {
    pub pack_id: String,
    pub engine_ids: Vec<EngineId>,
    pub stage: EngineInstallStage,
    pub progress: Option<u8>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub current_index: usize,
    pub total_packs: usize,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnginePackId {
    Ffmpeg,
    Poppler,
    Pandoc,
    Libavif,
    LibreOffice,
    Libheif,
    Unrar,
}

const ALL_PACKS: [EnginePackId; 7] = [
    EnginePackId::Ffmpeg,
    EnginePackId::Poppler,
    EnginePackId::Pandoc,
    EnginePackId::Libavif,
    EnginePackId::LibreOffice,
    EnginePackId::Libheif,
    EnginePackId::Unrar,
];

struct PortableZipSpec {
    url: &'static str,
    sha256: &'static str,
    size_bytes: u64,
    expected_bins: &'static [&'static str],
}

const FFMPEG_ZIP: PortableZipSpec = PortableZipSpec {
    url: "https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip",
    sha256: "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd",
    size_bytes: 119_467_219,
    expected_bins: &["ffmpeg.exe", "ffprobe.exe"],
};

const POPPLER_ZIP: PortableZipSpec = PortableZipSpec {
    url: "https://github.com/oschwartz10612/poppler-windows/releases/download/v26.09.0-0/Release-26.09.0-0.zip",
    sha256: "7a6f256a0ddf7536182246a5733331bf4677cbcc34f4663774947ad34556c8d0",
    size_bytes: 43_709_956,
    expected_bins: &["pdftoppm.exe", "pdftotext.exe"],
};

const PANDOC_ZIP: PortableZipSpec = PortableZipSpec {
    url: "https://github.com/jgm/pandoc/releases/download/3.15/pandoc-3.15-windows-x86_64.zip",
    sha256: "e2a4ef90759932b574f4e4afcf624b7f8b9b14cbba8744e86266a9096d351247",
    size_bytes: 46_261_717,
    expected_bins: &["pandoc.exe"],
};

const LIBAVIF_ZIP: PortableZipSpec = PortableZipSpec {
    url: "https://github.com/AOMediaCodec/libavif/releases/download/v1.4.2/windows-artifacts.zip",
    sha256: "cb2d9fea43dcbab1d0707e3b37eb7b08070ad2fb60a2c188c39ec12382c0484a",
    size_bytes: 15_810_507,
    expected_bins: &["avifdec.exe", "avifenc.exe"],
};

impl EnginePackId {
    pub fn from_engine(id: EngineId) -> Option<Self> {
        match id {
            EngineId::Ffmpeg | EngineId::Ffprobe => Some(Self::Ffmpeg),
            EngineId::PdfToPpm | EngineId::PdfToText => Some(Self::Poppler),
            EngineId::Pandoc => Some(Self::Pandoc),
            EngineId::AvifDec | EngineId::AvifEnc => Some(Self::Libavif),
            EngineId::LibreOffice => Some(Self::LibreOffice),
            EngineId::HeifConvert => Some(Self::Libheif),
            EngineId::Unrar => Some(Self::Unrar),
            EngineId::NativeRust | EngineId::RsvgConvert => None,
        }
    }

    pub fn subdir(self) -> &'static str {
        match self {
            Self::Ffmpeg => "ffmpeg",
            Self::Poppler => "poppler",
            Self::Pandoc => "pandoc",
            Self::Libavif => "libavif",
            Self::LibreOffice => "libreoffice",
            Self::Libheif => "libheif",
            Self::Unrar => "unrar",
        }
    }

    pub fn engine_ids(self) -> Vec<EngineId> {
        match self {
            Self::Ffmpeg => vec![EngineId::Ffmpeg, EngineId::Ffprobe],
            Self::Poppler => vec![EngineId::PdfToText, EngineId::PdfToPpm],
            Self::Pandoc => vec![EngineId::Pandoc],
            Self::Libavif => vec![EngineId::AvifDec, EngineId::AvifEnc],
            Self::LibreOffice => vec![EngineId::LibreOffice],
            Self::Libheif => vec![EngineId::HeifConvert],
            Self::Unrar => vec![EngineId::Unrar],
        }
    }

    pub fn recommended(self) -> bool {
        matches!(self, Self::Ffmpeg | Self::Poppler | Self::Pandoc)
    }

    fn portable_zip(self) -> Option<&'static PortableZipSpec> {
        match self {
            Self::Ffmpeg => Some(&FFMPEG_ZIP),
            Self::Poppler => Some(&POPPLER_ZIP),
            Self::Pandoc => Some(&PANDOC_ZIP),
            Self::Libavif => Some(&LIBAVIF_ZIP),
            Self::LibreOffice | Self::Libheif | Self::Unrar => None,
        }
    }

    fn winget_id(self) -> Option<&'static str> {
        match self {
            Self::LibreOffice => Some("TheDocumentFoundation.LibreOffice"),
            Self::Unrar => Some("RARLab.WinRAR"),
            _ => None,
        }
    }

    fn linux_package(self, platform: HostPlatform) -> Option<&'static str> {
        match (platform, self) {
            (HostPlatform::LinuxArch, Self::LibreOffice) => Some("libreoffice-fresh"),
            (HostPlatform::LinuxArch, Self::Pandoc) => Some("pandoc-cli"),
            (HostPlatform::LinuxArch, Self::Poppler) => Some("poppler"),
            (HostPlatform::LinuxArch, Self::Ffmpeg) => Some("ffmpeg"),
            (HostPlatform::LinuxArch, Self::Libheif) => Some("libheif"),
            (HostPlatform::LinuxArch, Self::Libavif) => Some("libavif"),
            (HostPlatform::LinuxArch, Self::Unrar) => Some("unrar"),

            (HostPlatform::LinuxDebian, Self::LibreOffice) => Some("libreoffice"),
            (HostPlatform::LinuxDebian, Self::Pandoc) => Some("pandoc"),
            (HostPlatform::LinuxDebian, Self::Poppler) => Some("poppler-utils"),
            (HostPlatform::LinuxDebian, Self::Ffmpeg) => Some("ffmpeg"),
            (HostPlatform::LinuxDebian, Self::Libheif) => Some("libheif-examples"),
            (HostPlatform::LinuxDebian, Self::Libavif) => Some("libavif-bin"),
            (HostPlatform::LinuxDebian, Self::Unrar) => Some("unrar"),

            (HostPlatform::LinuxFedora, Self::LibreOffice) => Some("libreoffice"),
            (HostPlatform::LinuxFedora, Self::Pandoc) => Some("pandoc"),
            (HostPlatform::LinuxFedora, Self::Poppler) => Some("poppler-utils"),
            (HostPlatform::LinuxFedora, Self::Ffmpeg) => Some("ffmpeg"),
            (HostPlatform::LinuxFedora, Self::Libheif) => Some("libheif-tools"),
            (HostPlatform::LinuxFedora, Self::Libavif) => Some("libavif-tools"),
            (HostPlatform::LinuxFedora, Self::Unrar) => Some("unrar"),

            (HostPlatform::LinuxSuse, Self::LibreOffice) => Some("libreoffice"),
            (HostPlatform::LinuxSuse, Self::Pandoc) => Some("pandoc"),
            (HostPlatform::LinuxSuse, Self::Poppler) => Some("poppler-tools"),
            (HostPlatform::LinuxSuse, Self::Ffmpeg) => Some("ffmpeg"),
            (HostPlatform::LinuxSuse, Self::Libheif) => Some("libheif-tools"),
            (HostPlatform::LinuxSuse, Self::Libavif) => Some("libavif-tools"),
            (HostPlatform::LinuxSuse, Self::Unrar) => Some("unrar"),

            _ => None,
        }
    }

    fn install_method(self, platform: HostPlatform) -> InstallMethod {
        match platform {
            HostPlatform::Windows => {
                if self.portable_zip().is_some() {
                    InstallMethod::PortableZip
                } else if self.winget_id().is_some() {
                    InstallMethod::Winget
                } else {
                    InstallMethod::ManualOnly
                }
            }
            HostPlatform::LinuxArch
            | HostPlatform::LinuxDebian
            | HostPlatform::LinuxFedora
            | HostPlatform::LinuxSuse => InstallMethod::LinuxPkexec,
            HostPlatform::Macos | HostPlatform::LinuxOther => InstallMethod::ManualOnly,
        }
    }

    fn estimated_bytes(self, platform: HostPlatform) -> Option<u64> {
        match (platform, self) {
            (HostPlatform::Windows, _) => match self {
                Self::Ffmpeg => Some(FFMPEG_ZIP.size_bytes),
                Self::Poppler => Some(POPPLER_ZIP.size_bytes),
                Self::Pandoc => Some(PANDOC_ZIP.size_bytes),
                Self::Libavif => Some(LIBAVIF_ZIP.size_bytes),
                Self::LibreOffice => Some(350_000_000),
                Self::Unrar => Some(4_000_000),
                Self::Libheif => None,
            },
            _ => None,
        }
    }

    fn download_url(self) -> Option<&'static str> {
        match self {
            Self::Ffmpeg => Some(FFMPEG_ZIP.url),
            Self::Poppler => Some(POPPLER_ZIP.url),
            Self::Pandoc => Some(PANDOC_ZIP.url),
            Self::Libavif => Some(LIBAVIF_ZIP.url),
            Self::LibreOffice => Some("https://www.libreoffice.org/download/download-libreoffice/"),
            Self::Unrar => Some("https://www.rarlab.com/download.htm"),
            Self::Libheif => Some("https://github.com/strukturag/libheif/releases"),
        }
    }
}

pub fn dedup_packs(engine_ids: &[EngineId]) -> Vec<EnginePackId> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for &id in engine_ids {
        if let Some(pack) = EnginePackId::from_engine(id) {
            if seen.insert(pack) {
                out.push(pack);
            }
        }
    }
    out
}

pub fn build_install_plan(
    platform: HostPlatform,
    registry: &EngineRegistry,
) -> Vec<EngineInstallPlanItem> {
    ALL_PACKS
        .iter()
        .copied()
        .map(|pack| {
            let engine_ids = pack.engine_ids();
            let available = engine_ids.iter().all(|&id| registry.is_available(id));
            let managed = engine_ids
                .iter()
                .any(|&id| registry.get(id).is_some_and(|e| e.managed));
            let method = pack.install_method(platform);
            EngineInstallPlanItem {
                pack_id: pack.subdir().to_string(),
                engine_ids,
                method,
                recommended: pack.recommended(),
                estimated_bytes: pack.estimated_bytes(platform),
                can_auto_install: method != InstallMethod::ManualOnly,
                available,
                managed,
                download_url: pack.download_url().map(ToOwned::to_owned),
            }
        })
        .collect()
}

pub fn build_linux_pkexec_args(platform: HostPlatform, pkgs: &[&str]) -> Option<Vec<String>> {
    if pkgs.is_empty() {
        return None;
    }
    let mut unique: Vec<&str> = Vec::new();
    for &pkg in pkgs {
        if !unique.contains(&pkg) {
            unique.push(pkg);
        }
    }
    match platform {
        HostPlatform::LinuxArch => {
            let mut args = vec![
                "pacman".to_string(),
                "-S".to_string(),
                "--noconfirm".to_string(),
                "--needed".to_string(),
            ];
            args.extend(unique.into_iter().map(ToOwned::to_owned));
            Some(args)
        }
        HostPlatform::LinuxDebian => {
            let mut args = vec![
                "sh".to_string(),
                "-c".to_string(),
                "apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y \"$@\""
                    .to_string(),
                "_".to_string(),
            ];
            args.extend(unique.into_iter().map(ToOwned::to_owned));
            Some(args)
        }
        HostPlatform::LinuxFedora => {
            let mut args = vec!["dnf".to_string(), "install".to_string(), "-y".to_string()];
            args.extend(unique.into_iter().map(ToOwned::to_owned));
            Some(args)
        }
        HostPlatform::LinuxSuse => {
            let mut args = vec![
                "zypper".to_string(),
                "--non-interactive".to_string(),
                "install".to_string(),
            ];
            args.extend(unique.into_iter().map(ToOwned::to_owned));
            Some(args)
        }
        _ => None,
    }
}

pub(crate) fn ensure_rustls_provider() {
    RUSTLS_INIT.call_once(|| {
        // Intentional: use `ring` instead of `aws-lc-rs` to avoid pulling `aws-lc-sys` into Windows CI builds.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn verify_sha256_hex(actual_hex: &str, expected_hex: &str) -> Result<(), String> {
    if actual_hex.eq_ignore_ascii_case(expected_hex) {
        Ok(())
    } else {
        Err(format!(
            "SHA256 doğrulaması başarısız (beklenen: {expected_hex}, alınan: {actual_hex})"
        ))
    }
}

fn find_bin_in_dir(dir: &Path, bin_names: &[&str], depth: usize) -> Option<PathBuf> {
    if depth > MAX_SEARCH_DEPTH {
        return None;
    }
    let read_dir = fs::read_dir(dir).ok()?;
    let mut entries: Vec<PathBuf> = read_dir.flatten().map(|e| e.path()).collect();
    entries.sort();

    let mut subdirs = Vec::new();
    for entry in entries {
        let Ok(ft) = fs::symlink_metadata(&entry).map(|m| m.file_type()) else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_file() {
            if let Some(name) = entry.file_name().and_then(|n| n.to_str()) {
                if bin_names.iter().any(|b| name.eq_ignore_ascii_case(b)) {
                    return Some(entry);
                }
            }
        } else if ft.is_dir() {
            subdirs.push(entry);
        }
    }

    for sub in subdirs {
        if let Some(found) = find_bin_in_dir(&sub, bin_names, depth + 1) {
            return Some(found);
        }
    }
    None
}

pub fn extract_zip_safely(zip_path: &Path, staging_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(staging_dir)
        .map_err(|err| format!("Geçici açma klasörü oluşturulamadı: {err}"))?;

    let file = File::open(zip_path).map_err(|err| format!("Arşiv açılamadı: {err}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|err| format!("Geçersiz ZIP arşivi: {err}"))?;

    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(format!(
            "Arşiv çok fazla dosya içeriyor ({} > {MAX_ZIP_ENTRIES})",
            archive.len()
        ));
    }

    let mut total_written: u64 = 0;
    let mut buf = [0u8; 64 * 1024];

    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|err| format!("ZIP girdisi okunamadı: {err}"))?;

        if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            return Err("ZIP arşivi desteklenmeyen sembolik bağlantı içeriyor".to_string());
        }

        let Some(rel_path) = entry.enclosed_name() else {
            return Err("ZIP arşivi güvensiz dosya yolu içeriyor".to_string());
        };
        let out_path = staging_dir.join(rel_path);

        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|err| format!("Klasör oluşturulamadı ({}): {err}", out_path.display()))?;
            continue;
        }

        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Üst klasör oluşturulamadı ({}): {err}", parent.display()))?;
        }

        let mut out_file = File::create(&out_path)
            .map_err(|err| format!("Dosya oluşturulamadı ({}): {err}", out_path.display()))?;
        loop {
            let n = entry
                .read(&mut buf)
                .map_err(|err| format!("ZIP içeriği okunamadı: {err}"))?;
            if n == 0 {
                break;
            }
            total_written = total_written
                .checked_add(n as u64)
                .ok_or_else(|| "Açılan boyut sınırı aşıldı".to_string())?;
            if total_written > MAX_EXTRACTED_BYTES {
                return Err(format!(
                    "Arşiv açıldığında izin verilen boyut sınırını aşıyor (>{MAX_EXTRACTED_BYTES} bayt)"
                ));
            }
            out_file
                .write_all(&buf[..n])
                .map_err(|err| format!("Dosya yazılamadı ({}): {err}", out_path.display()))?;
        }

        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let safe_mode = mode & 0o777;
            if safe_mode != 0 {
                let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(safe_mode));
            }
        }
    }

    Ok(())
}

fn swap_staged_pack(
    managed_dir: &Path,
    subdir: &str,
    staging_dir: &Path,
    expected_bins: &[&str],
) -> Result<(), String> {
    for &bin in expected_bins {
        if find_bin_in_dir(staging_dir, &[bin], 0).is_none() {
            return Err(format!(
                "İndirilen pakette beklenen çalıştırılabilir dosya bulunamadı: {bin}"
            ));
        }
    }

    let target = managed_dir.join(subdir);
    let backup = managed_dir.join(format!(".old-{subdir}-{}", Uuid::new_v4().simple()));
    let had_existing = target.exists();

    if had_existing {
        fs::rename(&target, &backup)
            .map_err(|err| format!("Eski motor klasörü taşınamadı: {err}"))?;
    }

    if let Err(err) = fs::rename(staging_dir, &target) {
        if had_existing {
            let _ = fs::rename(&backup, &target);
        }
        return Err(format!("Yeni motor klasörü yerleştirilemedi: {err}"));
    }

    if had_existing {
        let _ = fs::remove_dir_all(&backup);
    }
    Ok(())
}

async fn install_portable_zip<F>(
    managed_dir: &Path,
    pack: EnginePackId,
    spec: &PortableZipSpec,
    current_index: usize,
    total_packs: usize,
    cancel: &CancellationToken,
    emit: &mut F,
) -> Result<(), String>
where
    F: FnMut(EngineInstallProgress),
{
    ensure_rustls_provider();
    fs::create_dir_all(managed_dir)
        .map_err(|err| format!("Motor klasörü oluşturulamadı: {err}"))?;

    let token_id = Uuid::new_v4().simple().to_string();
    let tmp_zip = managed_dir.join(format!(".tmp-{}-{token_id}.zip", pack.subdir()));
    let staging_dir = managed_dir.join(format!(".staging-{}-{token_id}", pack.subdir()));
    let engine_ids = pack.engine_ids();

    let result = async {
        emit(EngineInstallProgress {
            pack_id: pack.subdir().to_string(),
            engine_ids: engine_ids.clone(),
            stage: EngineInstallStage::Downloading,
            progress: Some(0),
            downloaded_bytes: 0,
            total_bytes: Some(spec.size_bytes),
            current_index,
            total_packs,
            detail: None,
        });

        let client = reqwest::Client::builder()
            .user_agent(concat!("Prizel/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::limited(10))
            .connect_timeout(Duration::from_secs(30))
            .build()
            .map_err(|err| format!("HTTP istemcisi başlatılamadı: {err}"))?;

        let mut resp = tokio::select! {
            res = client.get(spec.url).send() => res.map_err(|err| format!("İndirme başlatılamadı: {err}"))?,
            () = cancel.cancelled() => return Err("cancelled".to_string()),
        };

        if !resp.status().is_success() {
            return Err(format!("İndirme başarısız oldu (HTTP {})", resp.status()));
        }

        let total_bytes = resp.content_length().or(Some(spec.size_bytes));
        let mut out_file = tokio::fs::File::create(&tmp_zip)
            .await
            .map_err(|err| format!("Geçici arşiv dosyası oluşturulamadı: {err}"))?;

        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let mut last_emit = Instant::now();
        let mut last_pct: Option<u8> = Some(0);

        loop {
            let chunk_opt = tokio::select! {
                res = resp.chunk() => res.map_err(|err| format!("İndirme sırasında hata: {err}"))?,
                () = cancel.cancelled() => return Err("cancelled".to_string()),
            };
            let Some(chunk) = chunk_opt else {
                break;
            };
            downloaded = downloaded
                .checked_add(chunk.len() as u64)
                .ok_or_else(|| "İndirme boyutu taşması".to_string())?;
            if downloaded > MAX_DOWNLOAD_BYTES {
                return Err(format!(
                    "İndirilen dosya izin verilen boyut sınırını aştı (>{MAX_DOWNLOAD_BYTES} bayt)"
                ));
            }
            hasher.update(&chunk);
            out_file
                .write_all(&chunk)
                .await
                .map_err(|err| format!("İndirilen veri yazılamadı: {err}"))?;

            let pct = total_bytes
                .filter(|&t| t > 0)
                .map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8);
            if last_emit.elapsed() >= Duration::from_millis(100) || pct != last_pct {
                last_emit = Instant::now();
                last_pct = pct;
                emit(EngineInstallProgress {
                    pack_id: pack.subdir().to_string(),
                    engine_ids: engine_ids.clone(),
                    stage: EngineInstallStage::Downloading,
                    progress: pct,
                    downloaded_bytes: downloaded,
                    total_bytes,
                    current_index,
                    total_packs,
                    detail: None,
                });
            }
        }

        out_file
            .flush()
            .await
            .map_err(|err| format!("İndirilen arşiv diske yazılamadı: {err}"))?;
        drop(out_file);

        if cancel.is_cancelled() {
            return Err("cancelled".to_string());
        }

        emit(EngineInstallProgress {
            pack_id: pack.subdir().to_string(),
            engine_ids: engine_ids.clone(),
            stage: EngineInstallStage::Verifying,
            progress: Some(100),
            downloaded_bytes: downloaded,
            total_bytes,
            current_index,
            total_packs,
            detail: None,
        });

        let actual_hex = bytes_to_hex(&hasher.finalize());
        verify_sha256_hex(&actual_hex, spec.sha256)?;

        if cancel.is_cancelled() {
            return Err("cancelled".to_string());
        }

        emit(EngineInstallProgress {
            pack_id: pack.subdir().to_string(),
            engine_ids: engine_ids.clone(),
            stage: EngineInstallStage::Extracting,
            progress: None,
            downloaded_bytes: downloaded,
            total_bytes,
            current_index,
            total_packs,
            detail: None,
        });

        let zip_clone = tmp_zip.clone();
        let staging_clone = staging_dir.clone();
        let managed_clone = managed_dir.to_path_buf();
        let subdir = pack.subdir();
        let expected_bins = spec.expected_bins;

        tokio::task::spawn_blocking(move || {
            extract_zip_safely(&zip_clone, &staging_clone)?;
            swap_staged_pack(&managed_clone, subdir, &staging_clone, expected_bins)
        })
        .await
        .map_err(|err| format!("Paket açma görevi çöktü: {err}"))??;

        Ok(())
    }
    .await;

    let _ = fs::remove_file(&tmp_zip);
    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }

    result
}

async fn run_install_command(
    program: &Path,
    args: &[String],
    cancel: &CancellationToken,
) -> Result<(), String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|err| format!("Kurulum komutu başlatılamadı ({}): {err}", program.display()))?;

    let status = tokio::select! {
        res = child.wait() => res.map_err(|err| format!("Kurulum süreci beklenemedi: {err}"))?,
        () = cancel.cancelled() => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err("cancelled".to_string());
        }
    };

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "Kurulum komutu hata koduyla sonlandı (kod: {:?})",
            status.code()
        ))
    }
}

async fn install_winget_pack(
    winget_id: &str,
    cancel: &CancellationToken,
) -> Result<(), String> {
    let winget = which::which("winget")
        .map_err(|_| "Windows winget bulunamadı. Lütfen resmi indirme bağlantısını kullanın.".to_string())?;
    let args = vec![
        "install".to_string(),
        "--id".to_string(),
        winget_id.to_string(),
        "--exact".to_string(),
        "--silent".to_string(),
        "--accept-package-agreements".to_string(),
        "--accept-source-agreements".to_string(),
        "--disable-interactivity".to_string(),
    ];
    run_install_command(&winget, &args, cancel).await
}

async fn install_linux_pkexec_batch(
    platform: HostPlatform,
    packs: &[EnginePackId],
    cancel: &CancellationToken,
) -> Result<(), String> {
    let pkexec = which::which("pkexec").map_err(|_| {
        "pkexec (Polkit) bulunamadı. Gelişmiş bölümündeki terminal komutunu kullanabilirsiniz."
            .to_string()
    })?;
    let pkgs: Vec<&str> = packs
        .iter()
        .filter_map(|p| p.linux_package(platform))
        .collect();
    let args = build_linux_pkexec_args(platform, &pkgs)
        .ok_or_else(|| "Bu Linux dağıtımı için otomatik kurulum komutu bulunamadı".to_string())?;
    run_install_command(&pkexec, &args, cancel).await
}

pub async fn install_engines<F>(
    platform: HostPlatform,
    managed_dir: &Path,
    engine_ids: &[EngineId],
    registry: &EngineRegistry,
    cancel: &CancellationToken,
    mut emit: F,
) -> Result<(), String>
where
    F: FnMut(EngineInstallProgress),
{
    let packs: Vec<EnginePackId> = dedup_packs(engine_ids)
        .into_iter()
        .filter(|pack| pack.engine_ids().iter().any(|&id| !registry.is_available(id)))
        .collect();

    if packs.is_empty() {
        return Ok(());
    }

    let mut pkexec_packs = Vec::new();
    let mut direct_packs = Vec::new();
    let mut manual_packs = Vec::new();

    for pack in packs {
        match pack.install_method(platform) {
            InstallMethod::LinuxPkexec => pkexec_packs.push(pack),
            InstallMethod::PortableZip | InstallMethod::Winget => direct_packs.push(pack),
            InstallMethod::ManualOnly => manual_packs.push(pack),
        }
    }

    let total_packs =
        direct_packs.len() + usize::from(!pkexec_packs.is_empty()) + manual_packs.len();
    let mut current_index: usize = 0;

    if !pkexec_packs.is_empty() {
        current_index += 1;
        let combined_engine_ids: Vec<EngineId> = pkexec_packs
            .iter()
            .flat_map(|p| p.engine_ids())
            .collect();
        let pack_label = if pkexec_packs.len() == 1 {
            pkexec_packs[0].subdir().to_string()
        } else {
            "system_batch".to_string()
        };

        emit(EngineInstallProgress {
            pack_id: pack_label.clone(),
            engine_ids: combined_engine_ids.clone(),
            stage: EngineInstallStage::Installing,
            progress: None,
            downloaded_bytes: 0,
            total_bytes: None,
            current_index,
            total_packs,
            detail: None,
        });

        match install_linux_pkexec_batch(platform, &pkexec_packs, cancel).await {
            Ok(()) => {
                emit(EngineInstallProgress {
                    pack_id: pack_label,
                    engine_ids: combined_engine_ids,
                    stage: EngineInstallStage::Completed,
                    progress: Some(100),
                    downloaded_bytes: 0,
                    total_bytes: None,
                    current_index,
                    total_packs,
                    detail: None,
                });
            }
            Err(err) => {
                let stage = if err == "cancelled" {
                    EngineInstallStage::Cancelled
                } else {
                    EngineInstallStage::Failed
                };
                emit(EngineInstallProgress {
                    pack_id: pack_label,
                    engine_ids: combined_engine_ids,
                    stage,
                    progress: None,
                    downloaded_bytes: 0,
                    total_bytes: None,
                    current_index,
                    total_packs,
                    detail: if stage == EngineInstallStage::Cancelled {
                        None
                    } else {
                        Some(err.clone())
                    },
                });
                return Err(err);
            }
        }
    }

    for pack in direct_packs {
        if cancel.is_cancelled() {
            return Err("cancelled".to_string());
        }
        current_index += 1;
        let engine_ids = pack.engine_ids();
        let pack_id = pack.subdir().to_string();

        emit(EngineInstallProgress {
            pack_id: pack_id.clone(),
            engine_ids: engine_ids.clone(),
            stage: EngineInstallStage::Starting,
            progress: None,
            downloaded_bytes: 0,
            total_bytes: pack.estimated_bytes(platform),
            current_index,
            total_packs,
            detail: None,
        });

        let res = match pack.install_method(platform) {
            InstallMethod::PortableZip => {
                let spec = pack
                    .portable_zip()
                    .ok_or_else(|| format!("Taşınabilir paket tanımı bulunamadı: {pack_id}"))?;
                install_portable_zip(
                    managed_dir,
                    pack,
                    spec,
                    current_index,
                    total_packs,
                    cancel,
                    &mut emit,
                )
                .await
            }
            InstallMethod::Winget => {
                let winget_id = pack
                    .winget_id()
                    .ok_or_else(|| format!("winget paket kimliği bulunamadı: {pack_id}"))?;
                emit(EngineInstallProgress {
                    pack_id: pack_id.clone(),
                    engine_ids: engine_ids.clone(),
                    stage: EngineInstallStage::Installing,
                    progress: None,
                    downloaded_bytes: 0,
                    total_bytes: pack.estimated_bytes(platform),
                    current_index,
                    total_packs,
                    detail: None,
                });
                install_winget_pack(winget_id, cancel).await
            }
            _ => unreachable!(),
        };

        match res {
            Ok(()) => {
                emit(EngineInstallProgress {
                    pack_id,
                    engine_ids,
                    stage: EngineInstallStage::Completed,
                    progress: Some(100),
                    downloaded_bytes: pack.estimated_bytes(platform).unwrap_or(0),
                    total_bytes: pack.estimated_bytes(platform),
                    current_index,
                    total_packs,
                    detail: None,
                });
            }
            Err(err) => {
                let stage = if err == "cancelled" {
                    EngineInstallStage::Cancelled
                } else {
                    EngineInstallStage::Failed
                };
                emit(EngineInstallProgress {
                    pack_id,
                    engine_ids,
                    stage,
                    progress: None,
                    downloaded_bytes: 0,
                    total_bytes: pack.estimated_bytes(platform),
                    current_index,
                    total_packs,
                    detail: if stage == EngineInstallStage::Cancelled {
                        None
                    } else {
                        Some(err.clone())
                    },
                });
                return Err(err);
            }
        }
    }

    if !manual_packs.is_empty() {
        let mut last_err = String::new();
        for pack in manual_packs {
            current_index += 1;
            let msg = format!(
                "Bu motor bu platformda otomatik kurulumu desteklemiyor: {}",
                pack.subdir()
            );
            emit(EngineInstallProgress {
                pack_id: pack.subdir().to_string(),
                engine_ids: pack.engine_ids(),
                stage: EngineInstallStage::Failed,
                progress: None,
                downloaded_bytes: 0,
                total_bytes: None,
                current_index,
                total_packs,
                detail: Some(msg.clone()),
            });
            last_err = msg;
        }
        return Err(last_err);
    }

    Ok(())
}

pub fn uninstall_managed_pack(managed_dir: &Path, engine_id: EngineId) -> Result<bool, String> {
    let Some(pack) = EnginePackId::from_engine(engine_id) else {
        return Ok(false);
    };
    let target = managed_dir.join(pack.subdir());
    if !target.exists() {
        return Ok(false);
    }
    fs::remove_dir_all(&target).map_err(|err| format!("Motor klasörü silinemedi: {err}"))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("prizel-installer-test-{}", Uuid::new_v4()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_pack_dedup_and_plan_generation() {
        let deduped = dedup_packs(&[
            EngineId::Ffmpeg,
            EngineId::Ffprobe,
            EngineId::PdfToPpm,
            EngineId::PdfToText,
            EngineId::NativeRust,
        ]);
        assert_eq!(deduped, vec![EnginePackId::Ffmpeg, EnginePackId::Poppler]);

        let registry = EngineRegistry::native_only();
        let win_plan = build_install_plan(HostPlatform::Windows, &registry);
        assert_eq!(win_plan.len(), 7);

        let win_ffmpeg = win_plan.iter().find(|i| i.pack_id == "ffmpeg").unwrap();
        assert_eq!(win_ffmpeg.method, InstallMethod::PortableZip);
        assert!(win_ffmpeg.recommended);
        assert!(win_ffmpeg.can_auto_install);
        assert!(!win_ffmpeg.available);

        let win_lo = win_plan.iter().find(|i| i.pack_id == "libreoffice").unwrap();
        assert_eq!(win_lo.method, InstallMethod::Winget);
        assert!(!win_lo.recommended);
        assert!(win_lo.can_auto_install);

        let win_heif = win_plan.iter().find(|i| i.pack_id == "libheif").unwrap();
        assert_eq!(win_heif.method, InstallMethod::ManualOnly);
        assert!(!win_heif.can_auto_install);

        let arch_plan = build_install_plan(HostPlatform::LinuxArch, &registry);
        assert!(arch_plan
            .iter()
            .all(|item| item.method == InstallMethod::LinuxPkexec && item.can_auto_install));
        let recommended_count = arch_plan.iter().filter(|i| i.recommended).count();
        assert_eq!(recommended_count, 3);
    }

    #[test]
    fn test_sha256_and_safe_zip_extract_and_zip_slip_rejection() {
        let dir = TempDir::new();
        let managed = dir.path().join("engines");
        fs::create_dir_all(&managed).unwrap();

        let payload = b"fake-ffmpeg-binary";
        let mut hasher = Sha256::new();
        hasher.update(payload);
        let expected_hex = bytes_to_hex(&hasher.finalize());
        assert!(verify_sha256_hex(&expected_hex.to_uppercase(), &expected_hex).is_ok());
        assert!(verify_sha256_hex("0000", &expected_hex).is_err());

        // Safe nested zip extraction + binary check + atomic swap + uninstall
        let good_zip = dir.path().join("good.zip");
        {
            let f = File::create(&good_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("ffmpeg-9.1/bin/ffmpeg.exe", opts).unwrap();
            zw.write_all(payload).unwrap();
            zw.start_file("ffmpeg-9.1/bin/ffprobe.exe", opts).unwrap();
            zw.write_all(b"fake-ffprobe-binary").unwrap();
            zw.finish().unwrap();
        }
        let staging = managed.join(".staging-ffmpeg-test");
        extract_zip_safely(&good_zip, &staging).unwrap();
        swap_staged_pack(&managed, "ffmpeg", &staging, &["ffmpeg.exe", "ffprobe.exe"]).unwrap();
        assert!(managed.join("ffmpeg/ffmpeg-9.1/bin/ffmpeg.exe").is_file());
        assert!(uninstall_managed_pack(&managed, EngineId::Ffmpeg).unwrap());
        assert!(!managed.join("ffmpeg").exists());
        assert!(!uninstall_managed_pack(&managed, EngineId::Ffmpeg).unwrap());

        // Zip-slip rejection
        let bad_zip = dir.path().join("evil.zip");
        {
            let f = File::create(&bad_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("../evil.txt", opts).unwrap();
            zw.write_all(b"pwned").unwrap();
            zw.finish().unwrap();
        }
        let bad_staging = managed.join(".staging-evil");
        assert!(extract_zip_safely(&bad_zip, &bad_staging).is_err());
        assert!(!managed.join("evil.txt").exists());
    }

    #[test]
    fn test_linux_pkexec_command_args_for_distros() {
        assert_eq!(
            build_linux_pkexec_args(HostPlatform::LinuxArch, &["ffmpeg", "ffmpeg", "poppler"]),
            Some(vec![
                "pacman".to_string(),
                "-S".to_string(),
                "--noconfirm".to_string(),
                "--needed".to_string(),
                "ffmpeg".to_string(),
                "poppler".to_string(),
            ])
        );
        assert_eq!(
            build_linux_pkexec_args(HostPlatform::LinuxDebian, &["ffmpeg", "pandoc"]),
            Some(vec![
                "sh".to_string(),
                "-c".to_string(),
                "apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y \"$@\""
                    .to_string(),
                "_".to_string(),
                "ffmpeg".to_string(),
                "pandoc".to_string(),
            ])
        );
        assert_eq!(
            build_linux_pkexec_args(HostPlatform::LinuxFedora, &["poppler-utils"]),
            Some(vec![
                "dnf".to_string(),
                "install".to_string(),
                "-y".to_string(),
                "poppler-utils".to_string(),
            ])
        );
        assert_eq!(
            build_linux_pkexec_args(HostPlatform::LinuxSuse, &["poppler-tools"]),
            Some(vec![
                "zypper".to_string(),
                "--non-interactive".to_string(),
                "install".to_string(),
                "poppler-tools".to_string(),
            ])
        );
        assert_eq!(build_linux_pkexec_args(HostPlatform::Windows, &["ffmpeg"]), None);
        assert_eq!(build_linux_pkexec_args(HostPlatform::LinuxArch, &[]), None);
    }
}
