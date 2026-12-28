use crate::engines::EngineId;
use crate::error::PrizelError;
use crate::format::{Format, FormatCategory};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub const MAX_HISTORY_ENTRIES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp_ms: u64,
    pub input_path: PathBuf,
    pub input_name: String,
    pub category: FormatCategory,
    pub source_format: Format,
    pub source_label: String,
    pub target_format: Format,
    pub target_label: String,
    pub output_path: PathBuf,
    pub output_files: Vec<PathBuf>,
    pub output_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<EngineId>,
    pub engine_name: String,
    pub duration_ms: u64,
    pub output_size_bytes: u64,
}

impl HistoryEntry {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        input_path: PathBuf,
        source_format: Format,
        target_format: Format,
        output_path: PathBuf,
        output_files: Vec<PathBuf>,
        output_count: usize,
        engine_name: String,
        duration_ms: u64,
        output_size_bytes: u64,
    ) -> Self {
        let input_name = input_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| input_path.display().to_string());
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        Self {
            id: Uuid::new_v4().to_string(),
            timestamp_ms,
            input_path,
            input_name,
            category: source_format.category(),
            source_format,
            source_label: source_format.label().to_string(),
            target_format,
            target_label: target_format.label().to_string(),
            output_path,
            output_files,
            output_count,
            engine: None,
            engine_name,
            duration_ms,
            output_size_bytes,
        }
    }

    pub fn with_engine(mut self, engine: EngineId) -> Self {
        self.engine = Some(engine);
        self
    }
}

#[derive(Debug, Clone)]
pub struct HistoryStore {
    data_dir: PathBuf,
    file_path: PathBuf,
}

impl HistoryStore {
    pub fn new(data_dir: PathBuf) -> Self {
        let file_path = data_dir.join("history.json");
        Self {
            data_dir,
            file_path,
        }
    }

    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    pub fn load(&self) -> Vec<HistoryEntry> {
        let Ok(raw) = fs::read_to_string(&self.file_path) else {
            return Vec::new();
        };
        serde_json::from_str::<Vec<HistoryEntry>>(&raw).unwrap_or_default()
    }

    pub fn append(&self, entry: HistoryEntry) -> Result<Vec<HistoryEntry>, PrizelError> {
        let mut entries = self.load();
        entries.insert(0, entry);
        entries.truncate(MAX_HISTORY_ENTRIES);
        self.write_all(&entries)?;
        Ok(entries)
    }

    pub fn remove(&self, id: &str) -> Result<Vec<HistoryEntry>, PrizelError> {
        let mut entries = self.load();
        entries.retain(|e| e.id != id);
        self.write_all(&entries)?;
        Ok(entries)
    }

    pub fn clear(&self) -> Result<(), PrizelError> {
        self.write_all(&[])
    }

    fn write_all(&self, entries: &[HistoryEntry]) -> Result<(), PrizelError> {
        fs::create_dir_all(&self.data_dir).map_err(|source| PrizelError::Io {
            path: self.data_dir.display().to_string(),
            source,
        })?;

        let serialized = serde_json::to_string_pretty(entries).map_err(|err| {
            PrizelError::InvalidInput(format!("Geçmiş JSON olarak serileştirilemedi: {err}"))
        })?;

        let tmp_path = self
            .data_dir
            .join(format!("history.{}.tmp", Uuid::new_v4()));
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

        Ok(())
    }
}
