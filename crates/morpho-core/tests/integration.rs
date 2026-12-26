use image::{ImageFormat, Rgba, RgbaImage};
use morpho_core::config::{AppConfig, ConfigStore, ConflictPolicy, MultiPagePdfMode, ThemeMode};
use morpho_core::converter::{convert_file, targets_for, ConversionOptions, ConversionRequest};
use morpho_core::engines::{EngineId, EngineRegistry};
use morpho_core::error::MorphoError;
use morpho_core::format::{detect_from_path, Format};
use morpho_core::history::{HistoryEntry, HistoryStore, MAX_HISTORY_ENTRIES};
use morpho_core::paths::{
    cleanup_stale_temp_dirs_in, resolve_unique_output_path, TempJobDir,
};
use morpho_core::queue::{
    run_parallel_queue, run_sequential_queue, JobItem, JobStatus, QueueController,
};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const TURKISH_SAMPLE_MD: &str = r#"# Türkçe Test Belgesi

Bu belge **ğĞşŞıİöÖüÜçÇ** karakterlerini doğrular.

- Birinci madde: İstanbul, İzmir, Şanlıurfa
- İkinci madde: Çağrı, Öğrenci, Üzüm

| Şehir | Plaka | Not |
| :--- | :--- | :--- |
| İstanbul | 34 | Boğaziçi |
| Eskişehir | 26 | Öğrenci kenti |
"#;

const TURKISH_SAMPLE_TXT: &str = "Türkçe metin testi: ğĞşŞıİöÖüÜçÇ\nİstanbul, İzmir, Şanlıurfa, Çağrı, Öğrenci, Üzüm.\n";

const TURKISH_SAMPLE_HTML: &str = r#"<!DOCTYPE html>
<html lang="tr">
<head><title>Türkçe HTML</title></head>
<body>
<h1>Başlık: ğĞşŞıİöÖüÜçÇ</h1>
<p>İstanbul ve Eskişehir çok güzel şehirlerdir.</p>
<ul><li>Çağrı</li><li>Öğrenci</li></ul>
</body>
</html>
"#;

const TURKISH_CHARS: &[char] = &['ğ', 'Ğ', 'ş', 'Ş', 'ı', 'İ', 'ö', 'Ö', 'ü', 'Ü', 'ç', 'Ç'];

fn write_two_page_pdf(path: &Path) {
    let mut pdf: Vec<u8> = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");
    let mut offsets = vec![0usize];

    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    offsets.push(pdf.len());
    pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n");

    offsets.push(pdf.len());
    pdf.extend_from_slice(b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R >>\nendobj\n");

    offsets.push(pdf.len());
    pdf.extend_from_slice(b"4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 6 0 R >>\nendobj\n");

    let c1 = b"1 0 0 rg 20 20 160 160 re f\n";
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!("5 0 obj\n<< /Length {} >>\nstream\n", c1.len()).as_bytes(),
    );
    pdf.extend_from_slice(c1);
    pdf.extend_from_slice(b"endstream\nendobj\n");

    let c2 = b"0 0 1 rg 20 20 160 160 re f\n";
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!("6 0 obj\n<< /Length {} >>\nstream\n", c2.len()).as_bytes(),
    );
    pdf.extend_from_slice(c2);
    pdf.extend_from_slice(b"endstream\nendobj\n");

    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len()).as_bytes());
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

    fs::write(path, &pdf).unwrap();
}

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("morpho-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("test dir created");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_has_turkish_chars(text: &str, context: &str) {
    for &ch in TURKISH_CHARS {
        assert!(
            text.contains(ch),
            "{context}: eksik Türkçe karakter '{ch}'. Çıktı:\n{text}"
        );
    }
}

fn make_rgba_sample(width: u32, height: u32) -> RgbaImage {
    let mut img = RgbaImage::new(width, height);
    for (x, y, px) in img.enumerate_pixels_mut() {
        // Transparent outer frame, opaque red center
        if x < width / 4 || x >= (width * 3) / 4 || y < height / 4 || y >= (height * 3) / 4 {
            *px = Rgba([0, 0, 0, 0]);
        } else {
            *px = Rgba([220, 40, 40, 255]);
        }
    }
    img
}

#[test]
fn test_unique_output_path_and_temp_cleanup() {
    let dir = TestDir::new();
    let p0 = resolve_unique_output_path(dir.path(), "rapor", "pdf");
    assert_eq!(p0, dir.path().join("rapor.pdf"));
    fs::write(&p0, b"a").unwrap();

    let p1 = resolve_unique_output_path(dir.path(), "rapor", "pdf");
    assert_eq!(p1, dir.path().join("rapor_1.pdf"));
    fs::write(&p1, b"b").unwrap();

    let p2 = resolve_unique_output_path(dir.path(), "rapor", "pdf");
    assert_eq!(p2, dir.path().join("rapor_2.pdf"));

    let job_dir_path = {
        let temp = TempJobDir::new_in(dir.path()).unwrap();
        let root = temp.root().to_path_buf();
        assert!(root.exists());
        assert!(temp.profile_dir().exists());
        assert!(temp.out_dir().exists());
        root
    };
    assert!(!job_dir_path.exists(), "TempJobDir drop sonrası silinmeli");

    let stale = dir.path().join("morpho-job-stale-test");
    fs::create_dir_all(&stale).unwrap();
    let removed = cleanup_stale_temp_dirs_in(dir.path());
    assert_eq!(removed, 1);
    assert!(!stale.exists());
}

#[test]
fn test_targets_matrix_excludes_pdf_to_docx_and_reports_missing_engines() {
    let native = EngineRegistry::native_only();
    let pdf_targets = targets_for(Format::Pdf, &native);
    assert!(
        pdf_targets.iter().all(|t| t.format != Format::Docx),
        "PDF -> DOCX henüz açık olmamalı"
    );
    let png_opt = pdf_targets.iter().find(|t| t.format == Format::Png).unwrap();
    assert!(!png_opt.available);
    assert_eq!(png_opt.unavailable_reason.as_deref(), Some("pdftoppm gerekli"));

    let txt_opt = pdf_targets.iter().find(|t| t.format == Format::Txt).unwrap();
    assert!(txt_opt.available);
    assert_eq!(txt_opt.engine, EngineId::NativeRust);

    let img_targets = targets_for(Format::Png, &native);
    assert!(img_targets.iter().all(|t| t.available && t.engine == EngineId::NativeRust));
    assert!(img_targets.iter().any(|t| t.format == Format::Pdf));
    assert!(img_targets.iter().all(|t| t.format != Format::Png));

    let docx_targets = targets_for(Format::Docx, &native);
    let pdf_opt = docx_targets.iter().find(|t| t.format == Format::Pdf).unwrap();
    assert!(!pdf_opt.available);
    assert_eq!(pdf_opt.unavailable_reason.as_deref(), Some("LibreOffice gerekli"));

    let md_opt = docx_targets.iter().find(|t| t.format == Format::Markdown).unwrap();
    assert!(!md_opt.available);
    assert_eq!(md_opt.unavailable_reason.as_deref(), Some("Pandoc gerekli"));
}

#[test]
fn test_magic_byte_detection_documents_and_images() {
    let dir = TestDir::new();

    // Spoofed PDF containing plain text
    let fake_pdf = dir.path().join("fake.pdf");
    fs::write(&fake_pdf, b"not a real pdf").unwrap();
    assert!(matches!(
        detect_from_path(&fake_pdf),
        Err(MorphoError::UnsupportedFormat { .. })
    ));

    // Random binary file named .txt
    let binary_txt = dir.path().join("binary.txt");
    fs::write(&binary_txt, b"\x7fELF\x00\x01\x02\x03").unwrap();
    assert!(matches!(
        detect_from_path(&binary_txt),
        Err(MorphoError::UnsupportedFormat { .. })
    ));

    // Text file starting with "BM" must NOT be detected as BMP
    let bm_txt = dir.path().join("note.txt");
    fs::write(&bm_txt, b"BM is just text here").unwrap();
    assert_eq!(detect_from_path(&bm_txt).unwrap(), Format::Txt);

    // Corrupted .png with text bytes must be rejected
    let fake_png = dir.path().join("fake.png");
    fs::write(&fake_png, b"not a png").unwrap();
    assert!(matches!(
        detect_from_path(&fake_png),
        Err(MorphoError::UnsupportedFormat { .. })
    ));

    // Valid RTF magic bytes even with wrong extension
    let rtf_as_bin = dir.path().join("doc.dat");
    fs::write(&rtf_as_bin, b"{\\rtf1\\ansi Hello}").unwrap();
    assert_eq!(detect_from_path(&rtf_as_bin).unwrap(), Format::Rtf);

    // Real generated image files detected by magic bytes regardless of extension
    let sample = make_rgba_sample(16, 16);
    for (fmt, img_fmt) in [
        (Format::Png, ImageFormat::Png),
        (Format::Jpg, ImageFormat::Jpeg),
        (Format::Webp, ImageFormat::WebP),
        (Format::Bmp, ImageFormat::Bmp),
        (Format::Tiff, ImageFormat::Tiff),
        (Format::Ico, ImageFormat::Ico),
    ] {
        let p = dir.path().join(format!("img_{}.bin", fmt.extension()));
        let mut file = fs::File::create(&p).unwrap();
        let dyn_img = image::DynamicImage::ImageRgba8(sample.clone());
        let to_save = if fmt == Format::Jpg || fmt == Format::Bmp {
            image::DynamicImage::ImageRgb8(dyn_img.to_rgb8())
        } else {
            dyn_img
        };
        to_save.write_to(&mut file, img_fmt).unwrap();
        assert_eq!(detect_from_path(&p).unwrap(), fmt);
    }
}

#[test]
fn test_config_store_roundtrip_and_sanitization() {
    let dir = TestDir::new();
    let store = ConfigStore::new(dir.path().to_path_buf());

    // Missing file returns defaults
    let def = store.load();
    assert_eq!(def.theme, ThemeMode::Dark);
    assert_eq!(def.conflict_policy, ConflictPolicy::Rename);
    assert_eq!(def.jpeg_quality, 85);

    let custom = AppConfig {
        theme: ThemeMode::Light,
        default_output_dir: Some(dir.path().join("out")),
        conflict_policy: ConflictPolicy::Skip,
        jpeg_quality: 200,
        pdf_render_dpi: 10,
        multi_page_pdf_mode: MultiPagePdfMode::Flat,
        timeout_secs: 9999,
        max_concurrency: 99,
    };
    let saved = store.save(&custom).expect("save config");
    assert_eq!(saved.jpeg_quality, 100);
    assert_eq!(saved.pdf_render_dpi, 72);
    assert_eq!(saved.timeout_secs, 600);
    assert_eq!(saved.max_concurrency, 8);

    let loaded = store.load();
    assert_eq!(loaded, saved);
}

#[test]
fn test_config_backwards_compat_without_max_concurrency() {
    let dir = TestDir::new();
    let legacy_json = r#"{
        "theme": "light",
        "default_output_dir": null,
        "conflict_policy": "rename",
        "jpeg_quality": 90,
        "pdf_render_dpi": 200,
        "multi_page_pdf_mode": "subfolder",
        "timeout_secs": 120
    }"#;
    fs::write(dir.path().join("config.json"), legacy_json).unwrap();
    let store = ConfigStore::new(dir.path().to_path_buf());
    let loaded = store.load();
    assert_eq!(loaded.theme, ThemeMode::Light);
    assert_eq!(loaded.jpeg_quality, 90);
    assert_eq!(loaded.max_concurrency, 4);
}

#[test]
fn test_history_store_append_remove_cap_and_corrupt_fallback() {
    let dir = TestDir::new();
    let store = HistoryStore::new(dir.path().to_path_buf());

    // Corrupt JSON falls back safely to empty list
    fs::write(store.file_path(), b"{invalid json").unwrap();
    assert!(store.load().is_empty());

    // Insert 205 entries; newest stays first and total is capped at MAX_HISTORY_ENTRIES
    let mut last_id = String::new();
    for idx in 0..(MAX_HISTORY_ENTRIES + 5) {
        let entry = HistoryEntry::new(
            dir.path().join(format!("doc_{idx}.md")),
            Format::Markdown,
            Format::Html,
            dir.path().join(format!("doc_{idx}.html")),
            vec![dir.path().join(format!("doc_{idx}.html"))],
            1,
            "Yerleşik Rust".to_string(),
            12,
            100,
        );
        last_id = entry.id.clone();
        store.append(entry).unwrap();
    }

    let entries = store.load();
    assert_eq!(entries.len(), MAX_HISTORY_ENTRIES);
    assert_eq!(entries[0].id, last_id);
    assert_eq!(entries[0].input_name, format!("doc_{}.md", MAX_HISTORY_ENTRIES + 4));

    // Remove newest entry
    let after_remove = store.remove(&last_id).unwrap();
    assert_eq!(after_remove.len(), MAX_HISTORY_ENTRIES - 1);
    assert!(after_remove.iter().all(|e| e.id != last_id));

    // Clear all
    store.clear().unwrap();
    assert!(store.load().is_empty());
}

#[tokio::test]
async fn test_parallel_queue_avoids_filename_collisions() {
    let dir = TestDir::new();
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).unwrap();

    let mut items = Vec::new();
    for idx in 0..4 {
        let sub = dir.path().join(format!("src_{idx}"));
        fs::create_dir_all(&sub).unwrap();
        let md = sub.join("rapor.md");
        fs::write(&md, format!("# Rapor {idx}\n\nİçerik ğĞşŞıİöÖüÜçÇ\n")).unwrap();
        items.push(JobItem {
            id: format!("job-{idx}"),
            input_path: md,
            target_format: Format::Html,
            options: None,
        });
    }

    let engines = Arc::new(EngineRegistry::native_only());
    let controller = QueueController::new();
    let mut completed_paths = Vec::new();

    run_parallel_queue(
        items,
        Some(out_dir.clone()),
        ConversionOptions::default(),
        engines,
        Duration::from_secs(30),
        4,
        &controller,
        |update| {
            if let JobStatus::Completed { output_path, .. } = update.status {
                completed_paths.push(output_path);
            }
        },
    )
    .await;

    assert_eq!(completed_paths.len(), 4);
    let unique: HashSet<PathBuf> = completed_paths.into_iter().collect();
    assert_eq!(unique.len(), 4, "4 paralel işin çıktıları çakışmamalı");
    assert!(out_dir.join("rapor.html").exists());
    assert!(out_dir.join("rapor_1.html").exists());
    assert!(out_dir.join("rapor_2.html").exists());
    assert!(out_dir.join("rapor_3.html").exists());
}

#[tokio::test]
async fn test_parallel_queue_individual_job_cancellation() {
    let dir = TestDir::new();
    let mut items = Vec::new();
    for idx in 0..3 {
        let md = dir.path().join(format!("file_{idx}.md"));
        fs::write(&md, TURKISH_SAMPLE_MD).unwrap();
        items.push(JobItem {
            id: format!("j-{idx}"),
            input_path: md,
            target_format: Format::Html,
            options: None,
        });
    }

    let engines = Arc::new(EngineRegistry::native_only());
    let controller = QueueController::new();
    // Pre-register and cancel only j-1
    controller.register_job("j-1").cancel();

    let mut cancelled = Vec::new();
    let mut completed = Vec::new();

    run_parallel_queue(
        items,
        Some(dir.path().to_path_buf()),
        ConversionOptions::default(),
        engines,
        Duration::from_secs(30),
        3,
        &controller,
        |update| match update.status {
            JobStatus::Cancelled => cancelled.push(update.job_id),
            JobStatus::Completed { .. } => completed.push(update.job_id),
            _ => {}
        },
    )
    .await;

    assert_eq!(cancelled, vec!["j-1".to_string()]);
    assert_eq!(completed.len(), 2);
}

#[test]
fn test_thumbnail_data_url_generation() {
    let dir = TestDir::new();
    let png_path = dir.path().join("thumb.png");
    let tiff_path = dir.path().join("thumb.tiff");
    let sample = make_rgba_sample(160, 100);
    sample.save_with_format(&png_path, ImageFormat::Png).unwrap();
    sample.save_with_format(&tiff_path, ImageFormat::Tiff).unwrap();

    for path in [&png_path, &tiff_path] {
        let data_url = morpho_core::image_conv::generate_thumbnail_data_url(path, 96)
            .expect("thumbnail üretilmeli");
        assert!(data_url.starts_with("data:image/png;base64,"));
        assert!(data_url.len() > 64);
    }
}

#[tokio::test]
async fn test_transparent_png_to_jpg_and_large_png_to_ico() {
    let dir = TestDir::new();
    let engines = EngineRegistry::native_only();

    // Transparent RGBA PNG -> JPG should composite over white, not black
    let rgba_path = dir.path().join("transparent.png");
    make_rgba_sample(64, 64)
        .save_with_format(&rgba_path, ImageFormat::Png)
        .unwrap();

    let jpg_res = convert_file(
        &ConversionRequest {
            input_path: rgba_path,
            target_format: Format::Jpg,
            output_dir: Some(dir.path().to_path_buf()),
            options: ConversionOptions {
                jpeg_quality: 95,
                ..ConversionOptions::default()
            },
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("PNG -> JPG");
    let jpg_img = image::open(&jpg_res.output_path).unwrap().to_rgb8();
    let corner = jpg_img.get_pixel(2, 2);
    assert!(
        corner[0] > 245 && corner[1] > 245 && corner[2] > 245,
        "Şeffaf köşe beyaz olmalı, gelen RGB: {corner:?}"
    );
    let center = jpg_img.get_pixel(32, 32);
    assert!(
        center[0] > 180 && center[1] < 80,
        "Kırmızı merkez korunmalı, gelen RGB: {center:?}"
    );

    // 1000x500 PNG -> ICO auto-resizes to <=256 keeping ~2:1 aspect ratio
    let wide_path = dir.path().join("wide.png");
    make_rgba_sample(1000, 500)
        .save_with_format(&wide_path, ImageFormat::Png)
        .unwrap();

    let ico_res = convert_file(
        &ConversionRequest {
            input_path: wide_path,
            target_format: Format::Ico,
            output_dir: Some(dir.path().to_path_buf()),
            options: ConversionOptions::default(),
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("PNG -> ICO");
    let ico_img = image::open(&ico_res.output_path).unwrap();
    assert!(ico_img.width() <= 256 && ico_img.height() <= 256);
    assert_eq!(ico_img.width(), 256);
    assert_eq!(ico_img.height(), 128);
}

#[tokio::test]
async fn test_pre_cancelled_conversion_returns_cancelled() {
    let dir = TestDir::new();
    let md_path = dir.path().join("cancel.md");
    fs::write(&md_path, TURKISH_SAMPLE_MD).unwrap();

    let engines = EngineRegistry::native_only();
    let cancel = CancellationToken::new();
    cancel.cancel();

    let req = ConversionRequest {
        input_path: md_path,
        target_format: Format::Html,
        output_dir: Some(dir.path().to_path_buf()),
        options: ConversionOptions::default(),
    };
    let res = convert_file(&req, &engines, Duration::from_secs(30), cancel).await;
    assert!(matches!(res, Err(MorphoError::Cancelled)));
}

#[tokio::test]
async fn test_native_markdown_html_and_conflict_policies() {
    let dir = TestDir::new();
    let engines = EngineRegistry::native_only();

    let md_path = dir.path().join("sample_tr.md");
    fs::write(&md_path, TURKISH_SAMPLE_MD).unwrap();

    let html_res = convert_file(
        &ConversionRequest {
            input_path: md_path.clone(),
            target_format: Format::Html,
            output_dir: Some(dir.path().to_path_buf()),
            options: ConversionOptions::default(),
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("MD -> HTML");
    let html_content = fs::read_to_string(&html_res.output_path).unwrap();
    assert!(html_content.contains("<meta charset=\"utf-8\""));
    assert!(html_content.contains("<table>"));
    assert_has_turkish_chars(&html_content, "MD -> HTML");

    // Skip policy returns FileAlreadyExists
    let skip_res = convert_file(
        &ConversionRequest {
            input_path: md_path.clone(),
            target_format: Format::Html,
            output_dir: Some(dir.path().to_path_buf()),
            options: ConversionOptions {
                conflict_policy: ConflictPolicy::Skip,
                ..ConversionOptions::default()
            },
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await;
    assert!(matches!(skip_res, Err(MorphoError::FileAlreadyExists { .. })));

    // Overwrite policy reuses same filename
    let overwrite_res = convert_file(
        &ConversionRequest {
            input_path: md_path.clone(),
            target_format: Format::Html,
            output_dir: Some(dir.path().to_path_buf()),
            options: ConversionOptions {
                conflict_policy: ConflictPolicy::Overwrite,
                ..ConversionOptions::default()
            },
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("MD -> HTML overwrite");
    assert_eq!(overwrite_res.output_path, html_res.output_path);

    let md_txt_res = convert_file(
        &ConversionRequest {
            input_path: md_path,
            target_format: Format::Txt,
            output_dir: Some(dir.path().to_path_buf()),
            options: ConversionOptions::default(),
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("MD -> TXT");
    let md_txt = fs::read_to_string(&md_txt_res.output_path).unwrap();
    assert_has_turkish_chars(&md_txt, "MD -> TXT");

    let html_no_meta = dir.path().join("no_meta.html");
    fs::write(&html_no_meta, TURKISH_SAMPLE_HTML).unwrap();
    let html_txt_res = convert_file(
        &ConversionRequest {
            input_path: html_no_meta,
            target_format: Format::Txt,
            output_dir: Some(dir.path().to_path_buf()),
            options: ConversionOptions::default(),
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("HTML -> TXT");
    let html_txt = fs::read_to_string(&html_txt_res.output_path).unwrap();
    assert_has_turkish_chars(&html_txt, "HTML -> TXT");
    assert!(!html_txt.contains("<h1>"));
}

#[cfg(feature = "external-tools")]
#[tokio::test]
async fn test_full_beta_matrix_documents_images_and_multipage_pdf() {
    let engines = EngineRegistry::detect_all();
    assert!(engines.is_available(EngineId::LibreOffice), "LibreOffice kurulu olmalı");
    assert!(engines.is_available(EngineId::Pandoc), "Pandoc kurulu olmalı");
    assert!(engines.is_available(EngineId::PdfToText), "pdftotext kurulu olmalı");
    assert!(engines.is_available(EngineId::PdfToPpm), "pdftoppm kurulu olmalı");

    let dir = TestDir::new();
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let timeout = Duration::from_secs(120);
    let opts = ConversionOptions::default();

    // Image chain: PNG -> WebP -> BMP -> TIFF -> JPG -> PDF -> PNG (pdftoppm)
    let start_png = dir.path().join("chain.png");
    make_rgba_sample(120, 80)
        .save_with_format(&start_png, ImageFormat::Png)
        .unwrap();

    let mut cur = start_png;
    for target in [
        Format::Webp,
        Format::Bmp,
        Format::Tiff,
        Format::Jpg,
        Format::Pdf,
    ] {
        let res = convert_file(
            &ConversionRequest {
                input_path: cur,
                target_format: target,
                output_dir: Some(out_dir.clone()),
                options: opts.clone(),
            },
            &engines,
            timeout,
            CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|e| panic!("Görsel zinciri -> {target} başarısız: {e}"));
        assert_eq!(detect_from_path(&res.output_path).unwrap(), target);
        cur = res.output_path;
    }

    // PDF (1 page from image) -> PNG via pdftoppm
    let single_page_png = convert_file(
        &ConversionRequest {
            input_path: cur.clone(),
            target_format: Format::Png,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("1-page PDF -> PNG");
    assert_eq!(single_page_png.output_count, 1);
    assert_eq!(detect_from_path(&single_page_png.output_path).unwrap(), Format::Png);

    // PDF (1 page from image) -> JPG via pdftoppm (-jpegopt quality=...)
    let single_page_jpg = convert_file(
        &ConversionRequest {
            input_path: cur,
            target_format: Format::Jpg,
            output_dir: Some(out_dir.clone()),
            options: ConversionOptions {
                jpeg_quality: 80,
                pdf_render_dpi: 100,
                ..opts.clone()
            },
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("1-page PDF -> JPG");
    assert_eq!(single_page_jpg.output_count, 1);
    assert_eq!(detect_from_path(&single_page_jpg.output_path).unwrap(), Format::Jpg);

    // Multi-page PDF -> PNG (Subfolder and Flat modes)
    let multi_pdf_path = dir.path().join("cok_sayfa.pdf");
    write_two_page_pdf(&multi_pdf_path);

    let subfolder_res = convert_file(
        &ConversionRequest {
            input_path: multi_pdf_path.clone(),
            target_format: Format::Png,
            output_dir: Some(out_dir.clone()),
            options: ConversionOptions {
                multi_page_pdf_mode: MultiPagePdfMode::Subfolder,
                pdf_render_dpi: 100,
                ..opts.clone()
            },
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("Multi-page PDF -> PNG subfolder");
    assert_eq!(subfolder_res.output_count, 2, "2 sayfa üretilmeli");
    assert!(subfolder_res.output_path.is_dir());
    assert!(subfolder_res.output_files[0].ends_with("sayfa_01.png"));
    assert!(subfolder_res.output_files[1].ends_with("sayfa_02.png"));

    let flat_dir = dir.path().join("flat");
    fs::create_dir_all(&flat_dir).unwrap();
    let flat_res = convert_file(
        &ConversionRequest {
            input_path: multi_pdf_path,
            target_format: Format::Png,
            output_dir: Some(flat_dir),
            options: ConversionOptions {
                multi_page_pdf_mode: MultiPagePdfMode::Flat,
                pdf_render_dpi: 100,
                ..opts.clone()
            },
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("Multi-page PDF -> PNG flat");
    assert_eq!(flat_res.output_count, 2);
    assert!(flat_res.output_files[0].ends_with("cok_sayfa_sayfa_01.png"));

    // Document matrix sanity check (Turkish Unicode round-trip)
    let md_path = dir.path().join("tr_ornek.md");
    fs::write(&md_path, TURKISH_SAMPLE_MD).unwrap();
    let txt_path = dir.path().join("tr_metin.txt");
    fs::write(&txt_path, TURKISH_SAMPLE_TXT).unwrap();
    let html_path = dir.path().join("tr_sayfa.html");
    fs::write(&html_path, TURKISH_SAMPLE_HTML).unwrap();

    let md_docx = convert_file(
        &ConversionRequest {
            input_path: md_path.clone(),
            target_format: Format::Docx,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("MD -> DOCX");
    assert_eq!(detect_from_path(&md_docx.output_path).unwrap(), Format::Docx);

    let md_pdf = convert_file(
        &ConversionRequest {
            input_path: md_path.clone(),
            target_format: Format::Pdf,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("MD -> PDF");
    let pdf_txt = convert_file(
        &ConversionRequest {
            input_path: md_pdf.output_path,
            target_format: Format::Txt,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("MD -> PDF -> TXT");
    assert_has_turkish_chars(&fs::read_to_string(&pdf_txt.output_path).unwrap(), "MD -> PDF -> TXT");

    for target in [Format::Pdf, Format::Odt, Format::Rtf, Format::Markdown, Format::Html, Format::Txt] {
        let res = convert_file(
            &ConversionRequest {
                input_path: md_docx.output_path.clone(),
                target_format: target,
                output_dir: Some(out_dir.clone()),
                options: opts.clone(),
            },
            &engines,
            timeout,
            CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|e| panic!("DOCX -> {target} başarısız: {e}"));
        assert_eq!(detect_from_path(&res.output_path).unwrap(), target);
        if matches!(target, Format::Markdown | Format::Html | Format::Txt) {
            assert_has_turkish_chars(&fs::read_to_string(&res.output_path).unwrap(), &format!("DOCX -> {target}"));
        }
    }

    let txt_pdf = convert_file(
        &ConversionRequest {
            input_path: txt_path,
            target_format: Format::Pdf,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("TXT -> PDF");
    let txt_back = convert_file(
        &ConversionRequest {
            input_path: txt_pdf.output_path,
            target_format: Format::Txt,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("TXT -> PDF -> TXT");
    assert_has_turkish_chars(&fs::read_to_string(&txt_back.output_path).unwrap(), "TXT -> PDF -> TXT");

    let html_pdf = convert_file(
        &ConversionRequest {
            input_path: html_path,
            target_format: Format::Pdf,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("HTML -> PDF");
    assert_eq!(detect_from_path(&html_pdf.output_path).unwrap(), Format::Pdf);

    // Sequential queue test (collision rename)
    let mut updates = Vec::new();
    let items = vec![
        JobItem {
            id: "1".to_string(),
            input_path: md_path.clone(),
            target_format: Format::Html,
            options: None,
        },
        JobItem {
            id: "2".to_string(),
            input_path: md_path,
            target_format: Format::Html,
            options: None,
        },
    ];
    let controller = QueueController::new();
    run_sequential_queue(items, Some(out_dir), opts, &engines, timeout, &controller, |u| {
        updates.push(u);
    })
    .await;

    let completed: Vec<PathBuf> = updates
        .iter()
        .filter_map(|u| match &u.status {
            JobStatus::Completed { output_path, .. } => Some(output_path.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(completed.len(), 2);
    assert_ne!(completed[0], completed[1]);
}
