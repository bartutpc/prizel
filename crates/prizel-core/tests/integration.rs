use image::{ImageFormat, Rgba, RgbaImage};
use prizel_core::config::{
    AppConfig, ConfigStore, ConflictPolicy, Language, MultiPagePdfMode, ThemeMode, VideoQuality,
    VideoResolution,
};
use prizel_core::converter::{
    convert_file, convert_file_with_hooks, targets_for, ConversionOptions, ConversionRequest,
};
use prizel_core::engines::{EngineId, EngineRegistry};
use prizel_core::error::{ErrorPayload, PrizelError};
use prizel_core::format::{clean_file_stem, detect_from_path, Format};
use prizel_core::history::{HistoryEntry, HistoryStore, MAX_HISTORY_ENTRIES};
use prizel_core::image_conv::write_images_as_pdf;
use prizel_core::paths::{
    cleanup_stale_temp_dirs_in, resolve_unique_output_path, TempJobDir,
};
use prizel_core::pdf_tools::{
    merge_pdfs_sync, parse_page_ranges, pdf_page_count, split_pdf_all_pages_sync,
    split_pdf_extract_range_sync,
};
use prizel_core::queue::{
    run_parallel_queue, run_sequential_queue, JobItem, JobStatus, QueueController,
};
use std::collections::HashSet;
use std::fs;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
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
        let dir = std::env::temp_dir().join(format!("prizel-test-{}", Uuid::new_v4()));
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

    let stale = dir.path().join("prizel-job-stale-test");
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
    assert!(img_targets
        .iter()
        .filter(|t| t.format != Format::Avif)
        .all(|t| t.available && t.engine == EngineId::NativeRust));
    let avif_opt = img_targets.iter().find(|t| t.format == Format::Avif).unwrap();
    assert!(!avif_opt.available);
    assert_eq!(avif_opt.engine, EngineId::AvifEnc);
    assert_eq!(avif_opt.unavailable_reason.as_deref(), Some("avifenc gerekli"));
    assert!(img_targets.iter().any(|t| t.format == Format::Pdf));
    assert_eq!(
        img_targets.last().map(|t| (t.format, t.available)),
        Some((Format::Png, true))
    );

    let jpg_targets = targets_for(Format::Jpg, &native);
    assert_eq!(
        jpg_targets.last().map(|t| (t.format, t.available)),
        Some((Format::Jpg, true))
    );

    let webp_targets = targets_for(Format::Webp, &native);
    assert!(webp_targets.iter().all(|t| t.format != Format::Webp));

    let mp4_targets = targets_for(Format::Mp4, &native);
    let mp4_same = mp4_targets.iter().find(|t| t.format == Format::Mp4).unwrap();
    assert_eq!(mp4_same.engine, EngineId::Ffmpeg);
    assert_ne!(mp4_targets[0].format, Format::Mp4);

    let mkv_targets = targets_for(Format::Mkv, &native);
    assert!(mkv_targets.iter().all(|t| t.format != Format::Mkv));

    let docx_targets = targets_for(Format::Docx, &native);
    assert!(docx_targets.iter().all(|t| t.format != Format::Docx));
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
        Err(PrizelError::UnsupportedFormat { .. })
    ));

    // Random binary file named .txt
    let binary_txt = dir.path().join("binary.txt");
    fs::write(&binary_txt, b"\x7fELF\x00\x01\x02\x03").unwrap();
    assert!(matches!(
        detect_from_path(&binary_txt),
        Err(PrizelError::UnsupportedFormat { .. })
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
        Err(PrizelError::UnsupportedFormat { .. })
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
    assert_eq!(def.language, Language::Auto);
    assert_eq!(def.theme, ThemeMode::Dark);
    assert_eq!(def.conflict_policy, ConflictPolicy::Rename);
    assert_eq!(def.jpeg_quality, 85);
    assert_eq!(def.video_resolution, VideoResolution::Original);
    assert!(!def.mute_audio);
    assert!(def.preserve_folder_structure);
    assert_eq!(def.image_max_width, None);
    assert_eq!(def.image_max_height, None);
    assert!(!def.strip_metadata);

    let custom = AppConfig {
        language: Language::De,
        theme: ThemeMode::Light,
        default_output_dir: Some(dir.path().join("out")),
        conflict_policy: ConflictPolicy::Skip,
        jpeg_quality: 200,
        pdf_render_dpi: 10,
        multi_page_pdf_mode: MultiPagePdfMode::Flat,
        timeout_secs: 9999,
        max_concurrency: 99,
        audio_bitrate_kbps: 999,
        video_quality: VideoQuality::High,
        video_resolution: VideoResolution::P720,
        mute_audio: true,
        preserve_folder_structure: false,
        image_max_width: Some(5),
        image_max_height: Some(99999),
        strip_metadata: true,
    };
    let saved = store.save(&custom).expect("save config");
    assert_eq!(saved.jpeg_quality, 100);
    assert_eq!(saved.pdf_render_dpi, 72);
    assert_eq!(saved.timeout_secs, 3600);
    assert_eq!(saved.max_concurrency, 8);
    assert_eq!(saved.audio_bitrate_kbps, 320);
    assert_eq!(saved.video_quality, VideoQuality::High);
    assert_eq!(saved.video_resolution, VideoResolution::P720);
    assert!(saved.mute_audio);
    assert!(!saved.preserve_folder_structure);
    assert_eq!(saved.image_max_width, Some(16));
    assert_eq!(saved.image_max_height, Some(16384));
    assert!(saved.strip_metadata);

    let zero_dims = AppConfig {
        image_max_width: Some(0),
        image_max_height: Some(0),
        ..saved.clone()
    }
    .sanitized();
    assert_eq!(zero_dims.image_max_width, None);
    assert_eq!(zero_dims.image_max_height, None);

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
    assert_eq!(loaded.video_resolution, VideoResolution::Original);
    assert!(!loaded.mute_audio);
    assert!(loaded.preserve_folder_structure);
    assert_eq!(loaded.image_max_width, None);
    assert_eq!(loaded.image_max_height, None);
    assert!(!loaded.strip_metadata);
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
            relative_dir: None,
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
            relative_dir: None,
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
        let data_url = prizel_core::image_conv::generate_thumbnail_data_url(path, 96)
            .expect("thumbnail üretilmeli");
        assert!(data_url.starts_with("data:image/png;base64,"));
        assert!(data_url.len() > 64);
    }
}

#[tokio::test]
async fn test_data_conversions_json_yaml_toml_csv() {
    let dir = TestDir::new();
    let engines = EngineRegistry::native_only();
    let opts = ConversionOptions::default();

    let csv_path = dir.path().join("sehirler.csv");
    fs::write(
        &csv_path,
        "sehir,plaka,aktif,not\nİstanbul,34,true,Boğaziçi\nEskişehir,26,false,Öğrenci kenti\n",
    )
    .unwrap();

    // CSV -> JSON -> YAML -> TOML -> CSV
    let mut cur = csv_path;
    for target in [Format::Json, Format::Yaml, Format::Toml, Format::Csv] {
        let res = convert_file(
            &ConversionRequest {
                input_path: cur,
                target_format: target,
                output_dir: Some(dir.path().to_path_buf()),
                options: opts.clone(),
            },
            &engines,
            Duration::from_secs(30),
            CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|e| panic!("Veri zinciri -> {target} başarısız: {e}"));
        cur = res.output_path;
    }

    let final_csv = fs::read_to_string(&cur).unwrap();
    assert!(final_csv.contains("İstanbul"));
    assert!(final_csv.contains("Eskişehir"));
    assert!(final_csv.contains("Boğaziçi"));
    assert!(final_csv.contains("Öğrenci kenti"));

    // JSON with nulls and root array must convert cleanly to TOML
    let null_json = dir.path().join("nulls.json");
    fs::write(
        &null_json,
        r#"[{"ad":"Çağrı","bos":null,"puan":10},{"ad":"Üzüm","bos":"var","puan":20}]"#,
    )
    .unwrap();
    let toml_res = convert_file(
        &ConversionRequest {
            input_path: null_json,
            target_format: Format::Toml,
            output_dir: Some(dir.path().to_path_buf()),
            options: opts,
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("null içeren JSON -> TOML");
    let toml_text = fs::read_to_string(&toml_res.output_path).unwrap();
    assert!(toml_text.contains("Çağrı"));
    assert!(toml_text.contains("items"));
}

#[tokio::test]
async fn test_archive_conversions_zip_and_targz() {
    let dir = TestDir::new();
    let engines = EngineRegistry::native_only();
    let opts = ConversionOptions::default();

    let zip_path = dir.path().join("yedek.zip");
    {
        let file = fs::File::create(&zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options =
            zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.add_directory("klasor/", options).unwrap();
        zip.start_file("klasor/not.txt", options).unwrap();
        zip.write_all("Türkçe arşiv testi ğĞşŞıİöÖüÜçÇ".as_bytes()).unwrap();
        zip.finish().unwrap();
    }

    assert_eq!(detect_from_path(&zip_path).unwrap(), Format::Zip);

    // ZIP -> TAR.GZ
    let targz_res = convert_file(
        &ConversionRequest {
            input_path: zip_path,
            target_format: Format::TarGz,
            output_dir: Some(dir.path().to_path_buf()),
            options: opts.clone(),
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("ZIP -> TAR.GZ");
    assert_eq!(detect_from_path(&targz_res.output_path).unwrap(), Format::TarGz);
    assert_eq!(clean_file_stem(&targz_res.output_path), "yedek");
    assert!(targz_res.output_path.ends_with("yedek.tar.gz"));

    // TAR.GZ -> ZIP
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let zip_back = convert_file(
        &ConversionRequest {
            input_path: targz_res.output_path,
            target_format: Format::Zip,
            output_dir: Some(out_dir),
            options: opts,
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("TAR.GZ -> ZIP");
    assert_eq!(detect_from_path(&zip_back.output_path).unwrap(), Format::Zip);
    assert!(zip_back.output_path.ends_with("yedek.zip"));

    let mut archive = zip::ZipArchive::new(fs::File::open(&zip_back.output_path).unwrap()).unwrap();
    let mut note = archive.by_name("klasor/not.txt").expect("dosya arşivde olmalı");
    let mut content = String::new();
    note.read_to_string(&mut content).unwrap();
    assert_eq!(content, "Türkçe arşiv testi ğĞşŞıİöÖüÜçÇ");
}

#[test]
fn test_pdf_tools_merge_split_and_images_to_pdf() {
    let dir = TestDir::new();

    // Parse ranges validation
    assert_eq!(parse_page_ranges("1-3, 5", 6).unwrap(), vec![1, 2, 3, 5]);
    assert!(parse_page_ranges("0", 5).is_err());
    assert!(parse_page_ranges("4-2", 5).is_err());
    assert!(parse_page_ranges("6", 5).is_err());
    assert!(parse_page_ranges("", 5).is_err());

    // Multi-image -> single 3-page PDF
    let mut imgs = Vec::new();
    for i in 0..3 {
        let p = dir.path().join(format!("img_{i}.png"));
        make_rgba_sample(80 + i * 10, 60).save_with_format(&p, ImageFormat::Png).unwrap();
        imgs.push(p);
    }
    let img_pdf = dir.path().join("galeri.pdf");
    let pages = write_images_as_pdf(&imgs, &img_pdf, 85).expect("3 görsel -> PDF");
    assert_eq!(pages, 3);
    assert_eq!(pdf_page_count(&img_pdf).unwrap(), 3);

    // Merge with another 2-page PDF -> 5 pages
    let two_page = dir.path().join("iki.pdf");
    write_two_page_pdf(&two_page);
    let merged = dir.path().join("birlesik.pdf");
    let merged_pages = merge_pdfs_sync(&[img_pdf.clone(), two_page], &merged).expect("PDF birleştir");
    assert_eq!(merged_pages, 5);
    assert_eq!(pdf_page_count(&merged).unwrap(), 5);

    // Split range ("1, 3-4") -> 3 pages
    let extracted = dir.path().join("secilen.pdf");
    let extracted_pages =
        split_pdf_extract_range_sync(&merged, &parse_page_ranges("1, 3-4", 5).unwrap(), &extracted)
            .expect("aralık çıkar");
    assert_eq!(extracted_pages, 3);
    assert_eq!(pdf_page_count(&extracted).unwrap(), 3);

    // Split all pages into subfolder -> 3 files
    let (subfolder, created) =
        split_pdf_all_pages_sync(&img_pdf, dir.path(), "galeri", ConflictPolicy::Rename)
            .expect("tüm sayfaları böl");
    assert!(subfolder.is_dir());
    assert!(
        subfolder
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.starts_with("galeri_pages")),
        "beklenen klasör adı galeri_pages*, gelen: {}",
        subfolder.display()
    );
    assert_eq!(created.len(), 3);
    assert!(created[0].ends_with("page_01.pdf"));
    assert_eq!(pdf_page_count(&created[2]).unwrap(), 1);
}

#[cfg(feature = "external-tools")]
#[tokio::test]
async fn test_ffmpeg_media_matrix_and_real_progress() {
    let engines = EngineRegistry::detect_all();
    assert!(engines.is_available(EngineId::Ffmpeg), "FFmpeg kurulu olmalı");
    assert!(engines.is_available(EngineId::Ffprobe), "ffprobe kurulu olmalı");

    let dir = TestDir::new();
    let out_dir = dir.path().join("media_out");
    fs::create_dir_all(&out_dir).unwrap();
    let timeout = Duration::from_secs(120);
    let opts = ConversionOptions::default();

    // Generate synthetic 1.5s MP4 with ODD dimensions (161x121) + stereo sine audio
    let src_mp4 = dir.path().join("odd_sample.mp4");
    let status = std::process::Command::new(engines.path_of(EngineId::Ffmpeg).unwrap())
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=161x121:d=1.5:r=24",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1.5",
            "-vf",
            "scale=trunc(iw/2)*2:trunc(ih/2)*2",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&src_mp4)
        .status()
        .expect("sentetik test videosu üretilmeli");
    assert!(status.success());
    assert_eq!(detect_from_path(&src_mp4).unwrap(), Format::Mp4);

    // MP4 -> MKV with progress callback
    let seen_progress: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen_progress);
    let mkv_res = convert_file_with_hooks(
        &ConversionRequest {
            input_path: src_mp4.clone(),
            target_format: Format::Mkv,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
        None,
        Some(Arc::new(move |pct| {
            seen_clone.lock().unwrap().push(pct);
        })),
    )
    .await
    .expect("MP4 -> MKV");
    assert_eq!(detect_from_path(&mkv_res.output_path).unwrap(), Format::Mkv);
    assert!(
        seen_progress.lock().unwrap().contains(&100),
        "FFmpeg progress=end ile %100 bildirmeli"
    );

    // MP4 -> WebM, GIF -> MP4, MP4 -> MP3
    let webm_res = convert_file(
        &ConversionRequest {
            input_path: src_mp4.clone(),
            target_format: Format::Webm,
            output_dir: Some(out_dir.clone()),
            options: ConversionOptions {
                video_quality: VideoQuality::Fast,
                ..opts.clone()
            },
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("MP4 -> WebM");
    assert_eq!(detect_from_path(&webm_res.output_path).unwrap(), Format::Webm);

    let gif_res = convert_file(
        &ConversionRequest {
            input_path: src_mp4.clone(),
            target_format: Format::Gif,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("MP4 -> GIF");
    assert_eq!(detect_from_path(&gif_res.output_path).unwrap(), Format::Gif);

    let gif_mp4 = convert_file(
        &ConversionRequest {
            input_path: gif_res.output_path,
            target_format: Format::Mp4,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("GIF -> MP4");
    assert_eq!(detect_from_path(&gif_mp4.output_path).unwrap(), Format::Mp4);

    // Audio chain: MP4 -> MP3 -> WAV -> FLAC -> OGG -> M4A -> OPUS
    let mut cur = src_mp4;
    for target in [
        Format::Mp3,
        Format::Wav,
        Format::Flac,
        Format::Ogg,
        Format::M4a,
        Format::Opus,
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
        .unwrap_or_else(|e| panic!("Ses zinciri -> {target} başarısız: {e}"));
        assert_eq!(detect_from_path(&res.output_path).unwrap(), target);
        cur = res.output_path;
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
    assert!(matches!(res, Err(PrizelError::Cancelled)));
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
    assert!(matches!(skip_res, Err(PrizelError::FileAlreadyExists { .. })));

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
    assert!(subfolder_res.output_path.ends_with("cok_sayfa_pages"));
    assert!(subfolder_res.output_files[0].ends_with("page_01.png"));
    assert!(subfolder_res.output_files[1].ends_with("page_02.png"));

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
    assert!(flat_res.output_files[0].ends_with("cok_sayfa_page_01.png"));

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
            relative_dir: None,
        },
        JobItem {
            id: "2".to_string(),
            input_path: md_path,
            target_format: Format::Html,
            options: None,
            relative_dir: None,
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

#[test]
fn language_serde_and_legacy_config_defaults_to_auto() {
    let cases = [
        (Language::Auto, "\"auto\""),
        (Language::Tr, "\"tr\""),
        (Language::En, "\"en\""),
        (Language::Es, "\"es\""),
        (Language::De, "\"de\""),
        (Language::ZhCn, "\"zh-CN\""),
    ];

    for (lang, expected_json) in cases {
        let json = serde_json::to_string(&lang).expect("serialize language");
        assert_eq!(json, expected_json);
        let parsed: Language = serde_json::from_str(&json).expect("deserialize language");
        assert_eq!(parsed, lang);
    }

    // Legacy config.json without `language` field must default to Language::Auto
    let dir = TestDir::new();
    let config_file = dir.path().join("config.json");
    fs::write(
        &config_file,
        r#"{
            "theme": "light",
            "conflict_policy": "overwrite",
            "jpeg_quality": 90
        }"#,
    )
    .expect("write legacy config");

    let store = ConfigStore::new(dir.path().to_path_buf());
    let loaded = store.load();
    assert_eq!(loaded.language, Language::Auto);
    assert_eq!(loaded.theme, ThemeMode::Light);
    assert_eq!(loaded.conflict_policy, ConflictPolicy::Overwrite);
    assert_eq!(loaded.jpeg_quality, 90);
}

#[test]
fn error_payload_serialization_matches_contract() {
    let timed_out = PrizelError::TimedOut {
        engine: "FFmpeg".to_string(),
        seconds: 120,
    };
    let val = serde_json::to_value(timed_out.to_payload()).expect("serialize timed_out");
    assert_eq!(val["code"], "timed_out");
    assert_eq!(val["engine"], "FFmpeg");
    assert_eq!(val["seconds"], 120);

    let exists = PrizelError::FileAlreadyExists {
        path: "/tmp/out.pdf".to_string(),
    };
    let val = serde_json::to_value(exists.to_payload()).expect("serialize exists");
    assert_eq!(val["code"], "file_already_exists");
    assert_eq!(val["path"], "/tmp/out.pdf");

    let cancelled = PrizelError::Cancelled;
    let val = serde_json::to_value(cancelled.to_payload()).expect("serialize cancelled");
    assert_eq!(val["code"], "cancelled");

    let range_err = parse_page_ranges("2-9", 5).expect_err("range should fail");
    let payload = range_err.to_payload();
    assert_eq!(
        payload,
        ErrorPayload::PdfInvalidPageRange {
            value: "2-9".to_string(),
            total: 5,
        }
    );
    let val = serde_json::to_value(payload).expect("serialize range_err");
    assert_eq!(val["code"], "pdf_invalid_page_range");
    assert_eq!(val["value"], "2-9");
    assert_eq!(val["total"], 5);
}

#[tokio::test]
async fn test_office_spreadsheets_presentations_and_epub() {
    let dir = TestDir::new();
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let engines = EngineRegistry::detect_all();
    let opts = ConversionOptions::default();
    let timeout = Duration::from_secs(90);

    assert!(engines.is_available(EngineId::LibreOffice), "LibreOffice gerekli");
    assert!(engines.is_available(EngineId::Pandoc), "Pandoc gerekli");

    // 1. Spreadsheets: CSV -> XLSX -> ODS -> PDF / HTML
    let csv_path = dir.path().join("tablo.csv");
    fs::write(&csv_path, "ad,puan,durum\nAli,95,true\nAyse,88,false\n").unwrap();
    let xlsx_res = convert_file(
        &ConversionRequest {
            input_path: csv_path,
            target_format: Format::Xlsx,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("CSV -> XLSX");
    assert_eq!(detect_from_path(&xlsx_res.output_path).unwrap(), Format::Xlsx);

    let ods_res = convert_file(
        &ConversionRequest {
            input_path: xlsx_res.output_path.clone(),
            target_format: Format::Ods,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("XLSX -> ODS");
    assert_eq!(detect_from_path(&ods_res.output_path).unwrap(), Format::Ods);

    let xlsx_pdf = convert_file(
        &ConversionRequest {
            input_path: xlsx_res.output_path.clone(),
            target_format: Format::Pdf,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("XLSX -> PDF");
    assert_eq!(detect_from_path(&xlsx_pdf.output_path).unwrap(), Format::Pdf);

    let xlsx_html = convert_file(
        &ConversionRequest {
            input_path: xlsx_res.output_path,
            target_format: Format::Html,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("XLSX -> HTML");
    assert_eq!(detect_from_path(&xlsx_html.output_path).unwrap(), Format::Html);

    // 2. Presentations: generate PPTX via Pandoc -> ODP -> PDF via LibreOffice
    let slides_md = dir.path().join("sunum.md");
    fs::write(&slides_md, "# Slayt 1\n\nMerhaba Prizel!\n\n# Slayt 2\n\nIkinci sayfa\n").unwrap();
    let pptx_path = dir.path().join("sunum.pptx");
    let pandoc_status = std::process::Command::new("pandoc")
        .arg(&slides_md)
        .args(["-t", "pptx", "-o"])
        .arg(&pptx_path)
        .status()
        .expect("pandoc pptx");
    assert!(pandoc_status.success(), "pandoc pptx olusturmali");
    assert_eq!(detect_from_path(&pptx_path).unwrap(), Format::Pptx);

    let odp_res = convert_file(
        &ConversionRequest {
            input_path: pptx_path,
            target_format: Format::Odp,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("PPTX -> ODP");
    assert_eq!(detect_from_path(&odp_res.output_path).unwrap(), Format::Odp);

    let odp_pdf = convert_file(
        &ConversionRequest {
            input_path: odp_res.output_path,
            target_format: Format::Pdf,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("ODP -> PDF");
    assert_eq!(detect_from_path(&odp_pdf.output_path).unwrap(), Format::Pdf);

    // 3. E-Book: MD -> EPUB -> DOCX / TXT / PDF (2-step Pandoc -> LibreOffice)
    let book_md = dir.path().join("kitap.md");
    fs::write(&book_md, "# Bölüm 1\n\nÇağrı ve özgürlük üzerine kısa metin.\n").unwrap();
    let epub_res = convert_file(
        &ConversionRequest {
            input_path: book_md,
            target_format: Format::Epub,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("MD -> EPUB");
    assert_eq!(detect_from_path(&epub_res.output_path).unwrap(), Format::Epub);

    let epub_txt = convert_file(
        &ConversionRequest {
            input_path: epub_res.output_path.clone(),
            target_format: Format::Txt,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("EPUB -> TXT");
    assert!(fs::read_to_string(&epub_txt.output_path).unwrap().contains("Bölüm 1"));

    let epub_docx = convert_file(
        &ConversionRequest {
            input_path: epub_res.output_path.clone(),
            target_format: Format::Docx,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("EPUB -> DOCX");
    assert_eq!(detect_from_path(&epub_docx.output_path).unwrap(), Format::Docx);

    let epub_pdf = convert_file(
        &ConversionRequest {
            input_path: epub_res.output_path,
            target_format: Format::Pdf,
            output_dir: Some(out_dir.clone()),
            options: opts,
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("EPUB -> PDF");
    assert_eq!(detect_from_path(&epub_pdf.output_path).unwrap(), Format::Pdf);

    // 4. Reject spoofed office / epub extensions containing plain zip or text
    let fake_xlsx = dir.path().join("sahte.xlsx");
    fs::write(&fake_xlsx, b"not an xlsx file").unwrap();
    assert!(matches!(
        detect_from_path(&fake_xlsx),
        Err(PrizelError::UnsupportedFormat { .. })
    ));

    let fake_epub = dir.path().join("sahte.epub");
    {
        let f = fs::File::create(&fake_epub).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        zw.start_file("hello.txt", zip::write::SimpleFileOptions::default()).unwrap();
        zw.write_all(b"hi").unwrap();
        zw.finish().unwrap();
    }
    assert!(matches!(
        detect_from_path(&fake_epub),
        Err(PrizelError::UnsupportedFormat { .. })
    ));
}

#[tokio::test]
async fn test_modern_images_svg_heic_avif() {
    let dir = TestDir::new();
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let engines = EngineRegistry::detect_all();
    let native_engines = EngineRegistry::native_only();
    let opts = ConversionOptions::default();
    let timeout = Duration::from_secs(60);

    assert!(engines.is_available(EngineId::AvifEnc), "avifenc gerekli");
    assert!(engines.is_available(EngineId::AvifDec), "avifdec gerekli");
    assert!(engines.is_available(EngineId::HeifConvert), "heif-convert gerekli");

    // 1. SVG -> PNG / JPG / WebP / BMP / TIFF / ICO / PDF (pure Rust via resvg, zero external engines)
    let svg_path = dir.path().join("sekil.svg");
    fs::write(
        &svg_path,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="64"><rect width="128" height="64" fill="#4f46e5"/><circle cx="64" cy="32" r="18" fill="#ffffff"/></svg>"##,
    )
    .unwrap();
    assert_eq!(detect_from_path(&svg_path).unwrap(), Format::Svg);

    for target in [
        Format::Png,
        Format::Jpg,
        Format::Webp,
        Format::Bmp,
        Format::Tiff,
        Format::Ico,
        Format::Pdf,
    ] {
        let res = convert_file(
            &ConversionRequest {
                input_path: svg_path.clone(),
                target_format: target,
                output_dir: Some(out_dir.clone()),
                options: opts.clone(),
            },
            &native_engines,
            timeout,
            CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|e| panic!("SVG -> {target} basarisiz: {e}"));
        assert_eq!(detect_from_path(&res.output_path).unwrap(), target);
        assert_eq!(res.engine, EngineId::NativeRust);
    }

    // SVG max_width downscale check
    let scaled_svg_res = convert_file(
        &ConversionRequest {
            input_path: svg_path.clone(),
            target_format: Format::Png,
            output_dir: Some(out_dir.clone()),
            options: ConversionOptions {
                image_max_width: Some(64),
                conflict_policy: ConflictPolicy::Rename,
                ..ConversionOptions::default()
            },
        },
        &native_engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("SVG downscale -> PNG");
    let scaled_dims = image::image_dimensions(&scaled_svg_res.output_path).expect("dims");
    assert_eq!(scaled_dims, (64, 32));

    // SVG native thumbnail generation
    let svg_thumb = prizel_core::image_conv::generate_thumbnail_data_url(&svg_path, 64)
        .expect("SVG thumbnail");
    assert!(svg_thumb.starts_with("data:image/png;base64,"));

    // 2. PNG -> AVIF -> PNG / WebP
    let src_png = dir.path().join("kaynak.png");
    let img = RgbaImage::from_fn(48, 48, |x, y| Rgba([(x * 5) as u8, (y * 5) as u8, 200, 255]));
    img.save_with_format(&src_png, ImageFormat::Png).unwrap();

    let avif_res = convert_file(
        &ConversionRequest {
            input_path: src_png.clone(),
            target_format: Format::Avif,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("PNG -> AVIF");
    assert_eq!(detect_from_path(&avif_res.output_path).unwrap(), Format::Avif);

    for target in [Format::Png, Format::Webp] {
        let dec_res = convert_file(
            &ConversionRequest {
                input_path: avif_res.output_path.clone(),
                target_format: target,
                output_dir: Some(out_dir.clone()),
                options: opts.clone(),
            },
            &engines,
            timeout,
            CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|e| panic!("AVIF -> {target} basarisiz: {e}"));
        assert_eq!(detect_from_path(&dec_res.output_path).unwrap(), target);
    }

    // 3. Synthetic HEIC via heif-enc -> JPG / PNG / PDF
    let heic_path = dir.path().join("foto.heic");
    let heif_enc_status = std::process::Command::new("heif-enc")
        .arg(&src_png)
        .args(["-o"])
        .arg(&heic_path)
        .status()
        .expect("heif-enc");
    assert!(heif_enc_status.success(), "heif-enc ornek HEIC uretmeli");
    assert_eq!(detect_from_path(&heic_path).unwrap(), Format::Heic);

    for target in [Format::Jpg, Format::Png, Format::Pdf] {
        let res = convert_file(
            &ConversionRequest {
                input_path: heic_path.clone(),
                target_format: target,
                output_dir: Some(out_dir.clone()),
                options: opts.clone(),
            },
            &engines,
            timeout,
            CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|e| panic!("HEIC -> {target} basarisiz: {e}"));
        assert_eq!(detect_from_path(&res.output_path).unwrap(), target);
    }

    // Ensure raw fake ftyp isom is still MP4 (not AVIF/HEIC)
    let fake_mp4 = dir.path().join("video.mp4");
    fs::write(&fake_mp4, b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00isomiso2mp41").unwrap();
    assert_eq!(detect_from_path(&fake_mp4).unwrap(), Format::Mp4);
}

#[tokio::test]
async fn test_extended_media_flv_wmv_ts_aac_aiff_wma() {
    let dir = TestDir::new();
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let engines = EngineRegistry::detect_all();
    let opts = ConversionOptions::default();
    let timeout = Duration::from_secs(60);

    // Ensure TypeScript .ts text file is NOT detected as MPEG-TS video
    let ts_code = dir.path().join("index.ts");
    fs::write(&ts_code, "export const value: number = 42;\n").unwrap();
    assert!(matches!(
        detect_from_path(&ts_code),
        Err(PrizelError::UnsupportedFormat { .. })
    ));

    // Generate short synthetic clip (1s, 64x64 + sine tone)
    let sample_mp4 = dir.path().join("sample.mp4");
    let gen_status = std::process::Command::new("ffmpeg")
        .args([
            "-y", "-hide_banner", "-loglevel", "error",
            "-f", "lavfi", "-i", "color=c=blue:s=64x64:d=1",
            "-f", "lavfi", "-i", "sine=frequency=440:duration=1",
            "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest",
        ])
        .arg(&sample_mp4)
        .status()
        .expect("ffmpeg sample");
    assert!(gen_status.success());

    for target in [Format::Flv, Format::Wmv, Format::Ts, Format::Aac, Format::Aiff, Format::Wma] {
        let res = convert_file(
            &ConversionRequest {
                input_path: sample_mp4.clone(),
                target_format: target,
                output_dir: Some(out_dir.clone()),
                options: opts.clone(),
            },
            &engines,
            timeout,
            CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|e| panic!("MP4 -> {target} basarisiz: {e}"));
        assert_eq!(detect_from_path(&res.output_path).unwrap(), target);

        let back_target = if target.is_video() { Format::Mp4 } else { Format::Wav };
        let back = convert_file(
            &ConversionRequest {
                input_path: res.output_path,
                target_format: back_target,
                output_dir: Some(out_dir.clone()),
                options: opts.clone(),
            },
            &engines,
            timeout,
            CancellationToken::new(),
        )
        .await
        .unwrap_or_else(|e| panic!("{target} -> {back_target} basarisiz: {e}"));
        assert_eq!(detect_from_path(&back.output_path).unwrap(), back_target);
    }
}

#[tokio::test]
async fn test_data_tsv_xml_and_subtitles_srt_vtt_ass() {
    let dir = TestDir::new();
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let engines = EngineRegistry::detect_all();
    let opts = ConversionOptions::default();
    let timeout = Duration::from_secs(30);

    // 1. TSV -> CSV -> JSON
    let tsv_path = dir.path().join("liste.tsv");
    fs::write(&tsv_path, "ad\tyas\nDeniz\t28\nMert\t31\n").unwrap();
    assert_eq!(detect_from_path(&tsv_path).unwrap(), Format::Tsv);

    let csv_res = convert_file(
        &ConversionRequest {
            input_path: tsv_path,
            target_format: Format::Csv,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("TSV -> CSV");
    assert!(fs::read_to_string(&csv_res.output_path).unwrap().contains("Deniz,28"));

    let json_from_csv = convert_file(
        &ConversionRequest {
            input_path: csv_res.output_path,
            target_format: Format::Json,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("CSV -> JSON");

    // 2. XML with attributes, CDATA, and repeated sibling tags -> JSON -> XML
    let xml_path = dir.path().join("veri.xml");
    fs::write(
        &xml_path,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<catalog version="1">
  <book id="101"><title><![CDATA[Rust & Systems]]></title></book>
  <book id="102"><title>Prizel</title></book>
</catalog>"#,
    )
    .unwrap();
    assert_eq!(detect_from_path(&xml_path).unwrap(), Format::Xml);

    let xml_json = convert_file(
        &ConversionRequest {
            input_path: xml_path,
            target_format: Format::Json,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("XML -> JSON");
    let parsed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&xml_json.output_path).unwrap()).unwrap();
    assert_eq!(parsed["catalog"]["@version"], "1");
    assert_eq!(parsed["catalog"]["book"][0]["@id"], "101");
    assert_eq!(parsed["catalog"]["book"][0]["title"], "Rust & Systems");
    assert_eq!(parsed["catalog"]["book"][1]["title"], "Prizel");

    let back_xml = convert_file(
        &ConversionRequest {
            input_path: xml_json.output_path,
            target_format: Format::Xml,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("JSON -> XML");
    let xml_out = fs::read_to_string(&back_xml.output_path).unwrap();
    assert!(xml_out.contains("Rust &amp; Systems"));
    assert!(xml_out.contains("version=\"1\""));

    // JSON array -> TSV round-trip
    let tsv_back = convert_file(
        &ConversionRequest {
            input_path: json_from_csv.output_path,
            target_format: Format::Tsv,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("JSON -> TSV");
    assert!(fs::read_to_string(&tsv_back.output_path).unwrap().contains("Deniz\t28"));

    // 3. Subtitles: pure-Rust SRT -> VTT -> SRT (including MM:SS.mmm zero-padding)
    let srt_path = dir.path().join("altyazi.srt");
    fs::write(
        &srt_path,
        "1\n00:00:01,250 --> 00:00:04,500\nMerhaba dünya\n\n2\n00:00:05,000 --> 00:00:08,100\nİkinci satır\n",
    )
    .unwrap();
    assert_eq!(detect_from_path(&srt_path).unwrap(), Format::Srt);

    let vtt_res = convert_file(
        &ConversionRequest {
            input_path: srt_path.clone(),
            target_format: Format::Vtt,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("SRT -> VTT");
    let vtt_text = fs::read_to_string(&vtt_res.output_path).unwrap();
    assert!(vtt_text.starts_with("WEBVTT"));
    assert!(vtt_text.contains("00:00:01.250 --> 00:00:04.500"));

    // Short MM:SS.mmm VTT -> SRT
    let short_vtt = dir.path().join("kisa.vtt");
    fs::write(&short_vtt, "WEBVTT\n\nNOTE ignore me\n\n01:02.300 --> 01:05.700 align:start\nTest\n").unwrap();
    let srt_back = convert_file(
        &ConversionRequest {
            input_path: short_vtt,
            target_format: Format::Srt,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("VTT -> SRT");
    let srt_text = fs::read_to_string(&srt_back.output_path).unwrap();
    assert!(srt_text.contains("00:01:02,300 --> 00:01:05,700"));
    assert!(!srt_text.contains("NOTE"));

    // 4. FFmpeg SRT -> ASS -> VTT
    let ass_res = convert_file(
        &ConversionRequest {
            input_path: srt_path,
            target_format: Format::Ass,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("SRT -> ASS");
    assert_eq!(detect_from_path(&ass_res.output_path).unwrap(), Format::Ass);

    let vtt_from_ass = convert_file(
        &ConversionRequest {
            input_path: ass_res.output_path,
            target_format: Format::Vtt,
            output_dir: Some(out_dir),
            options: opts,
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("ASS -> VTT");
    assert!(fs::read_to_string(&vtt_from_ass.output_path).unwrap().contains("Merhaba dünya"));
}

#[tokio::test]
async fn test_archives_zip_targz_tar_sevenz() {
    let dir = TestDir::new();
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).unwrap();
    let engines = EngineRegistry::detect_all();
    let opts = ConversionOptions::default();
    let timeout = Duration::from_secs(30);

    // Seed ZIP with folder + UTF-8 file + attempted zip-slip path
    let src_zip = dir.path().join("paket.zip");
    {
        let f = fs::File::create(&src_zip).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let zopts = zip::write::SimpleFileOptions::default();
        zw.add_directory("klasor/", zopts).unwrap();
        zw.start_file("klasor/not.txt", zopts).unwrap();
        zw.write_all("Türkçe arşiv testi".as_bytes()).unwrap();
        zw.start_file("../kacis.txt", zopts).unwrap();
        zw.write_all(b"safe").unwrap();
        zw.finish().unwrap();
    }

    let targz = convert_file(
        &ConversionRequest {
            input_path: src_zip,
            target_format: Format::TarGz,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("ZIP -> TAR.GZ");
    assert_eq!(detect_from_path(&targz.output_path).unwrap(), Format::TarGz);

    let tar = convert_file(
        &ConversionRequest {
            input_path: targz.output_path,
            target_format: Format::Tar,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("TAR.GZ -> TAR");
    assert_eq!(detect_from_path(&tar.output_path).unwrap(), Format::Tar);

    let sz = convert_file(
        &ConversionRequest {
            input_path: tar.output_path,
            target_format: Format::SevenZ,
            output_dir: Some(out_dir.clone()),
            options: opts.clone(),
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("TAR -> 7Z");
    assert_eq!(detect_from_path(&sz.output_path).unwrap(), Format::SevenZ);

    let back_zip = convert_file(
        &ConversionRequest {
            input_path: sz.output_path,
            target_format: Format::Zip,
            output_dir: Some(out_dir),
            options: opts,
        },
        &engines,
        timeout,
        CancellationToken::new(),
    )
    .await
    .expect("7Z -> ZIP");
    assert_eq!(detect_from_path(&back_zip.output_path).unwrap(), Format::Zip);

    let mut archive = zip::ZipArchive::new(fs::File::open(&back_zip.output_path).unwrap()).unwrap();
    let mut note = archive.by_name("klasor/not.txt").expect("klasor/not.txt olmali");
    let mut content = String::new();
    note.read_to_string(&mut content).unwrap();
    assert_eq!(content, "Türkçe arşiv testi");
    drop(note);
    // Path traversal sanitized into plain `kacis.txt`
    assert!(archive.by_name("kacis.txt").is_ok());
    assert!(archive.by_name("../kacis.txt").is_err());
}

#[test]
fn test_cleanup_stale_temp_dirs_removes_prizel_job_dirs_only() {
    let dir = TestDir::new();
    let current = dir.path().join("prizel-job-current-test");
    let stale = dir.path().join("prizel-job-stale-test");
    let unrelated = dir.path().join("keep-this-dir");
    fs::create_dir_all(&current).unwrap();
    fs::create_dir_all(&stale).unwrap();
    fs::create_dir_all(&unrelated).unwrap();

    let removed = cleanup_stale_temp_dirs_in(dir.path());
    assert_eq!(removed, 2);
    assert!(!current.exists());
    assert!(!stale.exists());
    assert!(unrelated.exists());
}

#[test]
fn test_is_newer_version_semver_comparison() {
    use prizel_core::branding::is_newer_version;

    assert!(is_newer_version("1.2.0", "v1.2.1"));
    assert!(is_newer_version("1.2.0", "v1.3.0"));
    assert!(is_newer_version("1.2.0", "2.0.0"));
    assert!(!is_newer_version("1.2.0", "v1.2.0"));
    assert!(!is_newer_version("1.2.0", "v1.1.9"));
    assert!(is_newer_version("1.2.0-beta.1", "v1.2.0"));
    assert!(!is_newer_version("1.2.0", "v1.2.0-beta.1"));
    assert!(is_newer_version("1.2.0", "v1.2.1+build.4"));
    assert!(!is_newer_version("1.2.0", "invalid"));
}

#[test]
fn test_macos_fallback_search_dirs_includes_homebrew_and_libreoffice() {
    use prizel_core::engines::macos_fallback_search_dirs;

    let without_home = macos_fallback_search_dirs(None);
    assert_eq!(
        without_home,
        vec![
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
            PathBuf::from("/opt/local/bin"),
            PathBuf::from("/Applications/LibreOffice.app/Contents/MacOS"),
        ]
    );

    let with_home = macos_fallback_search_dirs(Some(Path::new("/Users/tester")));
    assert_eq!(with_home.len(), 5);
    assert_eq!(
        with_home[4],
        PathBuf::from("/Users/tester/Applications/LibreOffice.app/Contents/MacOS")
    );
}

#[test]
fn test_format_all_roundtrip() {
    use std::collections::HashSet;
    use std::str::FromStr;

    assert_eq!(Format::ALL.len(), 56);
    let mut seen = HashSet::new();
    for &fmt in Format::ALL {
        assert!(seen.insert(fmt), "duplicate format in Format::ALL: {fmt:?}");
        let ext = fmt.extension();
        let parsed = Format::from_str(ext)
            .unwrap_or_else(|e| panic!("Format::from_str({ext:?}) failed: {e}"));
        assert_eq!(parsed, fmt, "extension roundtrip mismatch for {fmt:?}");
    }
}

#[test]
fn test_extract_file_args_handles_flags_relative_uri_and_spaces() {
    use prizel_core::paths::extract_file_args;

    let dir = TestDir::new();
    let spaced_dir = dir.path().join("my folder");
    fs::create_dir_all(&spaced_dir).unwrap();

    let dash_file = dir.path().join("-dash.txt");
    let rel_file = dir.path().join("rel.md");
    let uri_file = spaced_dir.join("görsel testi.png");
    fs::write(&dash_file, b"dash").unwrap();
    fs::write(&rel_file, b"rel").unwrap();
    fs::write(&uri_file, b"png").unwrap();

    let encoded_uri = format!(
        "file://{}/my%20folder/g%C3%B6rsel%20testi.png",
        dir.path().display()
    );
    let args = vec![
        "prizel-desktop".to_string(),
        "--verbose".to_string(),
        "-q".to_string(),
        "rel.md".to_string(),
        "missing.pdf".to_string(),
        spaced_dir.to_string_lossy().into_owned(),
        encoded_uri,
        rel_file.to_string_lossy().into_owned(), // duplicate of rel.md
        "--".to_string(),
        "-dash.txt".to_string(),
    ];

    let extracted = extract_file_args(&args, Some(dir.path()));
    assert_eq!(
        extracted,
        vec![
            fs::canonicalize(&rel_file)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            fs::canonicalize(&uri_file)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            fs::canonicalize(&dash_file)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        ]
    );
}

#[test]
fn test_normalize_file_uri_path_windows_and_unix() {
    use prizel_core::paths::normalize_file_uri_path;

    assert_eq!(
        normalize_file_uri_path("/C:/Users/Bartu/test.png", true),
        "C:/Users/Bartu/test.png"
    );
    assert_eq!(
        normalize_file_uri_path("/d:/dosyalar/rapor.pdf", true),
        "d:/dosyalar/rapor.pdf"
    );
    assert_eq!(
        normalize_file_uri_path("/home/bartu/test.png", true),
        "/home/bartu/test.png"
    );
    assert_eq!(
        normalize_file_uri_path("/C:/Users/Bartu/test.png", false),
        "/C:/Users/Bartu/test.png"
    );
    assert_eq!(
        normalize_file_uri_path("/home/bartu/test.png", false),
        "/home/bartu/test.png"
    );
}

#[test]
fn test_expand_input_paths_recursive_limits_and_symlink_cycle() {
    use prizel_core::paths::expand_input_paths_with_limits;

    let dir = TestDir::new();
    let root = dir.path().join("photos");
    let sub_a = root.join("sub_a");
    let sub_b = sub_a.join("deep");
    let hidden_dir = root.join(".hidden");
    fs::create_dir_all(&sub_b).unwrap();
    fs::create_dir_all(&hidden_dir).unwrap();

    fs::write(root.join("a.txt"), b"a").unwrap();
    fs::write(root.join(".DS_Store"), b"hidden").unwrap();
    fs::write(root.join("Thumbs.db"), b"thumbs").unwrap();
    fs::write(root.join("desktop.ini"), b"ini").unwrap();
    fs::write(hidden_dir.join("secret.txt"), b"secret").unwrap();
    fs::write(sub_a.join("b.txt"), b"b").unwrap();
    fs::write(sub_b.join("c.txt"), b"c").unwrap();

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&root, sub_a.join("loop")).unwrap();
        std::os::unix::fs::symlink(root.join("missing.txt"), root.join("dangling.txt")).unwrap();
    }

    // Normal recursive scan skips hidden/system entries and symlink loops without infinite recursion
    let full = expand_input_paths_with_limits(std::slice::from_ref(&root), 100, 16);
    assert!(!full.truncated);
    assert!(!full.depth_limited);
    assert!(full.skipped_hidden >= 4);
    #[cfg(unix)]
    assert!(full.skipped_symlinks >= 2);
    assert_eq!(full.files.len(), 3);
    assert_eq!(full.files[0].relative_dir, Some(PathBuf::from("photos")));
    assert_eq!(
        full.files[1].relative_dir,
        Some(PathBuf::from("photos").join("sub_a"))
    );
    assert_eq!(
        full.files[2].relative_dir,
        Some(PathBuf::from("photos").join("sub_a").join("deep"))
    );

    // Depth limit skips deep/ (depth 1 -> sub_a is entered at depth 1; deep is at depth >= 1)
    let depth_limited = expand_input_paths_with_limits(std::slice::from_ref(&root), 100, 1);
    assert!(depth_limited.depth_limited);
    assert_eq!(depth_limited.files.len(), 2);

    // File count limit sets truncated only when more files remain
    let exact = expand_input_paths_with_limits(std::slice::from_ref(&root), 3, 16);
    assert!(!exact.truncated);
    assert_eq!(exact.files.len(), 3);

    let truncated = expand_input_paths_with_limits(std::slice::from_ref(&root), 2, 16);
    assert!(truncated.truncated);
    assert_eq!(truncated.files.len(), 2);
}

#[tokio::test]
async fn test_parallel_queue_preserve_folder_structure() {
    use prizel_core::paths::resolve_effective_output_dir;

    let dir = TestDir::new();
    let src_root = dir.path().join("src");
    let nested = src_root.join("2026").join("notes");
    fs::create_dir_all(&nested).unwrap();
    let md_path = nested.join("hello.md");
    fs::write(&md_path, "# Hello\n\nWorld\n").unwrap();

    // Path traversal segments must be stripped
    let base = dir.path().join("out_base");
    let sanitized = resolve_effective_output_dir(
        Some(&base),
        Some(Path::new("../escape/sub")),
        true,
    );
    assert_eq!(sanitized, Some(base.join("escape").join("sub")));
    assert_eq!(
        resolve_effective_output_dir(None, Some(Path::new("a/b")), true),
        None
    );

    let engines = Arc::new(EngineRegistry::native_only());
    let out_preserved = dir.path().join("out_preserved");
    let items_preserved = vec![JobItem {
        id: "p1".to_string(),
        input_path: md_path.clone(),
        target_format: Format::Html,
        options: Some(ConversionOptions {
            preserve_folder_structure: true,
            ..ConversionOptions::default()
        }),
        relative_dir: Some(PathBuf::from("src/2026/notes")),
    }];
    let mut preserved_outputs = Vec::new();
    run_parallel_queue(
        items_preserved,
        Some(out_preserved.clone()),
        ConversionOptions::default(),
        Arc::clone(&engines),
        Duration::from_secs(30),
        2,
        &QueueController::new(),
        |u| {
            if let JobStatus::Completed { output_path, .. } = u.status {
                preserved_outputs.push(output_path);
            }
        },
    )
    .await;
    assert_eq!(
        preserved_outputs,
        vec![out_preserved.join("src/2026/notes/hello.html")]
    );
    assert!(preserved_outputs[0].is_file());

    let out_flat = dir.path().join("out_flat");
    let items_flat = vec![JobItem {
        id: "f1".to_string(),
        input_path: md_path,
        target_format: Format::Html,
        options: Some(ConversionOptions {
            preserve_folder_structure: false,
            ..ConversionOptions::default()
        }),
        relative_dir: Some(PathBuf::from("src/2026/notes")),
    }];
    let mut flat_outputs = Vec::new();
    run_parallel_queue(
        items_flat,
        Some(out_flat.clone()),
        ConversionOptions::default(),
        engines,
        Duration::from_secs(30),
        2,
        &QueueController::new(),
        |u| {
            if let JobStatus::Completed { output_path, .. } = u.status {
                flat_outputs.push(output_path);
            }
        },
    )
    .await;
    assert_eq!(flat_outputs, vec![out_flat.join("hello.html")]);
    assert!(flat_outputs[0].is_file());
}

#[test]
fn test_image_downscale_only_and_aspect_ratio() {
    use image::DynamicImage;
    use prizel_core::image_conv::downscale_image_if_needed;

    let wide = DynamicImage::ImageRgba8(make_rgba_sample(400, 200));
    let by_w = downscale_image_if_needed(wide.clone(), Some(200), None);
    assert_eq!((by_w.width(), by_w.height()), (200, 100));

    let by_both = downscale_image_if_needed(wide, Some(300), Some(100));
    assert_eq!((by_both.width(), by_both.height()), (200, 100));

    let small = DynamicImage::ImageRgba8(make_rgba_sample(100, 80));
    let no_upscale = downscale_image_if_needed(small, Some(500), Some(500));
    assert_eq!((no_upscale.width(), no_upscale.height()), (100, 80));
}

#[tokio::test]
async fn test_same_format_jpg_png_strip_metadata_and_source_protection() {
    let dir = TestDir::new();
    let engines = EngineRegistry::native_only();

    // 1. PNG -> PNG in same directory under Overwrite, Rename, and Skip
    let png_path = dir.path().join("photo.png");
    make_rgba_sample(200, 100)
        .save_with_format(&png_path, ImageFormat::Png)
        .unwrap();
    let orig_png_bytes = fs::read(&png_path).unwrap();

    let overwrite_res = convert_file(
        &ConversionRequest {
            input_path: png_path.clone(),
            target_format: Format::Png,
            output_dir: None,
            options: ConversionOptions {
                conflict_policy: ConflictPolicy::Overwrite,
                image_max_width: Some(100),
                strip_metadata: true,
                ..ConversionOptions::default()
            },
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("PNG -> PNG overwrite");
    assert_eq!(overwrite_res.output_path, dir.path().join("photo_processed.png"));
    assert_eq!(fs::read(&png_path).unwrap(), orig_png_bytes);
    let out_img = image::open(&overwrite_res.output_path).unwrap();
    assert_eq!((out_img.width(), out_img.height()), (100, 50));

    let rename_res = convert_file(
        &ConversionRequest {
            input_path: png_path.clone(),
            target_format: Format::Png,
            output_dir: None,
            options: ConversionOptions {
                conflict_policy: ConflictPolicy::Rename,
                ..ConversionOptions::default()
            },
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("PNG -> PNG rename");
    assert_eq!(rename_res.output_path, dir.path().join("photo_processed_1.png"));
    assert_eq!(fs::read(&png_path).unwrap(), orig_png_bytes);

    let skip_res = convert_file(
        &ConversionRequest {
            input_path: png_path.clone(),
            target_format: Format::Png,
            output_dir: None,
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
    assert!(matches!(skip_res, Err(PrizelError::FileAlreadyExists { .. })));
    assert_eq!(fs::read(&png_path).unwrap(), orig_png_bytes);

    // 2. JPG with injected EXIF APP1 segment -> JPG strips EXIF and preserves source
    let raw_jpg = dir.path().join("exif_raw.jpg");
    let rgb = image::DynamicImage::ImageRgba8(make_rgba_sample(120, 80)).to_rgb8();
    rgb.save_with_format(&raw_jpg, ImageFormat::Jpeg).unwrap();
    let raw_bytes = fs::read(&raw_jpg).unwrap();
    assert_eq!(&raw_bytes[0..2], &[0xFF, 0xD8]);

    let exif_payload = b"Exif\0\0GPS_TEST_SECRET";
    let seg_len = (exif_payload.len() + 2) as u16;
    let mut with_exif = Vec::with_capacity(raw_bytes.len() + 4 + exif_payload.len());
    with_exif.extend_from_slice(&raw_bytes[0..2]);
    with_exif.extend_from_slice(&[0xFF, 0xE1]);
    with_exif.extend_from_slice(&seg_len.to_be_bytes());
    with_exif.extend_from_slice(exif_payload);
    with_exif.extend_from_slice(&raw_bytes[2..]);

    let jpg_path = dir.path().join("camera.jpg");
    fs::write(&jpg_path, &with_exif).unwrap();
    assert!(with_exif.windows(6).any(|w| w == b"Exif\0\0"));

    let jpg_res = convert_file(
        &ConversionRequest {
            input_path: jpg_path.clone(),
            target_format: Format::Jpg,
            output_dir: None,
            options: ConversionOptions {
                conflict_policy: ConflictPolicy::Overwrite,
                strip_metadata: true,
                jpeg_quality: 90,
                ..ConversionOptions::default()
            },
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect("JPG -> JPG strip metadata");
    assert_eq!(jpg_res.output_path, dir.path().join("camera_processed.jpg"));
    assert_eq!(fs::read(&jpg_path).unwrap(), with_exif);
    let cleaned_bytes = fs::read(&jpg_res.output_path).unwrap();
    assert!(!cleaned_bytes.windows(6).any(|w| w == b"Exif\0\0"));
    assert!(!cleaned_bytes.windows(15).any(|w| w == b"GPS_TEST_SECRET"));

    // 3. Disallowed same-format conversion (WebP -> WebP) still returns SameSourceAndTarget
    let webp_path = dir.path().join("sample.webp");
    make_rgba_sample(32, 32)
        .save_with_format(&webp_path, ImageFormat::WebP)
        .unwrap();
    let webp_err = convert_file(
        &ConversionRequest {
            input_path: webp_path,
            target_format: Format::Webp,
            output_dir: None,
            options: ConversionOptions::default(),
        },
        &engines,
        Duration::from_secs(30),
        CancellationToken::new(),
    )
    .await
    .expect_err("WebP -> WebP reddedilmeli");
    assert!(matches!(
        webp_err.to_payload(),
        ErrorPayload::SameSourceAndTarget { .. }
    ));
}

#[cfg(feature = "external-tools")]
#[tokio::test]
async fn test_same_format_mp4_strip_metadata_and_source_protection() {
    let engines = EngineRegistry::detect_all();
    assert!(engines.is_available(EngineId::Ffmpeg), "FFmpeg kurulu olmalı");
    assert!(engines.is_available(EngineId::Ffprobe), "ffprobe kurulu olmalı");

    let dir = TestDir::new();
    let src_mp4 = dir.path().join("clip.mp4");
    let gen_status = std::process::Command::new(engines.path_of(EngineId::Ffmpeg).unwrap())
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=green:s=64x64:d=0.5",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-metadata",
            "title=SecretTitle",
        ])
        .arg(&src_mp4)
        .status()
        .expect("sentetik MP4 üretilmeli");
    assert!(gen_status.success());
    let orig_bytes = fs::read(&src_mp4).unwrap();

    let res = convert_file(
        &ConversionRequest {
            input_path: src_mp4.clone(),
            target_format: Format::Mp4,
            output_dir: None,
            options: ConversionOptions {
                conflict_policy: ConflictPolicy::Overwrite,
                strip_metadata: true,
                video_quality: VideoQuality::Fast,
                ..ConversionOptions::default()
            },
        },
        &engines,
        Duration::from_secs(60),
        CancellationToken::new(),
    )
    .await
    .expect("MP4 -> MP4 strip metadata");

    assert_eq!(res.output_path, dir.path().join("clip_processed.mp4"));
    assert_eq!(fs::read(&src_mp4).unwrap(), orig_bytes);

    let probe_src = std::process::Command::new(engines.path_of(EngineId::Ffprobe).unwrap())
        .args([
            "-v",
            "error",
            "-show_entries",
            "format_tags=title",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(&src_mp4)
        .output()
        .expect("ffprobe kaynak");
    assert!(String::from_utf8_lossy(&probe_src.stdout).contains("SecretTitle"));

    let probe_out = std::process::Command::new(engines.path_of(EngineId::Ffprobe).unwrap())
        .args([
            "-v",
            "error",
            "-show_entries",
            "format_tags=title",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(&res.output_path)
        .output()
        .expect("ffprobe çıktı");
    assert!(!String::from_utf8_lossy(&probe_out.stdout).contains("SecretTitle"));
}

#[test]
fn test_pdf_tools_rotate_all_range_cumulative_and_inherited() {
    use prizel_core::pdf_tools::{pdf_page_rotations, rotate_pdf_pages_sync, PdfRotation};

    let dir = TestDir::new();
    let src_pdf = dir.path().join("two.pdf");
    write_two_page_pdf(&src_pdf);
    assert_eq!(pdf_page_rotations(&src_pdf).unwrap(), vec![0, 0]);

    // Invalid rotation angle returns PdfInvalidRotation
    let invalid_err = PdfRotation::from_degrees(45).expect_err("45 derece geçersiz");
    assert!(matches!(
        invalid_err.to_payload(),
        ErrorPayload::PdfInvalidRotation { degrees: 45 }
    ));

    // Rotate all pages by 90°
    let rot90 = dir.path().join("rot90.pdf");
    let count = rotate_pdf_pages_sync(&src_pdf, PdfRotation::Cw90, None, &rot90).unwrap();
    assert_eq!(count, 2);
    assert_eq!(pdf_page_rotations(&rot90).unwrap(), vec![90, 90]);

    // Rotate only page 2 (with duplicate "2, 2") by 180° -> should rotate once (90 + 180 = 270)
    let rot_range = dir.path().join("rot_range.pdf");
    let dup_pages = parse_page_ranges("2, 2", 2).unwrap();
    let range_count =
        rotate_pdf_pages_sync(&rot90, PdfRotation::Cw180, Some(&dup_pages), &rot_range).unwrap();
    assert_eq!(range_count, 1);
    assert_eq!(pdf_page_rotations(&rot_range).unwrap(), vec![90, 270]);

    // Rotate page 2 by 270° -> wraps cleanly (270 + 270) % 360 = 180
    let rot_wrap = dir.path().join("rot_wrap.pdf");
    let wrap_count =
        rotate_pdf_pages_sync(&rot_range, PdfRotation::Cw270, Some(&[2]), &rot_wrap).unwrap();
    assert_eq!(wrap_count, 1);
    assert_eq!(pdf_page_rotations(&rot_wrap).unwrap(), vec![90, 180]);

    // Inherited /Rotate 90 on parent /Pages dictionary
    let mut doc = lopdf::Document::load(&src_pdf).unwrap();
    let first_page_id = *doc.get_pages().get(&1).unwrap();
    let pages_id = doc
        .get_object(first_page_id)
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"Parent")
        .unwrap()
        .as_reference()
        .unwrap();
    if let lopdf::Object::Dictionary(ref mut d) = doc.get_object_mut(pages_id).unwrap() {
        d.set(b"Rotate".to_vec(), lopdf::Object::Integer(90));
    }
    let inherited_pdf = dir.path().join("inherited.pdf");
    doc.save(&inherited_pdf).unwrap();
    assert_eq!(pdf_page_rotations(&inherited_pdf).unwrap(), vec![90, 90]);

    let inherited_rot = dir.path().join("inherited_rot.pdf");
    rotate_pdf_pages_sync(&inherited_pdf, PdfRotation::Cw90, Some(&[1]), &inherited_rot).unwrap();
    assert_eq!(pdf_page_rotations(&inherited_rot).unwrap(), vec![180, 90]);
}

#[test]
fn test_parse_linux_os_release_distro_detection() {
    use prizel_core::engines::{parse_linux_os_release, HostPlatform};

    assert_eq!(
        parse_linux_os_release("NAME=\"CachyOS\"\nID=cachyos\nID_LIKE=arch\n"),
        HostPlatform::LinuxArch
    );
    assert_eq!(
        parse_linux_os_release("ID=ubuntu\nID_LIKE=debian\n"),
        HostPlatform::LinuxDebian
    );
    assert_eq!(
        parse_linux_os_release("ID=\"fedora\"\nVERSION_ID=41\n"),
        HostPlatform::LinuxFedora
    );
    assert_eq!(
        parse_linux_os_release("ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n"),
        HostPlatform::LinuxSuse
    );
    assert_eq!(
        parse_linux_os_release("ID=customos\n"),
        HostPlatform::LinuxOther
    );
}

#[cfg(feature = "external-tools")]
#[tokio::test]
async fn test_video_downscale_and_mute_audio() {
    let engines = EngineRegistry::detect_all();
    assert!(engines.is_available(EngineId::Ffmpeg), "FFmpeg kurulu olmalı");
    assert!(engines.is_available(EngineId::Ffprobe), "ffprobe kurulu olmalı");

    let ffmpeg = engines.path_of(EngineId::Ffmpeg).unwrap();
    let ffprobe = engines.path_of(EngineId::Ffprobe).unwrap();
    let dir = TestDir::new();
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).unwrap();

    // Generate 1280x720 MP4 with audio
    let hd_mp4 = dir.path().join("hd.mp4");
    let status = std::process::Command::new(ffmpeg)
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=1280x720:d=0.6:r=15",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.6",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&hd_mp4)
        .status()
        .expect("HD MP4 üretilmeli");
    assert!(status.success());

    // Downscale 720p -> 480p with mute_audio: true
    let down_res = convert_file(
        &ConversionRequest {
            input_path: hd_mp4.clone(),
            target_format: Format::Mp4,
            output_dir: Some(out_dir.clone()),
            options: ConversionOptions {
                video_quality: VideoQuality::Fast,
                video_resolution: VideoResolution::P480,
                mute_audio: true,
                ..ConversionOptions::default()
            },
        },
        &engines,
        Duration::from_secs(60),
        CancellationToken::new(),
    )
    .await
    .expect("720p -> 480p mute");

    let v_dims = std::process::Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0:s=x",
        ])
        .arg(&down_res.output_path)
        .output()
        .expect("ffprobe video dims");
    let dims_str = String::from_utf8_lossy(&v_dims.stdout).trim().to_string();
    let (w_s, h_s) = dims_str.split_once('x').expect("WxH formatı");
    let w: u32 = w_s.parse().unwrap();
    let h: u32 = h_s.parse().unwrap();
    assert_eq!(h, 480);
    assert_eq!(w % 2, 0);

    let a_streams = std::process::Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "a",
            "-show_entries",
            "stream=index",
            "-of",
            "csv=p=0",
        ])
        .arg(&down_res.output_path)
        .output()
        .expect("ffprobe audio streams");
    assert!(
        String::from_utf8_lossy(&a_streams.stdout).trim().is_empty(),
        "mute_audio sonrasında ses akışı olmamalı"
    );

    // Ensure 640x360 video is NOT upscaled when target is 1080p, and audio is kept when mute_audio: false
    let small_mp4 = dir.path().join("small.mp4");
    let status = std::process::Command::new(ffmpeg)
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=640x360:d=0.5:r=15",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.5",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&small_mp4)
        .status()
        .expect("small MP4 üretilmeli");
    assert!(status.success());

    let no_up = convert_file(
        &ConversionRequest {
            input_path: small_mp4,
            target_format: Format::Mp4,
            output_dir: Some(out_dir.clone()),
            options: ConversionOptions {
                video_quality: VideoQuality::Fast,
                video_resolution: VideoResolution::P1080,
                mute_audio: false,
                ..ConversionOptions::default()
            },
        },
        &engines,
        Duration::from_secs(60),
        CancellationToken::new(),
    )
    .await
    .expect("360p -> 1080p no upscale");
    let small_dims = std::process::Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0:s=x",
        ])
        .arg(&no_up.output_path)
        .output()
        .expect("ffprobe small dims");
    assert_eq!(String::from_utf8_lossy(&small_dims.stdout).trim(), "640x360");

    let kept_audio = std::process::Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "a",
            "-show_entries",
            "stream=index",
            "-of",
            "csv=p=0",
        ])
        .arg(&no_up.output_path)
        .output()
        .expect("ffprobe kept audio");
    assert!(!String::from_utf8_lossy(&kept_audio.stdout).trim().is_empty());

    // Audio target (MP4 -> MP3) must still succeed even when mute_audio: true
    let mp3_res = convert_file(
        &ConversionRequest {
            input_path: hd_mp4,
            target_format: Format::Mp3,
            output_dir: Some(out_dir),
            options: ConversionOptions {
                mute_audio: true,
                ..ConversionOptions::default()
            },
        },
        &engines,
        Duration::from_secs(60),
        CancellationToken::new(),
    )
    .await
    .expect("MP4 -> MP3 must ignore mute_audio");
    assert_eq!(detect_from_path(&mp3_res.output_path).unwrap(), Format::Mp3);
}

#[test]
fn test_managed_engines_dir_detection_and_windows_env_expansion() {
    let dir = TestDir::new();
    let expanded = prizel_core::engines::expand_windows_env_vars(
        r"%LOCALAPPDATA%\Microsoft\WinGet\Links;%UNKNOWN%",
        |name| match name {
            "LOCALAPPDATA" => Some(r"C:\Users\demo\AppData\Local".to_string()),
            _ => None,
        },
    );
    assert_eq!(
        expanded,
        r"C:\Users\demo\AppData\Local\Microsoft\WinGet\Links;%UNKNOWN%"
    );

    let bin_dir = dir.path().join("ffmpeg").join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let fake_ffmpeg = bin_dir.join("ffmpeg");
        fs::write(&fake_ffmpeg, "#!/bin/sh\necho 'ffmpeg version managed-test-1.0'\n").unwrap();
        let mut perms = fs::metadata(&fake_ffmpeg).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&fake_ffmpeg, perms).unwrap();
    }
    #[cfg(windows)]
    {
        let fake_ffmpeg = bin_dir.join("ffmpeg.cmd");
        fs::write(&fake_ffmpeg, "@echo ffmpeg version managed-test-1.0\r\n").unwrap();
    }

    #[cfg(unix)]
    {
        let registry = EngineRegistry::detect_all_with_managed_dir(Some(dir.path()));
        let info = registry.get(EngineId::Ffmpeg).expect("ffmpeg entry");
        assert!(info.available);
        assert!(info.managed);
        assert!(info
            .path
            .as_ref()
            .is_some_and(|p| p.starts_with(dir.path())));
        assert!(info
            .version
            .as_deref()
            .is_some_and(|v| v.contains("managed-test-1.0")));
    }
}
