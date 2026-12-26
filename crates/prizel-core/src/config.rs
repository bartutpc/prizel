use crate::branding::DEFAULT_TIMEOUT_SECS;
use crate::error::PrizelError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConflictPolicy {
    #[default]
    Rename,
    Overwrite,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MultiPagePdfMode {
    #[default]
    Subfolder,
    Flat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoQuality {
    Fast,
    #[default]
    Balanced,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Auto,
    Tr,
    En,
    Es,
    De,
    #[serde(rename = "zh-CN")]
    ZhCn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub language: Language,
    pub theme: ThemeMode,
    pub default_output_dir: Option<PathBuf>,
    pub conflict_policy: ConflictPolicy,
    pub jpeg_quality: u8,
    pub pdf_render_dpi: u16,
    pub multi_page_pdf_mode: MultiPagePdfMode,
    pub timeout_secs: u64,
    pub max_concurrency: usize,
    pub audio_bitrate_kbps: u16,
    pub video_quality: VideoQuality,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Language::Auto,
            theme: ThemeMode::Dark,
            default_output_dir: None,
            conflict_policy: ConflictPolicy::Rename,
            jpeg_quality: 85,
            pdf_render_dpi: 150,
            multi_page_pdf_mode: MultiPagePdfMode::Subfolder,
            timeout_secs: DEFAULT_TIMEOUT_SECS,
            max_concurrency: 4,
            audio_bitrate_kbps: 192,
            video_quality: VideoQuality::Balanced,
        }
    }
}

impl AppConfig {
    pub fn sanitized(mut self) -> Self {
        self.jpeg_quality = self.jpeg_quality.clamp(1, 100);
        self.pdf_render_dpi = self.pdf_render_dpi.clamp(72, 600);
        self.timeout_secs = self.timeout_secs.clamp(15, 3600);
        self.max_concurrency = self.max_concurrency.clamp(1, 8);
        self.audio_bitrate_kbps = self.audio_bitrate_kbps.clamp(64, 320);
        self.default_output_dir = self
            .default_output_dir
            .filter(|p| !p.as_os_str().is_empty());
        self
    }
}

#[derive(Debug, Clone)]
pub struct ConfigStore {
    config_dir: PathBuf,
    file_path: PathBuf,
}

impl ConfigStore {
    pub fn new(config_dir: PathBuf) -> Self {
        let file_path = config_dir.join("config.json");
        Self {
            config_dir,
            file_path,
        }
    }

    pub fn config_file_path(&self) -> &Path {
        &self.file_path
    }

    pub fn load(&self) -> AppConfig {
        let Ok(raw) = fs::read_to_string(&self.file_path) else {
            return AppConfig::default();
        };
        serde_json::from_str::<AppConfig>(&raw)
            .map(AppConfig::sanitized)
            .unwrap_or_default()
    }

    pub fn save(&self, config: &AppConfig) -> Result<AppConfig, PrizelError> {
        let clean = config.clone().sanitized();
        fs::create_dir_all(&self.config_dir).map_err(|source| PrizelError::Io {
            path: self.config_dir.display().to_string(),
            source,
        })?;

        let serialized = serde_json::to_string_pretty(&clean).map_err(|err| {
            PrizelError::InvalidInput(format!("Ayarlar JSON olarak serileştirilemedi: {err}"))
        })?;

        let tmp_path = self.config_dir.join("config.json.tmp");
        fs::write(&tmp_path, serialized.as_bytes()).map_err(|source| PrizelError::Io {
            path: tmp_path.display().to_string(),
            source,
        })?;

        if let Err(err) = fs::rename(&tmp_path, &self.file_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(PrizelError::Io {
                path: self.file_path.display().to_string(),
                source: err,
            });
        }

        Ok(clean)
    }
}

/// Copies `config.json` and `history.json` once from a legacy app config dir
/// (e.g. `com.morpho.app`) into `new_dir` without deleting `legacy_dir`.
/// Returns `true` if at least one file was copied.
pub fn migrate_legacy_app_dir(new_dir: &Path, legacy_dir: &Path) -> bool {
    if new_dir == legacy_dir || new_dir.join("config.json").exists() || !legacy_dir.is_dir() {
        return false;
    }

    let legacy_config = legacy_dir.join("config.json");
    let legacy_history = legacy_dir.join("history.json");
    let has_config = legacy_config.is_file();
    let has_history = legacy_history.is_file();
    if !has_config && !has_history {
        return false;
    }

    if fs::create_dir_all(new_dir).is_err() {
        return false;
    }

    let mut copied = false;
    if has_config && fs::copy(&legacy_config, new_dir.join("config.json")).is_ok() {
        copied = true;
    }
    let new_history = new_dir.join("history.json");
    if has_history && !new_history.exists() && fs::copy(&legacy_history, &new_history).is_ok() {
        copied = true;
    }

    copied
}
