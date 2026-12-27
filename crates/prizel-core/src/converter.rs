use crate::archive_conv::convert_archive_sync;
#[cfg(feature = "external-tools")]
use crate::archive_conv::pack_directory_to_archive_sync;
use crate::branding::DEFAULT_TIMEOUT_SECS;
use crate::config::{AppConfig, ConflictPolicy, MultiPagePdfMode, VideoQuality, VideoResolution};
use crate::data_conv::convert_data_sync;
use crate::engines::{EngineId, EngineRegistry};
use crate::error::{ErrorPayload, PrizelError};
use crate::format::{clean_file_stem, detect_from_path, Format, FormatCategory};
use crate::image_conv::{convert_image_sync, ImageProcessOptions};
use crate::paths::{move_file_cross_fs, resolve_output_path_protected, TempJobDir};
#[cfg(feature = "external-tools")]
use crate::paths::{resolve_output_dir_path, resolve_output_path};
use crate::subtitle_conv::convert_subtitle_sync;
use pulldown_cmark::{html as md_html, Options as MdOptions, Parser as MdParser};
use scraper::{Html, Node};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

pub type ProgressCallback = Arc<dyn Fn(u8) + Send + Sync>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ConversionOptions {
    pub jpeg_quality: u8,
    pub pdf_render_dpi: u16,
    pub conflict_policy: ConflictPolicy,
    pub multi_page_pdf_mode: MultiPagePdfMode,
    pub audio_bitrate_kbps: u16,
    pub video_quality: VideoQuality,
    pub video_resolution: VideoResolution,
    pub mute_audio: bool,
    pub preserve_folder_structure: bool,
    pub image_max_width: Option<u32>,
    pub image_max_height: Option<u32>,
    pub strip_metadata: bool,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self::from(&AppConfig::default())
    }
}

impl From<&AppConfig> for ConversionOptions {
    fn from(cfg: &AppConfig) -> Self {
        Self {
            jpeg_quality: cfg.jpeg_quality,
            pdf_render_dpi: cfg.pdf_render_dpi,
            conflict_policy: cfg.conflict_policy,
            multi_page_pdf_mode: cfg.multi_page_pdf_mode,
            audio_bitrate_kbps: cfg.audio_bitrate_kbps,
            video_quality: cfg.video_quality,
            video_resolution: cfg.video_resolution,
            mute_audio: cfg.mute_audio,
            preserve_folder_structure: cfg.preserve_folder_structure,
            image_max_width: cfg.image_max_width,
            image_max_height: cfg.image_max_height,
            strip_metadata: cfg.strip_metadata,
        }
    }
}

impl ConversionOptions {
    pub fn sanitized(mut self) -> Self {
        self.jpeg_quality = self.jpeg_quality.clamp(1, 100);
        self.pdf_render_dpi = self.pdf_render_dpi.clamp(72, 600);
        self.audio_bitrate_kbps = self.audio_bitrate_kbps.clamp(64, 320);
        self.image_max_width = self
            .image_max_width
            .filter(|&v| v > 0)
            .map(|v| v.clamp(16, 16384));
        self.image_max_height = self
            .image_max_height
            .filter(|&v| v > 0)
            .map(|v| v.clamp(16, 16384));
        self
    }

    pub fn image_process_options(&self) -> ImageProcessOptions {
        ImageProcessOptions {
            jpeg_quality: self.jpeg_quality,
            max_width: self.image_max_width,
            max_height: self.image_max_height,
            strip_metadata: self.strip_metadata,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetOption {
    pub format: Format,
    pub label: String,
    pub engine: EngineId,
    pub engine_name: String,
    pub available: bool,
    pub unavailable_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectedFile {
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub category: Option<FormatCategory>,
    pub format: Option<Format>,
    pub format_label: Option<String>,
    pub targets: Vec<TargetOption>,
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_payload: Option<ErrorPayload>,
}

#[derive(Debug, Clone)]
pub struct ConversionRequest {
    pub input_path: PathBuf,
    pub target_format: Format,
    pub output_dir: Option<PathBuf>,
    pub options: ConversionOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionResult {
    /// For single-file outputs, the produced file path.
    /// For multi-page PDF subfolder outputs, the created subfolder path.
    pub output_path: PathBuf,
    pub output_files: Vec<PathBuf>,
    pub output_count: usize,
    pub engine: EngineId,
    pub engine_name: String,
    pub duration_ms: u64,
    pub output_size_bytes: u64,
}

pub fn default_timeout() -> Duration {
    Duration::from_secs(DEFAULT_TIMEOUT_SECS)
}

pub fn inspect_file(path: &Path, engines: &EngineRegistry) -> InspectedFile {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    let size_bytes = fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    match detect_from_path(path) {
        Ok(format) => InspectedFile {
            path: path.to_path_buf(),
            file_name,
            size_bytes,
            category: Some(format.category()),
            format: Some(format),
            format_label: Some(format.label().to_string()),
            targets: targets_for(format, engines),
            error: None,
            error_payload: None,
        },
        Err(err) => {
            let payload = err.to_payload();
            InspectedFile {
                path: path.to_path_buf(),
                file_name,
                size_bytes,
                category: None,
                format: None,
                format_label: None,
                targets: Vec::new(),
                error: Some(err.to_string()),
                error_payload: Some(payload),
            }
        }
    }
}

/// Returns supported target formats for a given source format.
/// Note: PDF -> DOCX is intentionally omitted (deferred until a high-fidelity engine is chosen).
pub fn targets_for(source: Format, engines: &EngineRegistry) -> Vec<TargetOption> {
    let specs: Vec<(Format, EngineId)> = if source.is_native_raster_image() {
        let mut out: Vec<(Format, EngineId)> = Format::NATIVE_IMAGE_FORMATS
            .iter()
            .copied()
            .filter(|&f| f != source)
            .map(|f| (f, EngineId::NativeRust))
            .collect();
        out.push((Format::Pdf, EngineId::NativeRust));
        out.push((Format::Avif, EngineId::AvifEnc));
        if source.supports_same_format_processing() {
            out.push((source, EngineId::NativeRust));
        }
        out
    } else if source == Format::Svg {
        vec![
            (Format::Png, EngineId::RsvgConvert),
            (Format::Jpg, EngineId::RsvgConvert),
            (Format::Webp, EngineId::RsvgConvert),
            (Format::Pdf, EngineId::RsvgConvert),
        ]
    } else if source == Format::Heic {
        vec![
            (Format::Jpg, EngineId::HeifConvert),
            (Format::Png, EngineId::HeifConvert),
            (Format::Webp, EngineId::HeifConvert),
            (Format::Bmp, EngineId::HeifConvert),
            (Format::Tiff, EngineId::HeifConvert),
            (Format::Ico, EngineId::HeifConvert),
            (Format::Pdf, EngineId::HeifConvert),
        ]
    } else if source == Format::Avif {
        vec![
            (Format::Png, EngineId::AvifDec),
            (Format::Jpg, EngineId::AvifDec),
            (Format::Webp, EngineId::AvifDec),
            (Format::Bmp, EngineId::AvifDec),
            (Format::Tiff, EngineId::AvifDec),
            (Format::Ico, EngineId::AvifDec),
            (Format::Pdf, EngineId::AvifDec),
        ]
    } else if source == Format::Gif {
        vec![
            (Format::Mp4, EngineId::Ffmpeg),
            (Format::Webm, EngineId::Ffmpeg),
            (Format::Mkv, EngineId::Ffmpeg),
            (Format::Mov, EngineId::Ffmpeg),
        ]
    } else if source.is_video() {
        let mut out: Vec<(Format, EngineId)> = Format::VIDEO_FORMATS
            .iter()
            .copied()
            .filter(|&f| f != source)
            .map(|f| (f, EngineId::Ffmpeg))
            .collect();
        if source.supports_same_format_processing() {
            out.push((source, EngineId::Ffmpeg));
        }
        out.push((Format::Gif, EngineId::Ffmpeg));
        for &audio_fmt in Format::AUDIO_FORMATS {
            out.push((audio_fmt, EngineId::Ffmpeg));
        }
        out
    } else if source.is_audio() {
        Format::AUDIO_FORMATS
            .iter()
            .copied()
            .filter(|&f| f != source)
            .map(|f| (f, EngineId::Ffmpeg))
            .collect()
    } else if source.is_data() {
        let mut out: Vec<(Format, EngineId)> = Format::DATA_FORMATS
            .iter()
            .copied()
            .filter(|&f| f != source)
            .map(|f| (f, EngineId::NativeRust))
            .collect();
        if source == Format::Csv {
            out.push((Format::Xlsx, EngineId::LibreOffice));
            out.push((Format::Ods, EngineId::LibreOffice));
            out.push((Format::Pdf, EngineId::LibreOffice));
        }
        out
    } else if source.is_subtitle() {
        match source {
            Format::Srt => vec![
                (Format::Vtt, EngineId::NativeRust),
                (Format::Ass, EngineId::Ffmpeg),
            ],
            Format::Vtt => vec![
                (Format::Srt, EngineId::NativeRust),
                (Format::Ass, EngineId::Ffmpeg),
            ],
            Format::Ass => vec![
                (Format::Srt, EngineId::Ffmpeg),
                (Format::Vtt, EngineId::Ffmpeg),
            ],
            _ => Vec::new(),
        }
    } else if source.is_archive() {
        if source == Format::Rar {
            Format::NATIVE_ARCHIVE_FORMATS
                .iter()
                .copied()
                .map(|f| (f, EngineId::Unrar))
                .collect()
        } else {
            Format::NATIVE_ARCHIVE_FORMATS
                .iter()
                .copied()
                .filter(|&f| f != source)
                .map(|f| (f, EngineId::NativeRust))
                .collect()
        }
    } else {
        match source {
            Format::Docx => vec![
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Odt, EngineId::LibreOffice),
                (Format::Rtf, EngineId::LibreOffice),
                (Format::Markdown, EngineId::Pandoc),
                (Format::Html, EngineId::Pandoc),
                (Format::Txt, EngineId::Pandoc),
                (Format::Epub, EngineId::Pandoc),
            ],
            Format::Odt => vec![
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Docx, EngineId::LibreOffice),
                (Format::Rtf, EngineId::LibreOffice),
                (Format::Markdown, EngineId::Pandoc),
                (Format::Html, EngineId::Pandoc),
                (Format::Txt, EngineId::Pandoc),
                (Format::Epub, EngineId::Pandoc),
            ],
            Format::Doc => vec![
                (Format::Docx, EngineId::LibreOffice),
                (Format::Odt, EngineId::LibreOffice),
                (Format::Rtf, EngineId::LibreOffice),
                (Format::Pdf, EngineId::LibreOffice),
            ],
            Format::Rtf => vec![
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Docx, EngineId::LibreOffice),
                (Format::Odt, EngineId::LibreOffice),
                (Format::Markdown, EngineId::Pandoc),
                (Format::Html, EngineId::Pandoc),
                (Format::Txt, EngineId::Pandoc),
            ],
            Format::Markdown => vec![
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Docx, EngineId::Pandoc),
                (Format::Odt, EngineId::Pandoc),
                (Format::Rtf, EngineId::Pandoc),
                (Format::Html, EngineId::NativeRust),
                (Format::Txt, EngineId::NativeRust),
                (Format::Epub, EngineId::Pandoc),
            ],
            Format::Html => vec![
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Docx, EngineId::Pandoc),
                (Format::Markdown, EngineId::Pandoc),
                (Format::Odt, EngineId::Pandoc),
                (Format::Rtf, EngineId::Pandoc),
                (Format::Txt, EngineId::NativeRust),
                (Format::Epub, EngineId::Pandoc),
            ],
            Format::Txt => vec![
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Docx, EngineId::LibreOffice),
            ],
            Format::Epub => {
                // EPUB -> PDF chains Pandoc (HTML5) -> LibreOffice (PDF).
                // Report Pandoc if missing; otherwise route under LibreOffice so queue caps concurrency at 2.
                let pdf_engine = if !engines.is_available(EngineId::Pandoc) {
                    EngineId::Pandoc
                } else {
                    EngineId::LibreOffice
                };
                vec![
                    (Format::Pdf, pdf_engine),
                    (Format::Docx, EngineId::Pandoc),
                    (Format::Odt, EngineId::Pandoc),
                    (Format::Markdown, EngineId::Pandoc),
                    (Format::Html, EngineId::Pandoc),
                    (Format::Txt, EngineId::Pandoc),
                ]
            }
            Format::Xlsx => vec![
                (Format::Ods, EngineId::LibreOffice),
                (Format::Csv, EngineId::LibreOffice),
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Html, EngineId::LibreOffice),
            ],
            Format::Ods => vec![
                (Format::Xlsx, EngineId::LibreOffice),
                (Format::Csv, EngineId::LibreOffice),
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Html, EngineId::LibreOffice),
            ],
            Format::Xls => vec![
                (Format::Xlsx, EngineId::LibreOffice),
                (Format::Ods, EngineId::LibreOffice),
                (Format::Csv, EngineId::LibreOffice),
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Html, EngineId::LibreOffice),
            ],
            Format::Pptx => vec![
                (Format::Odp, EngineId::LibreOffice),
                (Format::Pdf, EngineId::LibreOffice),
            ],
            Format::Odp => vec![
                (Format::Pptx, EngineId::LibreOffice),
                (Format::Pdf, EngineId::LibreOffice),
            ],
            Format::Ppt => vec![
                (Format::Pptx, EngineId::LibreOffice),
                (Format::Odp, EngineId::LibreOffice),
                (Format::Pdf, EngineId::LibreOffice),
            ],
            Format::Pdf => {
                let txt_engine = if engines.is_available(EngineId::PdfToText) {
                    EngineId::PdfToText
                } else {
                    EngineId::NativeRust
                };
                vec![
                    (Format::Png, EngineId::PdfToPpm),
                    (Format::Jpg, EngineId::PdfToPpm),
                    (Format::Txt, txt_engine),
                ]
            }
            _ => Vec::new(),
        }
    };

    specs
        .into_iter()
        .map(|(format, engine)| {
            let available = engines.is_available(engine);
            let unavailable_reason = if available {
                None
            } else {
                Some(format!("{} gerekli", engine.display_name()))
            };
            TargetOption {
                format,
                label: format.label().to_string(),
                engine,
                engine_name: engine.display_name().to_string(),
                available,
                unavailable_reason,
            }
        })
        .collect()
}

pub fn resolve_route(
    source: Format,
    target: Format,
    engines: &EngineRegistry,
) -> Result<TargetOption, PrizelError> {
    if source == target && !source.supports_same_format_processing() {
        return Err(PrizelError::structured(
            ErrorPayload::SameSourceAndTarget {
                format: source.label().to_string(),
            },
            format!("Kaynak ve hedef format aynı olamaz ({})", source.label()),
        ));
    }

    let opt = targets_for(source, engines)
        .into_iter()
        .find(|t| t.format == target)
        .ok_or_else(|| {
            PrizelError::structured(
                ErrorPayload::UnsupportedConversion {
                    source: source.label().to_string(),
                    target: target.label().to_string(),
                },
                format!(
                    "{} → {} dönüşümü bu sürümde desteklenmiyor",
                    source.label(),
                    target.label()
                ),
            )
        })?;

    if !opt.available {
        return Err(PrizelError::EngineUnavailable {
            engine: opt.engine_name,
        });
    }

    Ok(opt)
}

pub async fn convert_file(
    req: &ConversionRequest,
    engines: &EngineRegistry,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<ConversionResult, PrizelError> {
    convert_file_with_hooks(req, engines, timeout, cancel, None, None).await
}

pub async fn convert_file_with_commit_lock(
    req: &ConversionRequest,
    engines: &EngineRegistry,
    timeout: Duration,
    cancel: CancellationToken,
    commit_lock: Option<Arc<Mutex<()>>>,
) -> Result<ConversionResult, PrizelError> {
    convert_file_with_hooks(req, engines, timeout, cancel, commit_lock, None).await
}

pub async fn convert_file_with_hooks(
    req: &ConversionRequest,
    engines: &EngineRegistry,
    #[cfg_attr(not(feature = "external-tools"), allow(unused_variables))] timeout: Duration,
    cancel: CancellationToken,
    commit_lock: Option<Arc<Mutex<()>>>,
    #[cfg_attr(not(feature = "external-tools"), allow(unused_variables))]
    on_progress: Option<ProgressCallback>,
) -> Result<ConversionResult, PrizelError> {
    if cancel.is_cancelled() {
        return Err(PrizelError::Cancelled);
    }

    let started = Instant::now();
    let options = req.options.clone().sanitized();
    let source = detect_from_path(&req.input_path)?;
    let route = resolve_route(source, req.target_format, engines)?;
    let stem = clean_file_stem(&req.input_path);

    let target_dir = match &req.output_dir {
        Some(dir) => dir.clone(),
        None => req
            .input_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from(".")),
    };

    let is_pdf_to_images =
        source == Format::Pdf && matches!(req.target_format, Format::Png | Format::Jpg);

    // Pre-check conflict for single-file outputs so Skip avoids wasting conversion work.
    if !is_pdf_to_images && options.conflict_policy == ConflictPolicy::Skip {
        let _ = resolve_output_path_protected(
            &target_dir,
            &stem,
            req.target_format.extension(),
            ConflictPolicy::Skip,
            &req.input_path,
        )?;
    }

    let temp = TempJobDir::new()?;

    // Multi-page PDF -> PNG/JPG special branch
    #[cfg(feature = "external-tools")]
    if is_pdf_to_images && route.engine == EngineId::PdfToPpm {
        let bin = engines
            .path_of(EngineId::PdfToPpm)
            .ok_or_else(|| PrizelError::EngineUnavailable {
                engine: EngineId::PdfToPpm.display_name().to_string(),
            })?;
        let rendered = run_pdftoppm(
            bin,
            &req.input_path,
            temp.out_dir(),
            req.target_format,
            options.pdf_render_dpi,
            options.jpeg_quality,
            timeout,
            cancel.clone(),
        )
        .await?;

        if cancel.is_cancelled() {
            return Err(PrizelError::Cancelled);
        }

        if rendered.is_empty() {
            return Err(PrizelError::EmptyOutput {
                engine: route.engine_name,
            });
        }

        let ext = req.target_format.extension();
        let (output_path, output_files, total_size) = {
            let _guard = commit_lock
                .as_ref()
                .map(|m| m.lock().unwrap_or_else(|e| e.into_inner()));
            let mut total_size = 0u64;
            let mut output_files = Vec::with_capacity(rendered.len());

            let output_path = if rendered.len() == 1 {
                let src = &rendered[0];
                let sz = non_empty_file_size(src, &route.engine_name)?;
                let dst = resolve_output_path(&target_dir, &stem, ext, options.conflict_policy)?;
                move_file_cross_fs(src, &dst).map_err(|source| PrizelError::Io {
                    path: dst.display().to_string(),
                    source,
                })?;
                total_size += sz;
                output_files.push(dst.clone());
                dst
            } else {
                let width = rendered.len().to_string().len().max(2);
                match options.multi_page_pdf_mode {
                    MultiPagePdfMode::Subfolder => {
                        let subfolder = resolve_output_dir_path(
                            &target_dir,
                            &format!("{stem}_pages"),
                            options.conflict_policy,
                        )?;
                        fs::create_dir_all(&subfolder).map_err(|source| PrizelError::Io {
                            path: subfolder.display().to_string(),
                            source,
                        })?;

                        for (idx, src) in rendered.iter().enumerate() {
                            let sz = non_empty_file_size(src, &route.engine_name)?;
                            let page_name = format!("page_{:0width$}.{ext}", idx + 1);
                            let dst = subfolder.join(page_name);
                            move_file_cross_fs(src, &dst).map_err(|source| PrizelError::Io {
                                path: dst.display().to_string(),
                                source,
                            })?;
                            total_size += sz;
                            output_files.push(dst);
                        }
                        subfolder
                    }
                    MultiPagePdfMode::Flat => {
                        for (idx, src) in rendered.iter().enumerate() {
                            let sz = non_empty_file_size(src, &route.engine_name)?;
                            let page_stem = format!("{stem}_page_{:0width$}", idx + 1);
                            let dst = resolve_output_path(
                                &target_dir,
                                &page_stem,
                                ext,
                                options.conflict_policy,
                            )?;
                            move_file_cross_fs(src, &dst).map_err(|source| PrizelError::Io {
                                path: dst.display().to_string(),
                                source,
                            })?;
                            total_size += sz;
                            output_files.push(dst);
                        }
                        output_files[0].clone()
                    }
                }
            };

            (output_path, output_files, total_size)
        };

        return Ok(ConversionResult {
            output_count: output_files.len(),
            output_path,
            output_files,
            engine: route.engine,
            engine_name: route.engine_name,
            duration_ms: started.elapsed().as_millis() as u64,
            output_size_bytes: total_size,
        });
    }

    let staged_out = match (source, req.target_format, route.engine) {
        (src, dst, EngineId::NativeRust) if src.is_native_raster_image() => {
            let input = req.input_path.clone();
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            let out_for_task = out_path.clone();
            let img_opts = options.image_process_options();
            tokio::task::spawn_blocking(move || {
                convert_image_sync(&input, dst, &out_for_task, img_opts)
            })
            .await
            .map_err(|err| PrizelError::ConversionFailed {
                engine: EngineId::NativeRust.display_name().to_string(),
                detail: format!("Görsel dönüştürme görevi çöktü: {err}"),
            })??;
            out_path
        }
        (src, dst, EngineId::NativeRust) if src.is_data() => {
            let input = req.input_path.clone();
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            let out_for_task = out_path.clone();
            tokio::task::spawn_blocking(move || {
                convert_data_sync(&input, src, dst, &out_for_task)
            })
            .await
            .map_err(|err| PrizelError::ConversionFailed {
                engine: EngineId::NativeRust.display_name().to_string(),
                detail: format!("Veri dönüştürme görevi çöktü: {err}"),
            })??;
            out_path
        }
        (src, dst, EngineId::NativeRust) if src.is_subtitle() => {
            let input = req.input_path.clone();
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            let out_for_task = out_path.clone();
            tokio::task::spawn_blocking(move || {
                convert_subtitle_sync(&input, src, dst, &out_for_task)
            })
            .await
            .map_err(|err| PrizelError::ConversionFailed {
                engine: EngineId::NativeRust.display_name().to_string(),
                detail: format!("Altyazı dönüştürme görevi çöktü: {err}"),
            })??;
            out_path
        }
        (src, dst, EngineId::NativeRust) if src.is_archive() => {
            let input = req.input_path.clone();
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            let out_for_task = out_path.clone();
            tokio::task::spawn_blocking(move || {
                convert_archive_sync(&input, src, dst, &out_for_task)
            })
            .await
            .map_err(|err| PrizelError::ConversionFailed {
                engine: EngineId::NativeRust.display_name().to_string(),
                detail: format!("Arşiv dönüştürme görevi çöktü: {err}"),
            })??;
            out_path
        }
        (Format::Markdown, Format::Html, EngineId::NativeRust) => {
            let md = read_utf8_lossy(&req.input_path)?;
            let html = wrap_utf8_html(&stem, &markdown_to_html_fragment(&md));
            write_staged_text(&temp, &stem, "html", &html)?
        }
        (Format::Markdown, Format::Txt, EngineId::NativeRust) => {
            let md = read_utf8_lossy(&req.input_path)?;
            let txt = markdown_to_plain_text(&md);
            write_staged_text(&temp, &stem, "txt", &txt)?
        }
        (Format::Html, Format::Txt, EngineId::NativeRust) => {
            let html = read_utf8_lossy(&req.input_path)?;
            let txt = html_to_plain_text(&html);
            write_staged_text(&temp, &stem, "txt", &txt)?
        }
        (Format::Pdf, Format::Txt, EngineId::NativeRust) => {
            let input = req.input_path.clone();
            let text = tokio::task::spawn_blocking(move || pdf_extract::extract_text(&input))
                .await
                .map_err(|err| PrizelError::ConversionFailed {
                    engine: EngineId::NativeRust.display_name().to_string(),
                    detail: format!("PDF metin çıkarma görevi çöktü: {err}"),
                })?
                .map_err(|err| PrizelError::ConversionFailed {
                    engine: EngineId::NativeRust.display_name().to_string(),
                    detail: err.to_string(),
                })?;
            if cancel.is_cancelled() {
                return Err(PrizelError::Cancelled);
            }
            write_staged_text(&temp, &stem, "txt", &text)?
        }
        #[cfg(feature = "external-tools")]
        (Format::Epub, Format::Pdf, EngineId::LibreOffice) => {
            let pandoc_bin = engines
                .path_of(EngineId::Pandoc)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::Pandoc.display_name().to_string(),
                })?;
            let lo_bin = engines
                .path_of(EngineId::LibreOffice)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::LibreOffice.display_name().to_string(),
                })?;
            let mid_html = temp.in_dir().join(format!("{stem}.html"));
            run_pandoc(
                pandoc_bin,
                &req.input_path,
                Format::Epub,
                Format::Html,
                &mid_html,
                &stem,
                timeout,
                cancel.clone(),
            )
            .await?;
            convert_with_libreoffice(
                lo_bin,
                &temp,
                &mid_html,
                &stem,
                Format::Html,
                Format::Pdf,
                timeout,
                cancel.clone(),
            )
            .await?
        }
        #[cfg(feature = "external-tools")]
        (src, dst, EngineId::LibreOffice) => {
            let bin = engines
                .path_of(EngineId::LibreOffice)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::LibreOffice.display_name().to_string(),
                })?;
            convert_with_libreoffice(
                bin,
                &temp,
                &req.input_path,
                &stem,
                src,
                dst,
                timeout,
                cancel.clone(),
            )
            .await?
        }
        #[cfg(feature = "external-tools")]
        (src, dst, EngineId::Pandoc) => {
            let bin = engines
                .path_of(EngineId::Pandoc)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::Pandoc.display_name().to_string(),
                })?;
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            run_pandoc(
                bin,
                &req.input_path,
                src,
                dst,
                &out_path,
                &stem,
                timeout,
                cancel.clone(),
            )
            .await?;
            out_path
        }
        #[cfg(feature = "external-tools")]
        (Format::Svg, dst, EngineId::RsvgConvert) => {
            let bin = engines
                .path_of(EngineId::RsvgConvert)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::RsvgConvert.display_name().to_string(),
                })?;
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            run_rsvg_convert(
                bin,
                &temp,
                &req.input_path,
                &out_path,
                dst,
                options.pdf_render_dpi,
                options.image_process_options(),
                timeout,
                cancel.clone(),
            )
            .await?;
            out_path
        }
        #[cfg(feature = "external-tools")]
        (Format::Heic, dst, EngineId::HeifConvert) => {
            let bin = engines
                .path_of(EngineId::HeifConvert)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::HeifConvert.display_name().to_string(),
                })?;
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            run_heif_convert(
                bin,
                &temp,
                &req.input_path,
                &out_path,
                dst,
                options.image_process_options(),
                timeout,
                cancel.clone(),
            )
            .await?;
            out_path
        }
        #[cfg(feature = "external-tools")]
        (Format::Avif, dst, EngineId::AvifDec) => {
            let bin = engines
                .path_of(EngineId::AvifDec)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::AvifDec.display_name().to_string(),
                })?;
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            run_avifdec(
                bin,
                &temp,
                &req.input_path,
                &out_path,
                dst,
                options.image_process_options(),
                timeout,
                cancel.clone(),
            )
            .await?;
            out_path
        }
        #[cfg(feature = "external-tools")]
        (_, Format::Avif, EngineId::AvifEnc) => {
            let bin = engines
                .path_of(EngineId::AvifEnc)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::AvifEnc.display_name().to_string(),
                })?;
            let out_path = temp.out_dir().join(format!("{stem}.avif"));
            run_avifenc(
                bin,
                &temp,
                &req.input_path,
                &out_path,
                options.image_process_options(),
                timeout,
                cancel.clone(),
            )
            .await?;
            out_path
        }
        #[cfg(feature = "external-tools")]
        (Format::Rar, dst, EngineId::Unrar) => {
            let bin = engines
                .path_of(EngineId::Unrar)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::Unrar.display_name().to_string(),
                })?;
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            run_unrar(bin, &temp, &req.input_path, &out_path, dst, timeout, cancel.clone()).await?;
            out_path
        }
        #[cfg(feature = "external-tools")]
        (Format::Pdf, Format::Txt, EngineId::PdfToText) => {
            let bin = engines
                .path_of(EngineId::PdfToText)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::PdfToText.display_name().to_string(),
                })?;
            let out_path = temp.out_dir().join(format!("{stem}.txt"));
            run_pdftotext(bin, &req.input_path, &out_path, timeout, cancel.clone()).await?;
            out_path
        }
        #[cfg(feature = "external-tools")]
        (src, dst, EngineId::Ffmpeg) => {
            let ffmpeg_bin = engines
                .path_of(EngineId::Ffmpeg)
                .ok_or_else(|| PrizelError::EngineUnavailable {
                    engine: EngineId::Ffmpeg.display_name().to_string(),
                })?;
            let ffprobe_bin = engines.path_of(EngineId::Ffprobe).map(PathBuf::as_path);
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            let effective_timeout = if src.is_video() || dst.is_video() {
                timeout.max(Duration::from_secs(600))
            } else {
                timeout
            };
            run_ffmpeg(
                ffmpeg_bin,
                ffprobe_bin,
                &req.input_path,
                &out_path,
                dst,
                &options,
                effective_timeout,
                cancel.clone(),
                on_progress,
            )
            .await?;
            out_path
        }
        #[cfg(not(feature = "external-tools"))]
        (_, _, engine) => {
            return Err(PrizelError::EngineUnavailable {
                engine: engine.display_name().to_string(),
            });
        }
        #[cfg(feature = "external-tools")]
        _ => {
            return Err(PrizelError::InvalidInput(format!(
                "{} → {} dönüşüm rotası yapılandırılmamış",
                source.label(),
                req.target_format.label()
            )));
        }
    };

    if cancel.is_cancelled() {
        return Err(PrizelError::Cancelled);
    }

    let size = non_empty_file_size(&staged_out, &route.engine_name)?;
    let final_path = {
        let _guard = commit_lock
            .as_ref()
            .map(|m| m.lock().unwrap_or_else(|e| e.into_inner()));
        let dst = resolve_output_path_protected(
            &target_dir,
            &stem,
            req.target_format.extension(),
            options.conflict_policy,
            &req.input_path,
        )?;
        move_file_cross_fs(&staged_out, &dst).map_err(|source| PrizelError::Io {
            path: dst.display().to_string(),
            source,
        })?;
        dst
    };

    Ok(ConversionResult {
        output_count: 1,
        output_files: vec![final_path.clone()],
        output_path: final_path,
        engine: route.engine,
        engine_name: route.engine_name,
        duration_ms: started.elapsed().as_millis() as u64,
        output_size_bytes: size,
    })
}

fn non_empty_file_size(path: &Path, engine_name: &str) -> Result<u64, PrizelError> {
    let size = fs::metadata(path)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .unwrap_or(0);
    if size == 0 {
        return Err(PrizelError::EmptyOutput {
            engine: engine_name.to_string(),
        });
    }
    Ok(size)
}

fn read_utf8_lossy(path: &Path) -> Result<String, PrizelError> {
    let bytes = fs::read(path).map_err(|source| PrizelError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn write_staged_text(
    temp: &TempJobDir,
    stem: &str,
    ext: &str,
    content: &str,
) -> Result<PathBuf, PrizelError> {
    let out_path = temp.out_dir().join(format!("{stem}.{ext}"));
    fs::write(&out_path, content.as_bytes()).map_err(|source| PrizelError::Io {
        path: out_path.display().to_string(),
        source,
    })?;
    Ok(out_path)
}

pub fn markdown_to_html_fragment(markdown: &str) -> String {
    let options = MdOptions::ENABLE_TABLES
        | MdOptions::ENABLE_STRIKETHROUGH
        | MdOptions::ENABLE_TASKLISTS
        | MdOptions::ENABLE_HEADING_ATTRIBUTES;
    let parser = MdParser::new_ext(markdown, options);
    let mut out = String::new();
    md_html::push_html(&mut out, parser);
    out
}

pub fn wrap_utf8_html(title: &str, body_html: &str) -> String {
    let escaped_title = escape_html(title);
    format!(
        r#"<!DOCTYPE html>
<html lang="tr">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>{escaped_title}</title>
<style>
  body {{
    font-family: "Liberation Sans", "Noto Sans", system-ui, sans-serif;
    font-size: 11pt;
    line-height: 1.55;
    color: #18181b;
    max-width: 780px;
    margin: 2rem auto;
    padding: 0 1.25rem;
  }}
  h1, h2, h3, h4, h5, h6 {{ line-height: 1.25; margin-top: 1.4em; margin-bottom: 0.5em; }}
  p, ul, ol, pre, blockquote, table {{ margin: 0 0 0.9em; }}
  pre, code {{
    font-family: "Liberation Mono", "Noto Sans Mono", monospace;
    font-size: 0.92em;
    background: #f4f4f5;
    border-radius: 4px;
  }}
  code {{ padding: 0.1em 0.35em; }}
  pre {{ padding: 0.75em 1em; overflow-x: auto; }}
  pre code {{ padding: 0; background: transparent; }}
  blockquote {{
    border-left: 3px solid #a1a1aa;
    padding-left: 0.9em;
    color: #52525b;
  }}
  table {{ border-collapse: collapse; width: 100%; }}
  th, td {{ border: 1px solid #d4d4d8; padding: 0.45em 0.65em; text-align: left; }}
  th {{ background: #f4f4f5; }}
</style>
</head>
<body>
{body_html}
</body>
</html>
"#
    )
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn ensure_html_utf8_meta(html: &str) -> Option<String> {
    let head_slice_end = html
        .char_indices()
        .nth(2048)
        .map(|(idx, _)| idx)
        .unwrap_or(html.len());
    let head_lower = html[..head_slice_end].to_ascii_lowercase();
    if head_lower.contains("charset=") || head_lower.contains("charset =") {
        return None;
    }

    if let Some(pos) = head_lower.find("<head>") {
        let insert_at = pos + "<head>".len();
        let mut patched = String::with_capacity(html.len() + 32);
        patched.push_str(&html[..insert_at]);
        patched.push_str("\n<meta charset=\"utf-8\" />");
        patched.push_str(&html[insert_at..]);
        return Some(patched);
    }

    Some(format!("<meta charset=\"utf-8\" />\n{html}"))
}

pub fn markdown_to_plain_text(markdown: &str) -> String {
    html_to_plain_text(&markdown_to_html_fragment(markdown))
}

pub fn html_to_plain_text(html: &str) -> String {
    let doc = Html::parse_document(html);
    let body_selector = scraper::Selector::parse("body").ok();
    let root = body_selector
        .as_ref()
        .and_then(|sel| doc.select(sel).next())
        .map(|el| el.id())
        .unwrap_or_else(|| doc.root_element().id());

    let mut out = String::new();
    if let Some(node_ref) = doc.tree.get(root) {
        collect_plain_text(node_ref, &mut out);
    }
    normalize_blank_lines(&out)
}

fn collect_plain_text(node: ego_tree::NodeRef<'_, Node>, out: &mut String) {
    match node.value() {
        Node::Text(text) => {
            out.push_str(&text.text);
        }
        Node::Element(el) => {
            let tag = el.name();
            if matches!(tag, "script" | "style" | "noscript" | "head") {
                return;
            }
            if tag == "br" {
                out.push('\n');
                return;
            }
            let is_block = matches!(
                tag,
                "p" | "div"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
                    | "li"
                    | "tr"
                    | "blockquote"
                    | "pre"
                    | "section"
                    | "article"
            );
            let is_cell = matches!(tag, "td" | "th");
            if is_block && !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            for child in node.children() {
                collect_plain_text(child, out);
            }
            if is_cell {
                out.push('\t');
            } else if is_block && !out.ends_with('\n') {
                out.push('\n');
            }
        }
        _ => {
            for child in node.children() {
                collect_plain_text(child, out);
            }
        }
    }
}

fn normalize_blank_lines(input: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let mut empty_run = 0usize;

    for raw in input.lines() {
        let trimmed = raw.trim_end_matches(&[' ', '\t'][..]);
        if trimmed.trim().is_empty() {
            empty_run += 1;
            if empty_run <= 1 && !lines.is_empty() {
                lines.push("");
            }
        } else {
            empty_run = 0;
            lines.push(trimmed);
        }
    }

    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }

    let mut result = lines.join("\n");
    if !result.is_empty() {
        result.push('\n');
    }
    result
}

#[cfg(feature = "external-tools")]
async fn probe_media_duration_us(
    ffprobe_bin: &Path,
    input_path: &Path,
    cancel: CancellationToken,
) -> Option<u64> {
    use crate::process::run_command;
    use tokio::process::Command;

    let mut cmd = Command::new(ffprobe_bin);
    cmd.arg("-v")
        .arg("error")
        .arg("-show_entries")
        .arg("format=duration")
        .arg("-of")
        .arg("default=noprint_wrappers=1:nokey=1")
        .arg(input_path);

    let output = run_command(&mut cmd, "ffprobe", Duration::from_secs(5), cancel)
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let secs = text.trim().parse::<f64>().ok()?;
    if secs.is_finite() && secs > 0.0 {
        Some((secs * 1_000_000.0) as u64)
    } else {
        None
    }
}

#[cfg(feature = "external-tools")]
fn video_scale_filter(resolution: VideoResolution) -> String {
    match resolution.max_height() {
        Some(max_h) => format!("scale=-2:'trunc(min({max_h},ih)/2)*2'"),
        None => "scale=trunc(iw/2)*2:trunc(ih/2)*2".to_string(),
    }
}

#[cfg(feature = "external-tools")]
#[allow(clippy::too_many_arguments)]
async fn run_ffmpeg(
    ffmpeg_bin: &Path,
    ffprobe_bin: Option<&Path>,
    input_path: &Path,
    output_path: &Path,
    target: Format,
    options: &ConversionOptions,
    timeout: Duration,
    cancel: CancellationToken,
    on_progress: Option<ProgressCallback>,
) -> Result<(), PrizelError> {
    use crate::process::run_command_with_progress;
    use tokio::process::Command;

    let total_us = if let Some(probe) = ffprobe_bin {
        probe_media_duration_us(probe, input_path, cancel.clone()).await
    } else {
        None
    };

    let bitrate = format!("{}k", options.audio_bitrate_kbps.clamp(64, 320));
    let vf_scale = video_scale_filter(options.video_resolution);
    let mut cmd = Command::new(ffmpeg_bin);
    cmd.arg("-y")
        .arg("-nostdin")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-progress")
        .arg("pipe:1")
        .arg("-i")
        .arg(input_path);

    match target {
        Format::Mp3 => {
            cmd.args(["-vn", "-c:a", "libmp3lame", "-b:a", &bitrate]);
        }
        Format::Wav => {
            cmd.args(["-vn", "-c:a", "pcm_s16le"]);
        }
        Format::Flac => {
            cmd.args(["-vn", "-c:a", "flac"]);
        }
        Format::Ogg => {
            cmd.args(["-vn", "-c:a", "libvorbis", "-b:a", &bitrate]);
        }
        Format::M4a => {
            cmd.args(["-vn", "-c:a", "aac", "-b:a", &bitrate, "-movflags", "+faststart"]);
        }
        Format::Opus => {
            cmd.args(["-vn", "-c:a", "libopus", "-b:a", &bitrate]);
        }
        Format::Aac => {
            cmd.args(["-vn", "-c:a", "aac", "-b:a", &bitrate, "-f", "adts"]);
        }
        Format::Aiff => {
            cmd.args(["-vn", "-c:a", "pcm_s16be"]);
        }
        Format::Wma => {
            cmd.args(["-vn", "-c:a", "wmav2", "-b:a", &bitrate]);
        }
        Format::Srt => {
            cmd.args(["-c:s", "srt"]);
        }
        Format::Vtt => {
            cmd.args(["-c:s", "webvtt"]);
        }
        Format::Ass => {
            cmd.args(["-c:s", "ass"]);
        }
        Format::Gif => {
            cmd.args([
                "-vf",
                "fps=12,scale='min(640,iw)':-1:flags=lanczos,split[s0][s1];[s0]palettegen=stats_mode=diff[p];[s1][p]paletteuse=dither=bayer",
                "-loop",
                "0",
            ]);
        }
        Format::Webm => {
            let (crf, cpu_used) = match options.video_quality {
                VideoQuality::Fast => ("36", "4"),
                VideoQuality::Balanced => ("31", "2"),
                VideoQuality::High => ("26", "1"),
            };
            cmd.args([
                "-vf",
                &vf_scale,
                "-c:v",
                "libvpx-vp9",
                "-b:v",
                "0",
                "-crf",
                crf,
                "-deadline",
                "good",
                "-cpu-used",
                cpu_used,
                "-pix_fmt",
                "yuv420p",
            ]);
            if options.mute_audio {
                cmd.arg("-an");
            } else {
                cmd.args(["-c:a", "libopus", "-b:a", &bitrate]);
            }
        }
        Format::Wmv => {
            let qv = match options.video_quality {
                VideoQuality::Fast => "8",
                VideoQuality::Balanced => "5",
                VideoQuality::High => "2",
            };
            cmd.args(["-vf", &vf_scale, "-c:v", "wmv2", "-q:v", qv]);
            if options.mute_audio {
                cmd.arg("-an");
            } else {
                cmd.args(["-c:a", "wmav2", "-b:a", &bitrate]);
            }
        }
        Format::Mp4 | Format::Mov | Format::Mkv | Format::Avi | Format::Flv | Format::Ts => {
            let (crf, preset) = match options.video_quality {
                VideoQuality::Fast => ("26", "veryfast"),
                VideoQuality::Balanced => ("22", "medium"),
                VideoQuality::High => ("18", "slow"),
            };
            cmd.args([
                "-vf",
                &vf_scale,
                "-c:v",
                "libx264",
                "-preset",
                preset,
                "-crf",
                crf,
                "-pix_fmt",
                "yuv420p",
            ]);
            if options.mute_audio {
                cmd.arg("-an");
            } else if target == Format::Avi {
                cmd.args(["-c:a", "libmp3lame", "-b:a", &bitrate]);
            } else {
                cmd.args(["-c:a", "aac", "-b:a", &bitrate]);
            }
            if matches!(target, Format::Mp4 | Format::Mov) {
                cmd.args(["-movflags", "+faststart"]);
            }
            if target == Format::Ts {
                cmd.args(["-f", "mpegts"]);
            }
        }
        _ => {
            return Err(PrizelError::InvalidInput(format!(
                "FFmpeg hedef formatı desteklenmiyor: {}",
                target.label()
            )));
        }
    }

    if options.strip_metadata && !target.is_subtitle() {
        cmd.args(["-map_metadata", "-1"]);
    }

    cmd.arg(output_path);

    let mut last_pct: Option<u8> = None;
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    let output = run_command_with_progress(
        &mut cmd,
        EngineId::Ffmpeg.display_name(),
        timeout,
        cancel,
        move |line| {
            let Some(cb) = on_progress.as_ref() else {
                return;
            };
            let trimmed = line.trim();
            if trimmed == "progress=end" {
                cb(100);
                last_pct = Some(100);
                return;
            }
            let Some(total) = total_us else {
                return;
            };
            let time_us = trimmed
                .strip_prefix("out_time_us=")
                .or_else(|| trimmed.strip_prefix("out_time_ms="))
                .and_then(|v| v.parse::<u64>().ok());
            if let Some(us) = time_us {
                let pct = ((us.saturating_mul(100)) / total.max(1)).min(99) as u8;
                let changed = last_pct.is_none_or(|prev| pct > prev);
                if changed && last_emit.elapsed() >= Duration::from_millis(120) {
                    cb(pct);
                    last_pct = Some(pct);
                    last_emit = Instant::now();
                }
            }
        },
    )
    .await?;

    if !output.status.success() {
        let raw_detail = combine_process_output(&output.stderr, &output.stdout);
        if raw_detail.contains("Output file does not contain any stream") {
            return Err(PrizelError::structured(
                ErrorPayload::NoMediaStream,
                "Girdi dosyasında dönüştürülecek ses veya video akışı bulunamadı",
            ));
        }
        return Err(PrizelError::ConversionFailed {
            engine: EngineId::Ffmpeg.display_name().to_string(),
            detail: raw_detail,
        });
    }

    Ok(())
}

#[cfg(feature = "external-tools")]
#[allow(clippy::too_many_arguments)]
async fn convert_with_libreoffice(
    bin: &Path,
    temp: &TempJobDir,
    input_path: &Path,
    stem: &str,
    source: Format,
    target: Format,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<PathBuf, PrizelError> {
    use crate::process::run_command;
    use tokio::process::Command;

    let (effective_input, infilter): (PathBuf, Option<&str>) = match source {
        Format::Markdown => {
            let md = read_utf8_lossy(input_path)?;
            let html = wrap_utf8_html(stem, &markdown_to_html_fragment(&md));
            let html_path = temp.in_dir().join(format!("{stem}.html"));
            fs::write(&html_path, html.as_bytes()).map_err(|source| PrizelError::Io {
                path: html_path.display().to_string(),
                source,
            })?;
            (html_path, None)
        }
        Format::Html => {
            let raw = read_utf8_lossy(input_path)?;
            if let Some(patched) = ensure_html_utf8_meta(&raw) {
                let html_path = temp.in_dir().join(format!("{stem}.html"));
                fs::write(&html_path, patched.as_bytes()).map_err(|source| PrizelError::Io {
                    path: html_path.display().to_string(),
                    source,
                })?;
                (html_path, None)
            } else {
                (input_path.to_path_buf(), None)
            }
        }
        Format::Txt => (input_path.to_path_buf(), Some("Text (encoded):UTF8,,,,")),
        _ => (input_path.to_path_buf(), None),
    };

    let profile_url = temp.profile_file_url()?;
    let mut cmd = Command::new(bin);
    cmd.arg(format!("-env:UserInstallation={profile_url}"))
        .arg("--headless")
        .arg("--norestore")
        .arg("--nolockcheck");

    if let Some(filter) = infilter {
        cmd.arg(format!("--infilter={filter}"));
    }

    cmd.arg("--convert-to")
        .arg(target.extension())
        .arg("--outdir")
        .arg(temp.out_dir())
        .arg(&effective_input);

    let output = run_command(
        &mut cmd,
        EngineId::LibreOffice.display_name(),
        timeout,
        cancel,
    )
    .await?;

    if !output.status.success() {
        let detail = combine_process_output(&output.stderr, &output.stdout);
        return Err(PrizelError::ConversionFailed {
            engine: EngineId::LibreOffice.display_name().to_string(),
            detail,
        });
    }

    find_staged_output(temp.out_dir(), target.extension()).ok_or_else(|| {
        PrizelError::EmptyOutput {
            engine: EngineId::LibreOffice.display_name().to_string(),
        }
    })
}

#[cfg(feature = "external-tools")]
#[allow(clippy::too_many_arguments)]
async fn run_pandoc(
    bin: &Path,
    input_path: &Path,
    source: Format,
    target: Format,
    output_path: &Path,
    title_stem: &str,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<(), PrizelError> {
    use crate::process::run_command;
    use tokio::process::Command;

    let from_fmt = match source {
        Format::Docx => "docx",
        Format::Odt => "odt",
        Format::Rtf => "rtf",
        Format::Markdown => "gfm",
        Format::Html => "html",
        Format::Epub => "epub",
        _ => {
            return Err(PrizelError::InvalidInput(format!(
                "Pandoc kaynak formatı desteklenmiyor: {}",
                source.label()
            )));
        }
    };

    let to_fmt = match target {
        Format::Docx => "docx",
        Format::Odt => "odt",
        Format::Rtf => "rtf",
        Format::Markdown => "gfm",
        Format::Html => "html5",
        Format::Txt => "plain",
        Format::Epub => "epub",
        _ => {
            return Err(PrizelError::InvalidInput(format!(
                "Pandoc hedef formatı desteklenmiyor: {}",
                target.label()
            )));
        }
    };

    let mut cmd = Command::new(bin);
    cmd.arg(input_path)
        .arg("-f")
        .arg(from_fmt)
        .arg("-t")
        .arg(to_fmt);

    if matches!(target, Format::Html | Format::Rtf | Format::Epub) {
        cmd.arg("--standalone");
    }
    if target == Format::Epub {
        cmd.arg("--metadata").arg(format!("title={title_stem}"));
    }

    cmd.arg("-o").arg(output_path);

    let output = run_command(&mut cmd, EngineId::Pandoc.display_name(), timeout, cancel).await?;
    if !output.status.success() {
        return Err(PrizelError::ConversionFailed {
            engine: EngineId::Pandoc.display_name().to_string(),
            detail: combine_process_output(&output.stderr, &output.stdout),
        });
    }

    Ok(())
}

#[cfg(feature = "external-tools")]
#[allow(clippy::too_many_arguments)]
async fn run_rsvg_convert(
    bin: &Path,
    temp: &TempJobDir,
    input_path: &Path,
    output_path: &Path,
    target: Format,
    dpi: u16,
    image_opts: ImageProcessOptions,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<(), PrizelError> {
    use crate::process::run_command;
    use tokio::process::Command;

    if target == Format::Pdf {
        let mut cmd = Command::new(bin);
        cmd.arg("-f")
            .arg("pdf")
            .arg("-o")
            .arg(output_path)
            .arg(input_path);
        let output = run_command(
            &mut cmd,
            EngineId::RsvgConvert.display_name(),
            timeout,
            cancel,
        )
        .await?;
        if !output.status.success() {
            return Err(PrizelError::ConversionFailed {
                engine: EngineId::RsvgConvert.display_name().to_string(),
                detail: combine_process_output(&output.stderr, &output.stdout),
            });
        }
        return Ok(());
    }

    let needs_postprocess =
        image_opts.max_width.is_some() || image_opts.max_height.is_some() || image_opts.strip_metadata;
    let tmp_png = if target == Format::Png && !needs_postprocess {
        output_path.to_path_buf()
    } else {
        temp.in_dir().join("svg_rendered.png")
    };
    let dpi_str = dpi.clamp(72, 600).to_string();
    let mut cmd = Command::new(bin);
    cmd.arg("-f")
        .arg("png")
        .arg("-d")
        .arg(&dpi_str)
        .arg("-p")
        .arg(&dpi_str)
        .arg("-o")
        .arg(&tmp_png)
        .arg(input_path);
    let output = run_command(
        &mut cmd,
        EngineId::RsvgConvert.display_name(),
        timeout,
        cancel,
    )
    .await?;
    if !output.status.success() {
        return Err(PrizelError::ConversionFailed {
            engine: EngineId::RsvgConvert.display_name().to_string(),
            detail: combine_process_output(&output.stderr, &output.stdout),
        });
    }

    if target != Format::Png || needs_postprocess {
        let out_clone = output_path.to_path_buf();
        tokio::task::spawn_blocking(move || {
            convert_image_sync(&tmp_png, target, &out_clone, image_opts)
        })
        .await
        .map_err(|err| PrizelError::ConversionFailed {
            engine: EngineId::RsvgConvert.display_name().to_string(),
            detail: format!("SVG son işleme görevi çöktü: {err}"),
        })??;
    }

    Ok(())
}

#[cfg(feature = "external-tools")]
#[allow(clippy::too_many_arguments)]
async fn run_heif_convert(
    bin: &Path,
    temp: &TempJobDir,
    input_path: &Path,
    output_path: &Path,
    target: Format,
    image_opts: ImageProcessOptions,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<(), PrizelError> {
    use crate::process::run_command;
    use tokio::process::Command;

    let decoded_png = temp.in_dir().join("heif_decoded.png");
    let mut cmd = Command::new(bin);
    cmd.arg("--quiet")
        .arg(input_path)
        .arg(&decoded_png);
    let output = run_command(
        &mut cmd,
        EngineId::HeifConvert.display_name(),
        timeout,
        cancel,
    )
    .await?;
    if !output.status.success() {
        return Err(PrizelError::ConversionFailed {
            engine: EngineId::HeifConvert.display_name().to_string(),
            detail: combine_process_output(&output.stderr, &output.stdout),
        });
    }

    let actual_png = if decoded_png.exists() {
        decoded_png
    } else {
        find_staged_output(temp.in_dir(), "png").ok_or_else(|| PrizelError::EmptyOutput {
            engine: EngineId::HeifConvert.display_name().to_string(),
        })?
    };

    let needs_postprocess =
        image_opts.max_width.is_some() || image_opts.max_height.is_some() || image_opts.strip_metadata;
    if target == Format::Png && !needs_postprocess {
        move_file_cross_fs(&actual_png, output_path).map_err(|source| PrizelError::Io {
            path: output_path.display().to_string(),
            source,
        })?;
        return Ok(());
    }

    let out_clone = output_path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        convert_image_sync(&actual_png, target, &out_clone, image_opts)
    })
    .await
    .map_err(|err| PrizelError::ConversionFailed {
        engine: EngineId::HeifConvert.display_name().to_string(),
        detail: format!("HEIC son işleme görevi çöktü: {err}"),
    })??;

    Ok(())
}

#[cfg(feature = "external-tools")]
#[allow(clippy::too_many_arguments)]
async fn run_avifdec(
    bin: &Path,
    temp: &TempJobDir,
    input_path: &Path,
    output_path: &Path,
    target: Format,
    image_opts: ImageProcessOptions,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<(), PrizelError> {
    use crate::process::run_command;
    use tokio::process::Command;

    let needs_postprocess =
        image_opts.max_width.is_some() || image_opts.max_height.is_some() || image_opts.strip_metadata;
    let decoded_png = if target == Format::Png && !needs_postprocess {
        output_path.to_path_buf()
    } else {
        temp.in_dir().join("avif_decoded.png")
    };
    let mut cmd = Command::new(bin);
    cmd.arg(input_path).arg(&decoded_png);
    let output = run_command(&mut cmd, EngineId::AvifDec.display_name(), timeout, cancel).await?;
    if !output.status.success() {
        return Err(PrizelError::ConversionFailed {
            engine: EngineId::AvifDec.display_name().to_string(),
            detail: combine_process_output(&output.stderr, &output.stdout),
        });
    }

    if target != Format::Png || needs_postprocess {
        let out_clone = output_path.to_path_buf();
        tokio::task::spawn_blocking(move || {
            convert_image_sync(&decoded_png, target, &out_clone, image_opts)
        })
        .await
        .map_err(|err| PrizelError::ConversionFailed {
            engine: EngineId::AvifDec.display_name().to_string(),
            detail: format!("AVIF son işleme görevi çöktü: {err}"),
        })??;
    }

    Ok(())
}

#[cfg(feature = "external-tools")]
async fn run_avifenc(
    bin: &Path,
    temp: &TempJobDir,
    input_path: &Path,
    output_path: &Path,
    image_opts: ImageProcessOptions,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<(), PrizelError> {
    use crate::process::run_command;
    use tokio::process::Command;

    let normalized_png = temp.in_dir().join("avif_source.png");
    let src_clone = input_path.to_path_buf();
    let png_clone = normalized_png.clone();
    let preprocess_opts = ImageProcessOptions {
        jpeg_quality: 100,
        max_width: image_opts.max_width,
        max_height: image_opts.max_height,
        strip_metadata: image_opts.strip_metadata,
    };
    tokio::task::spawn_blocking(move || {
        convert_image_sync(&src_clone, Format::Png, &png_clone, preprocess_opts)
    })
    .await
    .map_err(|err| PrizelError::ConversionFailed {
        engine: EngineId::AvifEnc.display_name().to_string(),
        detail: format!("AVIF ön işleme görevi çöktü: {err}"),
    })??;

    let quality_str = image_opts.jpeg_quality.clamp(1, 100).to_string();
    let mut cmd = Command::new(bin);
    cmd.arg("-q")
        .arg(&quality_str)
        .arg("-s")
        .arg("6")
        .arg(&normalized_png)
        .arg(output_path);
    let output = run_command(&mut cmd, EngineId::AvifEnc.display_name(), timeout, cancel).await?;
    if !output.status.success() {
        return Err(PrizelError::ConversionFailed {
            engine: EngineId::AvifEnc.display_name().to_string(),
            detail: combine_process_output(&output.stderr, &output.stdout),
        });
    }

    Ok(())
}

#[cfg(feature = "external-tools")]
async fn run_unrar(
    bin: &Path,
    temp: &TempJobDir,
    input_path: &Path,
    output_path: &Path,
    target: Format,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<(), PrizelError> {
    use crate::process::run_command;
    use tokio::process::Command;

    let extract_dir = temp.in_dir().join("unrar_out");
    fs::create_dir_all(&extract_dir).map_err(|source| PrizelError::Io {
        path: extract_dir.display().to_string(),
        source,
    })?;
    let mut extract_arg = extract_dir.display().to_string();
    if !extract_arg.ends_with(std::path::MAIN_SEPARATOR) {
        extract_arg.push(std::path::MAIN_SEPARATOR);
    }

    let mut cmd = Command::new(bin);
    cmd.args(["x", "-o+", "-y", "-idq", "-p-", "-ol-"])
        .arg(input_path)
        .arg(&extract_arg);

    let output = run_command(&mut cmd, EngineId::Unrar.display_name(), timeout, cancel).await?;
    if !output.status.success() {
        return Err(PrizelError::ConversionFailed {
            engine: EngineId::Unrar.display_name().to_string(),
            detail: combine_process_output(&output.stderr, &output.stdout),
        });
    }

    let out_clone = output_path.to_path_buf();
    tokio::task::spawn_blocking(move || pack_directory_to_archive_sync(&extract_dir, target, &out_clone))
        .await
        .map_err(|err| PrizelError::ConversionFailed {
            engine: EngineId::Unrar.display_name().to_string(),
            detail: format!("RAR yeniden paketleme görevi çöktü: {err}"),
        })??;

    Ok(())
}

#[cfg(feature = "external-tools")]
async fn run_pdftotext(
    bin: &Path,
    input_path: &Path,
    output_path: &Path,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<(), PrizelError> {
    use crate::process::run_command;
    use tokio::process::Command;

    let mut cmd = Command::new(bin);
    cmd.arg("-enc")
        .arg("UTF-8")
        .arg(input_path)
        .arg(output_path);

    let output = run_command(
        &mut cmd,
        EngineId::PdfToText.display_name(),
        timeout,
        cancel,
    )
    .await?;

    if !output.status.success() {
        return Err(PrizelError::ConversionFailed {
            engine: EngineId::PdfToText.display_name().to_string(),
            detail: combine_process_output(&output.stderr, &output.stdout),
        });
    }

    Ok(())
}

#[cfg(feature = "external-tools")]
#[allow(clippy::too_many_arguments)]
async fn run_pdftoppm(
    bin: &Path,
    input_path: &Path,
    out_dir: &Path,
    target: Format,
    dpi: u16,
    jpeg_quality: u8,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<Vec<PathBuf>, PrizelError> {
    use crate::process::run_command;
    use tokio::process::Command;

    let prefix = out_dir.join("page");
    let mut cmd = Command::new(bin);
    match target {
        Format::Png => {
            cmd.arg("-png");
        }
        Format::Jpg => {
            cmd.arg("-jpeg")
                .arg("-jpegopt")
                .arg(format!("quality={}", jpeg_quality.clamp(1, 100)));
        }
        _ => {
            return Err(PrizelError::InvalidInput(format!(
                "pdftoppm hedef formatı desteklenmiyor: {}",
                target.label()
            )));
        }
    }

    cmd.arg("-r")
        .arg(dpi.clamp(72, 600).to_string())
        .arg(input_path)
        .arg(&prefix);

    let output = run_command(
        &mut cmd,
        EngineId::PdfToPpm.display_name(),
        timeout,
        cancel,
    )
    .await?;

    if !output.status.success() {
        return Err(PrizelError::ConversionFailed {
            engine: EngineId::PdfToPpm.display_name().to_string(),
            detail: combine_process_output(&output.stderr, &output.stdout),
        });
    }

    let mut files: Vec<PathBuf> = fs::read_dir(out_dir)
        .map_err(|source| PrizelError::Io {
            path: out_dir.display().to_string(),
            source,
        })?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();

    files.sort_by_key(|p| {
        let num = p
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.rsplit('-').next())
            .and_then(|n| n.parse::<u64>().ok())
            .unwrap_or(u64::MAX);
        (num, p.file_name().map(|n| n.to_os_string()).unwrap_or_default())
    });

    Ok(files)
}

#[cfg(feature = "external-tools")]
fn find_staged_output(out_dir: &Path, expected_ext: &str) -> Option<PathBuf> {
    let entries: Vec<PathBuf> = fs::read_dir(out_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();

    entries
        .iter()
        .find(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case(expected_ext))
        })
        .cloned()
        .or_else(|| {
            if entries.len() == 1 {
                entries.into_iter().next()
            } else {
                None
            }
        })
}

#[cfg(feature = "external-tools")]
fn combine_process_output(stderr: &[u8], stdout: &[u8]) -> String {
    let err = String::from_utf8_lossy(stderr).trim().to_string();
    if !err.is_empty() {
        return err;
    }
    let out = String::from_utf8_lossy(stdout).trim().to_string();
    if !out.is_empty() {
        return out;
    }
    "Bilinmeyen süreç hatası".to_string()
}
