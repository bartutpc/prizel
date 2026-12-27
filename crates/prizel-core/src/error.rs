use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum ErrorPayload {
    UnsupportedFormat { path: String },
    EngineUnavailable { engine: String },
    ConversionFailed { engine: String, detail: String },
    EmptyOutput { engine: String },
    TimedOut { engine: String, seconds: u64 },
    FileAlreadyExists { path: String },
    Cancelled,
    Io { path: String, detail: String },
    InvalidInput { detail: String },
    PathNotAFile { path: String },
    SameSourceAndTarget { format: String },
    UnsupportedConversion { source: String, target: String },
    NoMediaStream,
    PdfNoPages,
    PdfEmptyFile { path: String },
    PdfInvalidPageNumber { value: String },
    PdfInvalidPageRange { value: String, total: usize },
    PdfPageOutOfRange { page: usize, total: usize },
    PdfRangeEmpty,
    PdfMergeNeedsTwo,
    PdfExtractEmpty,
    PdfInvalidRotation { degrees: i32 },
    QueueEmpty,
    QueueAlreadyRunning,
    RevealFailed { detail: String },
}

#[derive(Debug, Error)]
pub enum PrizelError {
    #[error("Desteklenmeyen veya bozuk dosya formatı: {path}")]
    UnsupportedFormat { path: String },

    #[error("Gerekli dönüştürme motoru sistemde bulunamadı: {engine}")]
    EngineUnavailable { engine: String },

    #[error("{engine} dönüştürme sırasında hata verdi: {detail}")]
    ConversionFailed { engine: String, detail: String },

    #[error("{engine} çıktı dosyası üretmedi veya boş dosya oluşturdu")]
    EmptyOutput { engine: String },

    #[error("{engine} işlemi zaman aşımına uğradı ({seconds} sn)")]
    TimedOut { engine: String, seconds: u64 },

    #[error("Hedef dosya zaten mevcut (atlandı): {path}")]
    FileAlreadyExists { path: String },

    #[error("İşlem kullanıcı tarafından iptal edildi")]
    Cancelled,

    #[error("Dosya işlemi başarısız ({path}): {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("Geçersiz girdi: {0}")]
    InvalidInput(String),

    #[error("{fallback}")]
    Structured {
        payload: Box<ErrorPayload>,
        fallback: String,
    },
}

impl PrizelError {
    pub fn structured(payload: ErrorPayload, fallback: impl Into<String>) -> Self {
        Self::Structured {
            payload: Box::new(payload),
            fallback: fallback.into(),
        }
    }

    pub fn to_payload(&self) -> ErrorPayload {
        match self {
            PrizelError::UnsupportedFormat { path } => {
                ErrorPayload::UnsupportedFormat { path: path.clone() }
            }
            PrizelError::EngineUnavailable { engine } => ErrorPayload::EngineUnavailable {
                engine: engine.clone(),
            },
            PrizelError::ConversionFailed { engine, detail } => ErrorPayload::ConversionFailed {
                engine: engine.clone(),
                detail: detail.clone(),
            },
            PrizelError::EmptyOutput { engine } => ErrorPayload::EmptyOutput {
                engine: engine.clone(),
            },
            PrizelError::TimedOut { engine, seconds } => ErrorPayload::TimedOut {
                engine: engine.clone(),
                seconds: *seconds,
            },
            PrizelError::FileAlreadyExists { path } => {
                ErrorPayload::FileAlreadyExists { path: path.clone() }
            }
            PrizelError::Cancelled => ErrorPayload::Cancelled,
            PrizelError::Io { path, source } => ErrorPayload::Io {
                path: path.clone(),
                detail: source.to_string(),
            },
            PrizelError::InvalidInput(detail) => ErrorPayload::InvalidInput {
                detail: detail.clone(),
            },
            PrizelError::Structured { payload, .. } => (**payload).clone(),
        }
    }
}

impl From<PrizelError> for ErrorPayload {
    fn from(err: PrizelError) -> Self {
        err.to_payload()
    }
}
