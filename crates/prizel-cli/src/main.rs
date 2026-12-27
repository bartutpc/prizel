use clap::{Parser, Subcommand, ValueEnum};
use prizel_core::config::{ConflictPolicy, VideoQuality, VideoResolution};
use prizel_core::converter::{
    convert_file, default_timeout, ConversionOptions, ConversionRequest,
};
use prizel_core::engines::EngineRegistry;
use prizel_core::format::{Format, FormatCategory};
use prizel_core::paths::{
    cleanup_stale_temp_dirs, expand_input_paths, resolve_effective_output_dir,
    MAX_FOLDER_SCAN_DEPTH, MAX_FOLDER_SCAN_FILES,
};
use std::path::PathBuf;
use std::process::ExitCode;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, ValueEnum)]
enum CliConflict {
    Rename,
    Overwrite,
    Skip,
}

impl From<CliConflict> for ConflictPolicy {
    fn from(value: CliConflict) -> Self {
        match value {
            CliConflict::Rename => ConflictPolicy::Rename,
            CliConflict::Overwrite => ConflictPolicy::Overwrite,
            CliConflict::Skip => ConflictPolicy::Skip,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum CliVideoQuality {
    Fast,
    Balanced,
    High,
}

impl From<CliVideoQuality> for VideoQuality {
    fn from(value: CliVideoQuality) -> Self {
        match value {
            CliVideoQuality::Fast => VideoQuality::Fast,
            CliVideoQuality::Balanced => VideoQuality::Balanced,
            CliVideoQuality::High => VideoQuality::High,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum CliVideoResolution {
    Original,
    #[value(name = "1080p")]
    P1080,
    #[value(name = "720p")]
    P720,
    #[value(name = "480p")]
    P480,
}

impl From<CliVideoResolution> for VideoResolution {
    fn from(value: CliVideoResolution) -> Self {
        match value {
            CliVideoResolution::Original => VideoResolution::Original,
            CliVideoResolution::P1080 => VideoResolution::P1080,
            CliVideoResolution::P720 => VideoResolution::P720,
            CliVideoResolution::P480 => VideoResolution::P480,
        }
    }
}

#[derive(Parser)]
#[command(name = "prizel", version, about = "Prizel — yerel, çevrimdışı dosya dönüştürücü")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Sistemdeki dönüştürme motorlarını listeler
    Engines,
    /// Desteklenen tüm dosya formatlarını kategorilere göre listeler
    Formats,
    /// Bir veya daha fazla dosyayı hedef formata dönüştürür
    Convert {
        /// Dönüştürülecek girdi dosyaları
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Hedef format (tüm 56 format için: prizel formats)
        #[arg(short, long)]
        to: Format,
        /// Çıktı klasörü (boş bırakılırsa kaynakla aynı klasör kullanılır)
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// JPG ve Görsel→PDF kalitesi (1-100)
        #[arg(short, long, default_value_t = 85)]
        quality: u8,
        /// PDF→Görsel çözünürlüğü (DPI)
        #[arg(short, long, default_value_t = 150)]
        dpi: u16,
        /// Kayıplı ses bit hızı (kbps)
        #[arg(long, default_value_t = 192)]
        audio_bitrate: u16,
        /// Video kodlama kalitesi
        #[arg(long, value_enum, default_value_t = CliVideoQuality::Balanced)]
        video_quality: CliVideoQuality,
        /// Maksimum video çözünürlüğü (sadece düşürme)
        #[arg(long, value_enum, default_value_t = CliVideoResolution::Original)]
        video_resolution: CliVideoResolution,
        /// Video çıktısında ses izini kaldırır
        #[arg(long, default_value_t = false)]
        mute_audio: bool,
        /// Dosya çakışma kuralı
        #[arg(long, value_enum, default_value_t = CliConflict::Rename)]
        conflict: CliConflict,
        /// Maksimum görsel genişliği (px, sadece küçültme)
        #[arg(long)]
        max_width: Option<u32>,
        /// Maksimum görsel yüksekliği (px, sadece küçültme)
        #[arg(long)]
        max_height: Option<u32>,
        /// Metadata bilgilerini (EXIF/GPS/etiket) temizler
        #[arg(long, default_value_t = false)]
        strip_metadata: bool,
        /// Klasör çıktılarında alt klasör yapısını koruma (tüm dosyaları doğrudan çıktı klasörüne yaz)
        #[arg(long, default_value_t = false)]
        flat: bool,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    cleanup_stale_temp_dirs();
    let cli = Cli::parse();
    let engines = EngineRegistry::detect_all();

    match cli.command {
        Commands::Engines => {
            for engine in engines.list() {
                let status = if engine.available { "aktif" } else { "bulunamadı" };
                let ver = engine.version.as_deref().unwrap_or("-");
                println!("{:<15} [{:<10}] {}", engine.name, status, ver);
            }
            ExitCode::SUCCESS
        }
        Commands::Formats => {
            let categories = [
                (FormatCategory::Document, "Belgeler"),
                (FormatCategory::Spreadsheet, "Tablolar"),
                (FormatCategory::Presentation, "Sunumlar"),
                (FormatCategory::Image, "Görseller"),
                (FormatCategory::Video, "Video"),
                (FormatCategory::Audio, "Ses"),
                (FormatCategory::Data, "Veri"),
                (FormatCategory::Subtitle, "Altyazı"),
                (FormatCategory::Archive, "Arşiv"),
            ];
            for (category, label) in categories {
                let exts: Vec<&str> = Format::ALL
                    .iter()
                    .copied()
                    .filter(|f| f.category() == category)
                    .map(Format::extension)
                    .collect();
                println!("{:<12} ({:>2}): {}", label, exts.len(), exts.join(", "));
            }
            println!("Toplam: {} format", Format::ALL.len());
            ExitCode::SUCCESS
        }
        Commands::Convert {
            files,
            to,
            out,
            quality,
            dpi,
            audio_bitrate,
            video_quality,
            video_resolution,
            mute_audio,
            conflict,
            max_width,
            max_height,
            strip_metadata,
            flat,
        } => {
            let preserve_folder_structure = !flat;
            let options = ConversionOptions {
                jpeg_quality: quality,
                pdf_render_dpi: dpi,
                conflict_policy: conflict.into(),
                audio_bitrate_kbps: audio_bitrate,
                video_quality: video_quality.into(),
                video_resolution: video_resolution.into(),
                mute_audio,
                preserve_folder_structure,
                image_max_width: max_width,
                image_max_height: max_height,
                strip_metadata,
                ..ConversionOptions::default()
            };
            let expanded = expand_input_paths(&files);
            if expanded.truncated {
                eprintln!(
                    "UYARI: Klasör taraması {MAX_FOLDER_SCAN_FILES} dosya sınırına ulaştı; kalan dosyalar atlandı."
                );
            }
            if expanded.depth_limited {
                eprintln!(
                    "UYARI: Maksimum klasör derinliği ({MAX_FOLDER_SCAN_DEPTH}) aşıldı; daha derin alt klasörler atlandı."
                );
            }
            let mut failed = false;
            for item in expanded.files {
                let effective_out = resolve_effective_output_dir(
                    out.as_deref(),
                    item.relative_dir.as_deref(),
                    preserve_folder_structure,
                );
                let file = item.path;
                let req = ConversionRequest {
                    input_path: file.clone(),
                    target_format: to,
                    output_dir: effective_out,
                    options: options.clone(),
                };
                match convert_file(&req, &engines, default_timeout(), CancellationToken::new()).await {
                    Ok(res) => {
                        if res.output_count > 1 {
                            println!(
                                "TAMAM: {} -> {} ({} dosya, {}, {} ms, {} byte)",
                                file.display(),
                                res.output_path.display(),
                                res.output_count,
                                res.engine_name,
                                res.duration_ms,
                                res.output_size_bytes
                            );
                        } else {
                            println!(
                                "TAMAM: {} -> {} ({}, {} ms, {} byte)",
                                file.display(),
                                res.output_path.display(),
                                res.engine_name,
                                res.duration_ms,
                                res.output_size_bytes
                            );
                        }
                    }
                    Err(err) => {
                        eprintln!("HATA: {} — {}", file.display(), err);
                        failed = true;
                    }
                }
            }
            if failed {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
    }
}
