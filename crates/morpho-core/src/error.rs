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
    QueueEmpty,
    QueueAlreadyRunning,
    RevealFailed { detail: String },
}

#[derive(Debug, Error)]
pub enum MorphoError {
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

impl MorphoError {
    pub fn structured(payload: ErrorPayload, fallback: impl Into<String>) -> Self {
        Self::Structured {
            payload: Box::new(payload),
            fallback: fallback.into(),
        }
    }

    pub fn to_payload(&self) -> ErrorPayload {
        match self {
            MorphoError::UnsupportedFormat { path } => {
                ErrorPayload::UnsupportedFormat { path: path.clone() }
            }
            MorphoError::EngineUnavailable { engine } => ErrorPayload::EngineUnavailable {
                engine: engine.clone(),
            },
            MorphoError::ConversionFailed { engine, detail } => ErrorPayload::ConversionFailed {
                engine: engine.clone(),
                detail: detail.clone(),
            },
            MorphoError::EmptyOutput { engine } => ErrorPayload::EmptyOutput {
                engine: engine.clone(),
            },
            MorphoError::TimedOut { engine, seconds } => ErrorPayload::TimedOut {
                engine: engine.clone(),
                seconds: *seconds,
            },
            MorphoError::FileAlreadyExists { path } => {
                ErrorPayload::FileAlreadyExists { path: path.clone() }
            }
            MorphoError::Cancelled => ErrorPayload::Cancelled,
            MorphoError::Io { path, source } => ErrorPayload::Io {
                path: path.clone(),
                detail: source.to_string(),
            },
            MorphoError::InvalidInput(detail) => ErrorPayload::InvalidInput {
                detail: detail.clone(),
            },
            MorphoError::Structured { payload, .. } => (**payload).clone(),
        }
    }
}

impl From<MorphoError> for ErrorPayload {
    fn from(err: MorphoError) -> Self {
        err.to_payload()
    }
}
