use crate::engines::EngineId;
use crate::error::MorphoError;
use crate::format::Format;
use base64::Engine as _;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ExtendedColorType, ImageDecoder, ImageFormat, ImageReader, Rgb, RgbImage};
use std::fs::File;
use std::io::{BufWriter, Cursor, Write};
use std::path::Path;

/// Generates a compact PNG data URL thumbnail preserving transparency and EXIF orientation.
pub fn generate_thumbnail_data_url(path: &Path, max_dim: u32) -> Result<String, MorphoError> {
    let img = load_image_with_exif(path)?;
    let size = max_dim.clamp(16, 256);
    let thumb = img.thumbnail(size, size);
    let mut buf = Vec::new();
    thumb
        .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
        .map_err(|err| MorphoError::ConversionFailed {
            engine: EngineId::NativeRust.display_name().to_string(),
            detail: format!("Önizleme üretilemedi: {err}"),
        })?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&buf)
    ))
}

pub fn load_image_with_exif(path: &Path) -> Result<DynamicImage, MorphoError> {
    let reader = ImageReader::open(path)
        .map_err(|source| MorphoError::Io {
            path: path.display().to_string(),
            source,
        })?
        .with_guessed_format()
        .map_err(|source| MorphoError::Io {
            path: path.display().to_string(),
            source,
        })?;

    let mut decoder = reader.into_decoder().map_err(|err| MorphoError::ConversionFailed {
        engine: EngineId::NativeRust.display_name().to_string(),
        detail: format!("Görsel okunamadı: {err}"),
    })?;

    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(|err| {
        MorphoError::ConversionFailed {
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

pub fn convert_image_sync(
    input: &Path,
    target: Format,
    staged_out: &Path,
    jpeg_quality: u8,
) -> Result<(), MorphoError> {
    let img = load_image_with_exif(input)?;
    let quality = jpeg_quality.clamp(1, 100);
    let engine = EngineId::NativeRust.display_name().to_string();

    match target {
        Format::Png => {
            img.save_with_format(staged_out, ImageFormat::Png)
                .map_err(|err| MorphoError::ConversionFailed {
                    engine,
                    detail: format!("PNG kaydedilemedi: {err}"),
                })?;
        }
        Format::Jpg => {
            let rgb = flatten_on_white(&img);
            let file = File::create(staged_out).map_err(|source| MorphoError::Io {
                path: staged_out.display().to_string(),
                source,
            })?;
            let mut writer = BufWriter::new(file);
            let mut encoder = JpegEncoder::new_with_quality(&mut writer, quality);
            encoder
                .encode(rgb.as_raw(), rgb.width(), rgb.height(), ExtendedColorType::Rgb8)
                .map_err(|err| MorphoError::ConversionFailed {
                    engine,
                    detail: format!("JPG kodlanamadı: {err}"),
                })?;
            writer.flush().map_err(|source| MorphoError::Io {
                path: staged_out.display().to_string(),
                source,
            })?;
        }
        Format::Webp => {
            // Pure-Rust image-webp encodes lossless WebP (no C/libwebp dependency).
            img.save_with_format(staged_out, ImageFormat::WebP)
                .map_err(|err| MorphoError::ConversionFailed {
                    engine,
                    detail: format!("WebP kaydedilemedi: {err}"),
                })?;
        }
        Format::Bmp => {
            let rgb = flatten_on_white(&img);
            DynamicImage::ImageRgb8(rgb)
                .save_with_format(staged_out, ImageFormat::Bmp)
                .map_err(|err| MorphoError::ConversionFailed {
                    engine,
                    detail: format!("BMP kaydedilemedi: {err}"),
                })?;
        }
        Format::Tiff => {
            img.save_with_format(staged_out, ImageFormat::Tiff)
                .map_err(|err| MorphoError::ConversionFailed {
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
                .map_err(|err| MorphoError::ConversionFailed {
                    engine,
                    detail: format!("ICO kaydedilemedi: {err}"),
                })?;
        }
        Format::Pdf => {
            write_image_as_single_page_pdf(&img, staged_out, quality)?;
        }
        _ => {
            return Err(MorphoError::InvalidInput(format!(
                "Görsel motoru bu hedef formatı desteklemiyor: {}",
                target.label()
            )));
        }
    }

    Ok(())
}

/// Writes a single-page PDF 1.4 wrapping an RGB JPEG XObject (DCTDecode).
/// Pure Rust, zero external tools, works identically on desktop and mobile.
fn write_image_as_single_page_pdf(
    img: &DynamicImage,
    staged_out: &Path,
    jpeg_quality: u8,
) -> Result<(), MorphoError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let rgb = flatten_on_white(img);
    let width = rgb.width();
    let height = rgb.height();
    if width == 0 || height == 0 {
        return Err(MorphoError::ConversionFailed {
            engine,
            detail: "Görsel boyutları sıfır olamaz".to_string(),
        });
    }

    let mut jpeg_bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut jpeg_bytes, jpeg_quality.clamp(1, 100));
    encoder
        .encode(rgb.as_raw(), width, height, ExtendedColorType::Rgb8)
        .map_err(|err| MorphoError::ConversionFailed {
            engine,
            detail: format!("PDF için JPEG verisi üretilemedi: {err}"),
        })?;

    // Map pixel size at 96 DPI -> PDF points (72 pt/in), capping huge pages at 1200 pt
    // while keeping full embedded pixel resolution.
    let mut w_pt = (width as f64) * 0.75;
    let mut h_pt = (height as f64) * 0.75;
    let max_dim = w_pt.max(h_pt);
    if max_dim > 1200.0 {
        let scale = 1200.0 / max_dim;
        w_pt *= scale;
        h_pt *= scale;
    }

    let content_stream = format!("q {w_pt:.2} 0 0 {h_pt:.2} 0 0 cm /Im0 Do Q\n");
    let mut pdf: Vec<u8> = Vec::with_capacity(jpeg_bytes.len() + 1024);
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets: Vec<usize> = Vec::with_capacity(6);
    offsets.push(0); // object 0 (free)

    // Object 1: Catalog
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    // Object 2: Pages
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");

    // Object 3: Page
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!(
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w_pt:.2} {h_pt:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>\nendobj\n"
        )
        .as_bytes(),
    );

    // Object 4: Image XObject
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!(
            "4 0 obj\n<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpeg_bytes.len()
        )
        .as_bytes(),
    );
    pdf.extend_from_slice(&jpeg_bytes);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");

    // Object 5: Content stream
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!(
            "5 0 obj\n<< /Length {} >>\nstream\n{content_stream}endstream\nendobj\n",
            content_stream.len()
        )
        .as_bytes(),
    );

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

    std::fs::write(staged_out, &pdf).map_err(|source| MorphoError::Io {
        path: staged_out.display().to_string(),
        source,
    })
}
