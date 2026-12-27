use crate::engines::EngineId;
use crate::error::PrizelError;
use crate::format::Format;
use base64::Engine as _;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ExtendedColorType, ImageDecoder, ImageFormat, ImageReader, Rgb, RgbImage};
use std::fs::File;
use std::io::{BufWriter, Cursor, Write};
use std::path::{Path, PathBuf};

/// Generates a compact PNG data URL thumbnail preserving transparency and EXIF orientation.
pub fn generate_thumbnail_data_url(path: &Path, max_dim: u32) -> Result<String, PrizelError> {
    let img = if crate::format::detect_from_path(path).ok() == Some(Format::Svg) {
        render_svg_to_image(path, 96)?
    } else {
        load_image_with_exif(path)?
    };
    let size = max_dim.clamp(16, 256);
    let thumb = img.thumbnail(size, size);
    let mut buf = Vec::new();
    thumb
        .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
        .map_err(|err| PrizelError::ConversionFailed {
            engine: EngineId::NativeRust.display_name().to_string(),
            detail: format!("Önizleme üretilemedi: {err}"),
        })?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&buf)
    ))
}

pub fn load_image_with_exif(path: &Path) -> Result<DynamicImage, PrizelError> {
    let reader = ImageReader::open(path)
        .map_err(|source| PrizelError::Io {
            path: path.display().to_string(),
            source,
        })?
        .with_guessed_format()
        .map_err(|source| PrizelError::Io {
            path: path.display().to_string(),
            source,
        })?;

    let mut decoder = reader.into_decoder().map_err(|err| PrizelError::ConversionFailed {
        engine: EngineId::NativeRust.display_name().to_string(),
        detail: format!("Görsel okunamadı: {err}"),
    })?;

    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(|err| {
        PrizelError::ConversionFailed {
            engine: EngineId::NativeRust.display_name().to_string(),
            detail: format!("Görsel çözümlenemedi: {err}"),
        }
    })?;

    img.apply_orientation(orientation);
    Ok(img)
}

/// Alpha-composites an image over pure white (#FFFFFF) so transparent areas
/// do not turn black when saving to opaque targets (JPG, BMP, PDF).
pub fn flatten_on_white(img: &DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = RgbImage::new(w, h);

    for (x, y, px) in rgba.enumerate_pixels() {
        let a = u16::from(px[3]);
        if a == 255 {
            out.put_pixel(x, y, Rgb([px[0], px[1], px[2]]));
        } else if a == 0 {
            out.put_pixel(x, y, Rgb([255, 255, 255]));
        } else {
            let inv = 255 - a;
            let r = ((u16::from(px[0]) * a + 255 * inv + 127) / 255) as u8;
            let g = ((u16::from(px[1]) * a + 255 * inv + 127) / 255) as u8;
            let b = ((u16::from(px[2]) * a + 255 * inv + 127) / 255) as u8;
            out.put_pixel(x, y, Rgb([r, g, b]));
        }
    }

    out
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ImageProcessOptions {
    pub jpeg_quality: u8,
    pub max_width: Option<u32>,
    pub max_height: Option<u32>,
    pub strip_metadata: bool,
}

/// Downscales an image preserving aspect ratio only if it exceeds `max_width` or `max_height`.
/// Never upscales smaller images.
pub fn downscale_image_if_needed(
    img: DynamicImage,
    max_width: Option<u32>,
    max_height: Option<u32>,
) -> DynamicImage {
    let mw = max_width.filter(|&v| v > 0);
    let mh = max_height.filter(|&v| v > 0);
    let (w, h) = (img.width(), img.height());
    let exceeds_w = mw.is_some_and(|limit| w > limit);
    let exceeds_h = mh.is_some_and(|limit| h > limit);
    if !exceeds_w && !exceeds_h {
        return img;
    }
    let target_w = mw.unwrap_or(w);
    let target_h = mh.unwrap_or(h);
    img.resize(target_w, target_h, FilterType::Lanczos3)
}

/// Renders an SVG file into an RGBA `DynamicImage` using pure-Rust `resvg`.
pub fn render_svg_to_image(input: &Path, dpi: u16) -> Result<DynamicImage, PrizelError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let bytes = std::fs::read(input).map_err(|source| PrizelError::Io {
        path: input.display().to_string(),
        source,
    })?;

    let clamped_dpi = dpi.clamp(72, 600);
    let mut opt = resvg::usvg::Options {
        resources_dir: input.parent().map(Path::to_path_buf),
        dpi: f32::from(clamped_dpi),
        ..Default::default()
    };
    opt.fontdb_mut().load_system_fonts();

    let tree = resvg::usvg::Tree::from_data(&bytes, &opt).map_err(|err| {
        PrizelError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("SVG ayrıştırılamadı: {err}"),
        }
    })?;

    let size = tree.size();
    let mut scale = f32::from(clamped_dpi) / 96.0;
    let raw_w = size.width() * scale;
    let raw_h = size.height() * scale;
    let max_dim = raw_w.max(raw_h);
    if max_dim > 16384.0 {
        scale *= 16384.0 / max_dim;
    }

    let width = (size.width() * scale).round().clamp(1.0, 16384.0) as u32;
    let height = (size.height() * scale).round().clamp(1.0, 16384.0) as u32;

    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(width, height).ok_or_else(|| PrizelError::ConversionFailed {
            engine: engine.clone(),
            detail: format!("SVG için bellek ayrılamadı ({width}×{height})"),
        })?;

    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    let mut rgba = image::RgbaImage::new(width, height);
    for (src, dst) in pixmap.pixels().iter().zip(rgba.pixels_mut()) {
        let c = src.demultiply();
        *dst = image::Rgba([c.red(), c.green(), c.blue(), c.alpha()]);
    }

    Ok(DynamicImage::ImageRgba8(rgba))
}

pub fn convert_svg_sync(
    input: &Path,
    target: Format,
    staged_out: &Path,
    dpi: u16,
    opts: ImageProcessOptions,
) -> Result<(), PrizelError> {
    let img = render_svg_to_image(input, dpi)?;
    if target == Format::Pdf {
        write_dynamic_images_as_pdf_with_options(vec![img], staged_out, opts)?;
        return Ok(());
    }
    encode_dynamic_image_sync(img, target, staged_out, opts)
}

pub fn convert_image_sync(
    input: &Path,
    target: Format,
    staged_out: &Path,
    opts: ImageProcessOptions,
) -> Result<(), PrizelError> {
    if target == Format::Pdf {
        write_images_as_pdf_with_options(&[input.to_path_buf()], staged_out, opts)?;
        return Ok(());
    }

    let img = load_image_with_exif(input)?;
    encode_dynamic_image_sync(img, target, staged_out, opts)
}

fn encode_dynamic_image_sync(
    img: DynamicImage,
    target: Format,
    staged_out: &Path,
    opts: ImageProcessOptions,
) -> Result<(), PrizelError> {
    let img = downscale_image_if_needed(img, opts.max_width, opts.max_height);
    let quality = opts.jpeg_quality.clamp(1, 100);
    let engine = EngineId::NativeRust.display_name().to_string();

    // Note: decoding via `load_image_with_exif` applies EXIF orientation to pixels
    // and re-encoding via `image` omits EXIF/GPS/XMP/IPTC/text metadata blocks.
    match target {
        Format::Png => {
            img.save_with_format(staged_out, ImageFormat::Png)
                .map_err(|err| PrizelError::ConversionFailed {
                    engine,
                    detail: format!("PNG kaydedilemedi: {err}"),
                })?;
        }
        Format::Jpg => {
            let rgb = flatten_on_white(&img);
            let file = File::create(staged_out).map_err(|source| PrizelError::Io {
                path: staged_out.display().to_string(),
                source,
            })?;
            let mut writer = BufWriter::new(file);
            let mut encoder = JpegEncoder::new_with_quality(&mut writer, quality);
            encoder
                .encode(rgb.as_raw(), rgb.width(), rgb.height(), ExtendedColorType::Rgb8)
                .map_err(|err| PrizelError::ConversionFailed {
                    engine,
                    detail: format!("JPG kodlanamadı: {err}"),
                })?;
            writer.flush().map_err(|source| PrizelError::Io {
                path: staged_out.display().to_string(),
                source,
            })?;
        }
        Format::Webp => {
            // Pure-Rust image-webp encodes lossless WebP (no C/libwebp dependency).
            img.save_with_format(staged_out, ImageFormat::WebP)
                .map_err(|err| PrizelError::ConversionFailed {
                    engine,
                    detail: format!("WebP kaydedilemedi: {err}"),
                })?;
        }
        Format::Bmp => {
            let rgb = flatten_on_white(&img);
            DynamicImage::ImageRgb8(rgb)
                .save_with_format(staged_out, ImageFormat::Bmp)
                .map_err(|err| PrizelError::ConversionFailed {
                    engine,
                    detail: format!("BMP kaydedilemedi: {err}"),
                })?;
        }
        Format::Tiff => {
            img.save_with_format(staged_out, ImageFormat::Tiff)
                .map_err(|err| PrizelError::ConversionFailed {
                    engine,
                    detail: format!("TIFF kaydedilemedi: {err}"),
                })?;
        }
        Format::Ico => {
            let resized = if img.width() > 256 || img.height() > 256 {
                img.resize(256, 256, FilterType::Lanczos3)
            } else {
                img
            };
            resized
                .save_with_format(staged_out, ImageFormat::Ico)
                .map_err(|err| PrizelError::ConversionFailed {
                    engine,
                    detail: format!("ICO kaydedilemedi: {err}"),
                })?;
        }
        _ => {
            return Err(PrizelError::InvalidInput(format!(
                "Görsel motoru bu hedef formatı desteklemiyor: {}",
                target.label()
            )));
        }
    }

    Ok(())
}

/// Writes one or more images into a multi-page PDF 1.4 wrapping RGB JPEG XObjects (DCTDecode).
/// Pure Rust, zero external tools, works identically on desktop and mobile.
pub fn write_images_as_pdf(
    inputs: &[PathBuf],
    output_path: &Path,
    jpeg_quality: u8,
) -> Result<usize, PrizelError> {
    write_images_as_pdf_with_options(
        inputs,
        output_path,
        ImageProcessOptions {
            jpeg_quality,
            ..ImageProcessOptions::default()
        },
    )
}

pub fn write_images_as_pdf_with_options(
    inputs: &[PathBuf],
    output_path: &Path,
    opts: ImageProcessOptions,
) -> Result<usize, PrizelError> {
    if inputs.is_empty() {
        return Err(PrizelError::InvalidInput(
            "PDF oluşturmak için en az 1 görsel seçilmelidir".to_string(),
        ));
    }

    let mut images = Vec::with_capacity(inputs.len());
    for input in inputs {
        images.push(load_image_with_exif(input)?);
    }
    write_dynamic_images_as_pdf_with_options(images, output_path, opts)
}

fn write_dynamic_images_as_pdf_with_options(
    images: Vec<DynamicImage>,
    output_path: &Path,
    opts: ImageProcessOptions,
) -> Result<usize, PrizelError> {
    if images.is_empty() {
        return Err(PrizelError::InvalidInput(
            "PDF oluşturmak için en az 1 görsel seçilmelidir".to_string(),
        ));
    }

    let engine = EngineId::NativeRust.display_name().to_string();
    let quality = opts.jpeg_quality.clamp(1, 100);

    let mut pages_data: Vec<(u32, u32, f64, f64, Vec<u8>)> = Vec::with_capacity(images.len());
    for raw_img in images {
        let img = downscale_image_if_needed(raw_img, opts.max_width, opts.max_height);
        let rgb = flatten_on_white(&img);
        let width = rgb.width();
        let height = rgb.height();
        if width == 0 || height == 0 {
            return Err(PrizelError::ConversionFailed {
                engine,
                detail: "Görsel boyutları sıfır olamaz".to_string(),
            });
        }

        let mut jpeg_bytes = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut jpeg_bytes, quality);
        encoder
            .encode(rgb.as_raw(), width, height, ExtendedColorType::Rgb8)
            .map_err(|err| PrizelError::ConversionFailed {
                engine: engine.clone(),
                detail: format!("PDF için JPEG verisi üretilemedi: {err}"),
            })?;

        let mut w_pt = (width as f64) * 0.75;
        let mut h_pt = (height as f64) * 0.75;
        let max_dim = w_pt.max(h_pt);
        if max_dim > 1200.0 {
            let scale = 1200.0 / max_dim;
            w_pt *= scale;
            h_pt *= scale;
        }

        pages_data.push((width, height, w_pt, h_pt, jpeg_bytes));
    }

    let mut pdf: Vec<u8> = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let page_count = pages_data.len();
    let mut offsets: Vec<usize> = Vec::with_capacity(3 + page_count * 3);
    offsets.push(0); // object 0 (free)

    // Object 1: Catalog
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    // Object 2: Pages
    let kids: String = (0..page_count)
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect::<Vec<_>>()
        .join(" ");
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!("2 0 obj\n<< /Type /Pages /Kids [{kids}] /Count {page_count} >>\nendobj\n")
            .as_bytes(),
    );

    for (i, (width, height, w_pt, h_pt, jpeg_bytes)) in pages_data.iter().enumerate() {
        let page_obj = 3 + i * 3;
        let img_obj = page_obj + 1;
        let content_obj = page_obj + 2;
        let content_stream = format!("q {w_pt:.2} 0 0 {h_pt:.2} 0 0 cm /Im0 Do Q\n");

        offsets.push(pdf.len());
        pdf.extend_from_slice(
            format!(
                "{page_obj} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w_pt:.2} {h_pt:.2}] /Resources << /XObject << /Im0 {img_obj} 0 R >> >> /Contents {content_obj} 0 R >>\nendobj\n"
            )
            .as_bytes(),
        );

        offsets.push(pdf.len());
        pdf.extend_from_slice(
            format!(
                "{img_obj} 0 obj\n<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                jpeg_bytes.len()
            )
            .as_bytes(),
        );
        pdf.extend_from_slice(jpeg_bytes);
        pdf.extend_from_slice(b"\nendstream\nendobj\n");

        offsets.push(pdf.len());
        pdf.extend_from_slice(
            format!(
                "{content_obj} 0 obj\n<< /Length {} >>\nstream\n{content_stream}endstream\nendobj\n",
                content_stream.len()
            )
            .as_bytes(),
        );
    }

    // xref table (each entry must be exactly 20 bytes)
    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len()).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for &offset in &offsets[1..] {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }

    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
            offsets.len()
        )
        .as_bytes(),
    );

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| PrizelError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }

    std::fs::write(output_path, &pdf).map_err(|source| PrizelError::Io {
        path: output_path.display().to_string(),
        source,
    })?;

    Ok(page_count)
}
