use crate::archive_conv::convert_archive_sync;
use crate::branding::DEFAULT_TIMEOUT_SECS;
use crate::config::{AppConfig, ConflictPolicy, MultiPagePdfMode, VideoQuality};
use crate::data_conv::convert_data_sync;
use crate::engines::{EngineId, EngineRegistry};
use crate::error::{ErrorPayload, MorphoError};
use crate::format::{clean_file_stem, detect_from_path, Format, FormatCategory};
use crate::image_conv::convert_image_sync;
use crate::paths::{move_file_cross_fs, resolve_output_path, TempJobDir};
#[cfg(feature = "external-tools")]
use crate::paths::resolve_output_dir_path;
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
        }
    }
}

impl ConversionOptions {
    pub fn sanitized(mut self) -> Self {
        self.jpeg_quality = self.jpeg_quality.clamp(1, 100);
        self.pdf_render_dpi = self.pdf_render_dpi.clamp(72, 600);
        self.audio_bitrate_kbps = self.audio_bitrate_kbps.clamp(64, 320);
        self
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
    let specs: Vec<(Format, EngineId)> = if source.is_image() {
        let mut out: Vec<(Format, EngineId)> = Format::IMAGE_FORMATS
            .iter()
            .copied()
            .filter(|&f| f != source)
            .map(|f| (f, EngineId::NativeRust))
            .collect();
        out.push((Format::Pdf, EngineId::NativeRust));
        out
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
        Format::DATA_FORMATS
            .iter()
            .copied()
            .filter(|&f| f != source)
            .map(|f| (f, EngineId::NativeRust))
            .collect()
    } else if source.is_archive() {
        Format::ARCHIVE_FORMATS
            .iter()
            .copied()
            .filter(|&f| f != source)
            .map(|f| (f, EngineId::NativeRust))
            .collect()
    } else {
        match source {
            Format::Docx => vec![
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Odt, EngineId::LibreOffice),
                (Format::Rtf, EngineId::LibreOffice),
                (Format::Markdown, EngineId::Pandoc),
                (Format::Html, EngineId::Pandoc),
                (Format::Txt, EngineId::Pandoc),
            ],
            Format::Odt => vec![
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Docx, EngineId::LibreOffice),
                (Format::Rtf, EngineId::LibreOffice),
                (Format::Markdown, EngineId::Pandoc),
                (Format::Html, EngineId::Pandoc),
                (Format::Txt, EngineId::Pandoc),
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
            ],
            Format::Html => vec![
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Docx, EngineId::Pandoc),
                (Format::Markdown, EngineId::Pandoc),
                (Format::Odt, EngineId::Pandoc),
                (Format::Rtf, EngineId::Pandoc),
                (Format::Txt, EngineId::NativeRust),
            ],
            Format::Txt => vec![
                (Format::Pdf, EngineId::LibreOffice),
                (Format::Docx, EngineId::LibreOffice),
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
) -> Result<TargetOption, MorphoError> {
    if source == target {
        return Err(MorphoError::structured(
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
            MorphoError::structured(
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
        return Err(MorphoError::EngineUnavailable {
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
) -> Result<ConversionResult, MorphoError> {
    convert_file_with_hooks(req, engines, timeout, cancel, None, None).await
}

pub async fn convert_file_with_commit_lock(
    req: &ConversionRequest,
    engines: &EngineRegistry,
    timeout: Duration,
    cancel: CancellationToken,
    commit_lock: Option<Arc<Mutex<()>>>,
) -> Result<ConversionResult, MorphoError> {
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
) -> Result<ConversionResult, MorphoError> {
    if cancel.is_cancelled() {
        return Err(MorphoError::Cancelled);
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
        let _ = resolve_output_path(
            &target_dir,
            &stem,
            req.target_format.extension(),
            ConflictPolicy::Skip,
        )?;
    }

    let temp = TempJobDir::new()?;

    // Multi-page PDF -> PNG/JPG special branch
    #[cfg(feature = "external-tools")]
    if is_pdf_to_images && route.engine == EngineId::PdfToPpm {
        let bin = engines
            .path_of(EngineId::PdfToPpm)
            .ok_or_else(|| MorphoError::EngineUnavailable {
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
            return Err(MorphoError::Cancelled);
        }

        if rendered.is_empty() {
            return Err(MorphoError::EmptyOutput {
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
                move_file_cross_fs(src, &dst).map_err(|source| MorphoError::Io {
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
                            &format!("{stem}_sayfalar"),
                            options.conflict_policy,
                        )?;
                        fs::create_dir_all(&subfolder).map_err(|source| MorphoError::Io {
                            path: subfolder.display().to_string(),
                            source,
                        })?;

                        for (idx, src) in rendered.iter().enumerate() {
                            let sz = non_empty_file_size(src, &route.engine_name)?;
                            let page_name = format!("sayfa_{:0width$}.{ext}", idx + 1);
                            let dst = subfolder.join(page_name);
                            move_file_cross_fs(src, &dst).map_err(|source| MorphoError::Io {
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
                            let page_stem = format!("{stem}_sayfa_{:0width$}", idx + 1);
                            let dst = resolve_output_path(
                                &target_dir,
                                &page_stem,
                                ext,
                                options.conflict_policy,
                            )?;
                            move_file_cross_fs(src, &dst).map_err(|source| MorphoError::Io {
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
        (src, dst, EngineId::NativeRust) if src.is_image() => {
            let input = req.input_path.clone();
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            let out_for_task = out_path.clone();
            let quality = options.jpeg_quality;
            tokio::task::spawn_blocking(move || {
                convert_image_sync(&input, dst, &out_for_task, quality)
            })
            .await
            .map_err(|err| MorphoError::ConversionFailed {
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
            .map_err(|err| MorphoError::ConversionFailed {
                engine: EngineId::NativeRust.display_name().to_string(),
                detail: format!("Veri dönüştürme görevi çöktü: {err}"),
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
            .map_err(|err| MorphoError::ConversionFailed {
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
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: EngineId::NativeRust.display_name().to_string(),
                    detail: format!("PDF metin çıkarma görevi çöktü: {err}"),
                })?
                .map_err(|err| MorphoError::ConversionFailed {
                    engine: EngineId::NativeRust.display_name().to_string(),
                    detail: err.to_string(),
                })?;
            if cancel.is_cancelled() {
                return Err(MorphoError::Cancelled);
            }
            write_staged_text(&temp, &stem, "txt", &text)?
        }
        #[cfg(feature = "external-tools")]
        (src, dst, EngineId::LibreOffice) => {
            let bin = engines
                .path_of(EngineId::LibreOffice)
                .ok_or_else(|| MorphoError::EngineUnavailable {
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
                .ok_or_else(|| MorphoError::EngineUnavailable {
                    engine: EngineId::Pandoc.display_name().to_string(),
                })?;
            let out_path = temp.out_dir().join(format!("{stem}.{}", dst.extension()));
            run_pandoc(
                bin,
                &req.input_path,
                src,
                dst,
                &out_path,
                timeout,
                cancel.clone(),
            )
            .await?;
            out_path
        }
        #[cfg(feature = "external-tools")]
        (Format::Pdf, Format::Txt, EngineId::PdfToText) => {
            let bin = engines
                .path_of(EngineId::PdfToText)
                .ok_or_else(|| MorphoError::EngineUnavailable {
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
                .ok_or_else(|| MorphoError::EngineUnavailable {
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
            return Err(MorphoError::EngineUnavailable {
                engine: engine.display_name().to_string(),
            });
        }
        #[cfg(feature = "external-tools")]
        _ => {
            return Err(MorphoError::InvalidInput(format!(
                "{} → {} dönüşüm rotası yapılandırılmamış",
                source.label(),
                req.target_format.label()
            )));
        }
    };

    if cancel.is_cancelled() {
        return Err(MorphoError::Cancelled);
    }

    let size = non_empty_file_size(&staged_out, &route.engine_name)?;
    let final_path = {
        let _guard = commit_lock
            .as_ref()
            .map(|m| m.lock().unwrap_or_else(|e| e.into_inner()));
        let dst = resolve_output_path(
            &target_dir,
            &stem,
            req.target_format.extension(),
            options.conflict_policy,
        )?;
        move_file_cross_fs(&staged_out, &dst).map_err(|source| MorphoError::Io {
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

fn non_empty_file_size(path: &Path, engine_name: &str) -> Result<u64, MorphoError> {
    let size = fs::metadata(path)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .unwrap_or(0);
    if size == 0 {
        return Err(MorphoError::EmptyOutput {
            engine: engine_name.to_string(),
        });
    }
    Ok(size)
}

fn read_utf8_lossy(path: &Path) -> Result<String, MorphoError> {
    let bytes = fs::read(path).map_err(|source| MorphoError::Io {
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
) -> Result<PathBuf, MorphoError> {
    let out_path = temp.out_dir().join(format!("{stem}.{ext}"));
    fs::write(&out_path, content.as_bytes()).map_err(|source| MorphoError::Io {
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
) -> Result<(), MorphoError> {
    use crate::process::run_command_with_progress;
    use tokio::process::Command;

    let total_us = if let Some(probe) = ffprobe_bin {
        probe_media_duration_us(probe, input_path, cancel.clone()).await
    } else {
        None
    };

    let bitrate = format!("{}k", options.audio_bitrate_kbps.clamp(64, 320));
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
                "scale=trunc(iw/2)*2:trunc(ih/2)*2",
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
                "-c:a",
                "libopus",
                "-b:a",
                &bitrate,
            ]);
        }
        Format::Mp4 | Format::Mov | Format::Mkv | Format::Avi => {
            let (crf, preset) = match options.video_quality {
                VideoQuality::Fast => ("26", "veryfast"),
                VideoQuality::Balanced => ("22", "medium"),
                VideoQuality::High => ("18", "slow"),
            };
            cmd.args([
                "-vf",
                "scale=trunc(iw/2)*2:trunc(ih/2)*2",
                "-c:v",
                "libx264",
                "-preset",
                preset,
                "-crf",
                crf,
                "-pix_fmt",
                "yuv420p",
            ]);
            if target == Format::Avi {
                cmd.args(["-c:a", "libmp3lame", "-b:a", &bitrate]);
            } else {
                cmd.args(["-c:a", "aac", "-b:a", &bitrate]);
            }
            if matches!(target, Format::Mp4 | Format::Mov) {
                cmd.args(["-movflags", "+faststart"]);
            }
        }
        _ => {
            return Err(MorphoError::InvalidInput(format!(
                "FFmpeg hedef formatı desteklenmiyor: {}",
                target.label()
            )));
        }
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
            return Err(MorphoError::structured(
                ErrorPayload::NoMediaStream,
                "Girdi dosyasında dönüştürülecek ses veya video akışı bulunamadı",
            ));
        }
        return Err(MorphoError::ConversionFailed {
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
) -> Result<PathBuf, MorphoError> {
    use crate::process::run_command;
    use tokio::process::Command;

    let (effective_input, infilter): (PathBuf, Option<&str>) = match source {
        Format::Markdown => {
            let md = read_utf8_lossy(input_path)?;
            let html = wrap_utf8_html(stem, &markdown_to_html_fragment(&md));
            let html_path = temp.in_dir().join(format!("{stem}.html"));
            fs::write(&html_path, html.as_bytes()).map_err(|source| MorphoError::Io {
                path: html_path.display().to_string(),
                source,
            })?;
            (html_path, None)
        }
        Format::Html => {
            let raw = read_utf8_lossy(input_path)?;
            if let Some(patched) = ensure_html_utf8_meta(&raw) {
                let html_path = temp.in_dir().join(format!("{stem}.html"));
                fs::write(&html_path, patched.as_bytes()).map_err(|source| MorphoError::Io {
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
        return Err(MorphoError::ConversionFailed {
            engine: EngineId::LibreOffice.display_name().to_string(),
            detail,
        });
    }

    find_staged_output(temp.out_dir(), target.extension()).ok_or_else(|| {
        MorphoError::EmptyOutput {
            engine: EngineId::LibreOffice.display_name().to_string(),
        }
    })
}

#[cfg(feature = "external-tools")]
async fn run_pandoc(
    bin: &Path,
    input_path: &Path,
    source: Format,
    target: Format,
    output_path: &Path,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<(), MorphoError> {
    use crate::process::run_command;
    use tokio::process::Command;

    let from_fmt = match source {
        Format::Docx => "docx",
        Format::Odt => "odt",
        Format::Rtf => "rtf",
        Format::Markdown => "gfm",
        Format::Html => "html",
        _ => {
            return Err(MorphoError::InvalidInput(format!(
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
        _ => {
            return Err(MorphoError::InvalidInput(format!(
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

    if matches!(target, Format::Html | Format::Rtf) {
        cmd.arg("--standalone");
    }

    cmd.arg("-o").arg(output_path);

    let output = run_command(&mut cmd, EngineId::Pandoc.display_name(), timeout, cancel).await?;
    if !output.status.success() {
        return Err(MorphoError::ConversionFailed {
            engine: EngineId::Pandoc.display_name().to_string(),
            detail: combine_process_output(&output.stderr, &output.stdout),
        });
    }

    Ok(())
}

#[cfg(feature = "external-tools")]
async fn run_pdftotext(
    bin: &Path,
    input_path: &Path,
    output_path: &Path,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<(), MorphoError> {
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
        return Err(MorphoError::ConversionFailed {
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
) -> Result<Vec<PathBuf>, MorphoError> {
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
            return Err(MorphoError::InvalidInput(format!(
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
        return Err(MorphoError::ConversionFailed {
            engine: EngineId::PdfToPpm.display_name().to_string(),
            detail: combine_process_output(&output.stderr, &output.stdout),
        });
    }

    let mut files: Vec<PathBuf> = fs::read_dir(out_dir)
        .map_err(|source| MorphoError::Io {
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
