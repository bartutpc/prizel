use thiserror::Error;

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
}
