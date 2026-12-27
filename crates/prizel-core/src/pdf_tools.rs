use crate::config::ConflictPolicy;
use crate::engines::EngineId;
use crate::error::{ErrorPayload, PrizelError};
use crate::paths::resolve_output_dir_path;
use lopdf::{dictionary, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const INHERITED_PAGE_KEYS: &[&[u8]] = &[b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PdfRotation {
    Cw90 = 90,
    Cw180 = 180,
    Cw270 = 270,
}

impl PdfRotation {
    pub fn from_degrees(degrees: i32) -> Result<Self, PrizelError> {
        match degrees {
            90 => Ok(Self::Cw90),
            180 => Ok(Self::Cw180),
            270 => Ok(Self::Cw270),
            _ => Err(PrizelError::structured(
                ErrorPayload::PdfInvalidRotation { degrees },
                format!("Geçersiz döndürme açısı: {degrees}° (90, 180 veya 270 olmalı)"),
            )),
        }
    }

    pub fn degrees(self) -> i64 {
        self as i64
    }
}

fn read_effective_page_rotation(doc: &Document, page_id: ObjectId) -> i64 {
    let mut current_id = Some(page_id);
    let mut depth = 0usize;
    while let Some(obj_id) = current_id {
        if depth > 32 {
            break;
        }
        depth += 1;
        let Ok(dict) = doc.get_object(obj_id).and_then(Object::as_dict) else {
            break;
        };
        if let Ok(rot_obj) = dict.get(b"Rotate") {
            let resolved = doc.dereference(rot_obj).ok().map(|(_, o)| o);
            if let Some(Object::Integer(val)) = resolved {
                return val.rem_euclid(360);
            }
        }
        current_id = dict
            .get(b"Parent")
            .ok()
            .and_then(|o| o.as_reference().ok());
    }
    0
}

pub fn pdf_page_rotations(path: &Path) -> Result<Vec<i64>, PrizelError> {
    let doc = load_pdf(path)?;
    let pages = doc.get_pages();
    Ok(pages
        .into_values()
        .map(|pid| read_effective_page_rotation(&doc, pid))
        .collect())
}

pub fn rotate_pdf_pages_sync(
    input: &Path,
    rotation: PdfRotation,
    pages_1based: Option<&[u32]>,
    output_path: &Path,
) -> Result<usize, PrizelError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let mut doc = load_pdf(input)?;
    let pages_map = doc.get_pages();
    let total = pages_map.len();
    if total == 0 {
        return Err(PrizelError::structured(
            ErrorPayload::PdfNoPages,
            "PDF dosyasında sayfa yok",
        ));
    }

    let target_pages: BTreeSet<u32> = match pages_1based {
        None => (1..=(total as u32)).collect(),
        Some(list) => {
            if list.is_empty() {
                return Err(PrizelError::structured(
                    ErrorPayload::PdfExtractEmpty,
                    "Döndürülecek sayfa listesi boş",
                ));
            }
            let mut set = BTreeSet::new();
            for &p in list {
                if p == 0 || (p as usize) > total {
                    return Err(PrizelError::structured(
                        ErrorPayload::PdfPageOutOfRange {
                            page: p as usize,
                            total,
                        },
                        format!("Sayfa numarası sınır dışında: {p} (toplam {total} sayfa)"),
                    ));
                }
                set.insert(p);
            }
            set
        }
    };

    for &page_num in &target_pages {
        if let Some(&page_id) = pages_map.get(&page_num) {
            materialize_inherited_page_attrs(&mut doc, page_id);
            let existing = read_effective_page_rotation(&doc, page_id);
            let next_rot = (existing + rotation.degrees()).rem_euclid(360);
            if let Ok(Object::Dictionary(ref mut dict)) = doc.get_object_mut(page_id) {
                dict.set(b"Rotate".to_vec(), Object::Integer(next_rot));
            }
        }
    }

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|source| PrizelError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }

    doc.save(output_path)
        .map_err(|err| PrizelError::ConversionFailed {
            engine,
            detail: format!("PDF kaydedilemedi: {err}"),
        })?;

    Ok(target_pages.len())
}

pub fn pdf_page_count(path: &Path) -> Result<usize, PrizelError> {
    let doc = load_pdf(path)?;
    Ok(doc.get_pages().len())
}

/// Parses page range expressions like `"1-3, 5, 7-9"` into validated 1-based page numbers.
pub fn parse_page_ranges(spec: &str, total_pages: usize) -> Result<Vec<u32>, PrizelError> {
    if total_pages == 0 {
        return Err(PrizelError::structured(
            ErrorPayload::PdfNoPages,
            "PDF dosyasında sayfa yok",
        ));
    }

    let mut result = Vec::new();
    for raw_part in spec.split(',') {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((start_s, end_s)) = part.split_once('-') {
            let start = start_s.trim().parse::<u32>().map_err(|_| {
                PrizelError::structured(
                    ErrorPayload::PdfInvalidPageNumber {
                        value: start_s.to_string(),
                    },
                    format!("Geçersiz sayfa numarası: '{start_s}'"),
                )
            })?;
            let end = end_s.trim().parse::<u32>().map_err(|_| {
                PrizelError::structured(
                    ErrorPayload::PdfInvalidPageNumber {
                        value: end_s.to_string(),
                    },
                    format!("Geçersiz sayfa numarası: '{end_s}'"),
                )
            })?;
            if start == 0 || end == 0 || start > end || (end as usize) > total_pages {
                return Err(PrizelError::structured(
                    ErrorPayload::PdfInvalidPageRange {
                        value: part.to_string(),
                        total: total_pages,
                    },
                    format!("Geçersiz sayfa aralığı: '{part}' (toplam {total_pages} sayfa)"),
                ));
            }
            for page in start..=end {
                result.push(page);
            }
        } else {
            let page = part.parse::<u32>().map_err(|_| {
                PrizelError::structured(
                    ErrorPayload::PdfInvalidPageNumber {
                        value: part.to_string(),
                    },
                    format!("Geçersiz sayfa numarası: '{part}'"),
                )
            })?;
            if page == 0 || (page as usize) > total_pages {
                return Err(PrizelError::structured(
                    ErrorPayload::PdfPageOutOfRange {
                        page: page as usize,
                        total: total_pages,
                    },
                    format!("Sayfa numarası sınır dışında: {page} (toplam {total_pages} sayfa)"),
                ));
            }
            result.push(page);
        }
    }

    if result.is_empty() {
        return Err(PrizelError::structured(
            ErrorPayload::PdfRangeEmpty,
            "En az bir sayfa numarası veya aralığı girmelisin (ör. 1-3, 5)",
        ));
    }

    Ok(result)
}

pub fn merge_pdfs_sync(inputs: &[PathBuf], output_path: &Path) -> Result<usize, PrizelError> {
    if inputs.len() < 2 {
        return Err(PrizelError::structured(
            ErrorPayload::PdfMergeNeedsTwo,
            "PDF birleştirmek için en az 2 dosya seçilmelidir",
        ));
    }

    let mut pairs = Vec::with_capacity(inputs.len());
    for path in inputs {
        let doc = load_pdf(path)?;
        let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
        if pages.is_empty() {
            let display = path.display().to_string();
            return Err(PrizelError::structured(
                ErrorPayload::PdfEmptyFile {
                    path: display.clone(),
                },
                format!("PDF boş: {display}"),
            ));
        }
        pairs.push((doc, pages));
    }

    build_combined_pdf(pairs, output_path)
}

pub fn split_pdf_extract_range_sync(
    input: &Path,
    pages_1based: &[u32],
    output_path: &Path,
) -> Result<usize, PrizelError> {
    if pages_1based.is_empty() {
        return Err(PrizelError::structured(
            ErrorPayload::PdfExtractEmpty,
            "Çıkarılacak sayfa listesi boş",
        ));
    }
    let doc = load_pdf(input)?;
    let total = doc.get_pages().len();
    for &p in pages_1based {
        if p == 0 || (p as usize) > total {
            return Err(PrizelError::structured(
                ErrorPayload::PdfPageOutOfRange {
                    page: p as usize,
                    total,
                },
                format!("Sayfa numarası sınır dışında: {p} (toplam {total} sayfa)"),
            ));
        }
    }
    build_combined_pdf(vec![(doc, pages_1based.to_vec())], output_path)
}

pub fn split_pdf_all_pages_sync(
    input: &Path,
    out_dir: &Path,
    stem: &str,
    policy: ConflictPolicy,
) -> Result<(PathBuf, Vec<PathBuf>), PrizelError> {
    let source_doc = load_pdf(input)?;
    let total = source_doc.get_pages().len();
    if total == 0 {
        return Err(PrizelError::structured(
            ErrorPayload::PdfNoPages,
            "PDF dosyasında sayfa yok",
        ));
    }

    let subfolder = resolve_output_dir_path(out_dir, &format!("{stem}_pages"), policy)?;
    fs::create_dir_all(&subfolder).map_err(|source| PrizelError::Io {
        path: subfolder.display().to_string(),
        source,
    })?;

    let width = total.to_string().len().max(2);
    let mut created = Vec::with_capacity(total);
    for page_num in 1..=(total as u32) {
        let out_file = subfolder.join(format!("page_{page_num:0width$}.pdf"));
        build_combined_pdf(vec![(source_doc.clone(), vec![page_num])], &out_file)?;
        created.push(out_file);
    }

    Ok((subfolder, created))
}

fn load_pdf(path: &Path) -> Result<Document, PrizelError> {
    Document::load(path).map_err(|err| PrizelError::ConversionFailed {
        engine: EngineId::NativeRust.display_name().to_string(),
        detail: format!("PDF okunamadı ({}): {err}", path.display()),
    })
}

fn materialize_inherited_page_attrs(doc: &mut Document, page_id: ObjectId) {
    let mut inherited: Vec<(Vec<u8>, Object)> = Vec::new();
    let mut current_parent = doc
        .get_object(page_id)
        .ok()
        .and_then(|o| o.as_dict().ok())
        .and_then(|d| d.get(b"Parent").ok())
        .and_then(|o| o.as_reference().ok());

    let page_existing: Vec<Vec<u8>> = doc
        .get_object(page_id)
        .ok()
        .and_then(|o| o.as_dict().ok())
        .map(|d| d.iter().map(|(k, _)| k.clone()).collect())
        .unwrap_or_default();

    let mut depth = 0usize;
    while let Some(parent_id) = current_parent {
        if depth > 32 {
            break;
        }
        depth += 1;
        let Ok(parent_obj) = doc.get_object(parent_id) else {
            break;
        };
        let Ok(parent_dict) = parent_obj.as_dict() else {
            break;
        };
        for &key in INHERITED_PAGE_KEYS {
            let already_present = page_existing.iter().any(|k| k.as_slice() == key)
                || inherited.iter().any(|(k, _)| k.as_slice() == key);
            if !already_present {
                if let Ok(val) = parent_dict.get(key) {
                    inherited.push((key.to_vec(), val.clone()));
                }
            }
        }
        current_parent = parent_dict
            .get(b"Parent")
            .ok()
            .and_then(|o| o.as_reference().ok());
    }

    if !inherited.is_empty() {
        if let Ok(Object::Dictionary(ref mut dict)) = doc.get_object_mut(page_id) {
            for (k, v) in inherited {
                dict.set(k, v);
            }
        }
    }
}

fn build_combined_pdf(
    sources: Vec<(Document, Vec<u32>)>,
    output_path: &Path,
) -> Result<usize, PrizelError> {
    let engine = EngineId::NativeRust.display_name().to_string();
    let mut max_id = 1u32;
    let mut collected_pages: Vec<(ObjectId, Object)> = Vec::new();
    let mut collected_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();

    for (mut doc, selected_pages) in sources {
        let orig_pages = doc.get_pages();
        for &page_num in &selected_pages {
            if let Some(&orig_id) = orig_pages.get(&page_num) {
                materialize_inherited_page_attrs(&mut doc, orig_id);
            }
        }

        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        let renumbered_pages = doc.get_pages();
        let mut selected_ids = Vec::with_capacity(selected_pages.len());
        for page_num in selected_pages {
            if let Some(&pid) = renumbered_pages.get(&page_num) {
                if let Ok(obj) = doc.get_object(pid) {
                    selected_ids.push(pid);
                    collected_pages.push((pid, obj.clone()));
                }
            }
        }

        for (obj_id, obj) in doc.objects {
            if selected_ids.contains(&obj_id) {
                continue;
            }
            if let Ok(dict) = obj.as_dict() {
                if let Ok(type_name) = dict.get(b"Type").and_then(Object::as_name) {
                    if type_name == b"Catalog" || type_name == b"Pages" || type_name == b"Page" {
                        continue;
                    }
                }
            }
            collected_objects.insert(obj_id, obj);
        }
    }

    if collected_pages.is_empty() {
        return Err(PrizelError::ConversionFailed {
            engine,
            detail: "Çıktı PDF için sayfa bulunamadı".to_string(),
        });
    }

    let mut out_doc = Document::with_version("1.5");
    out_doc.max_id = max_id;

    let pages_id = out_doc.new_object_id();
    let catalog_id = out_doc.new_object_id();

    for (obj_id, obj) in collected_objects {
        out_doc.objects.insert(obj_id, obj);
    }

    let mut kids: Vec<Object> = Vec::with_capacity(collected_pages.len());
    let mut final_page_count = 0usize;

    for (orig_pid, page_obj) in collected_pages {
        // Handle duplicate page selections safely (e.g. "1, 1") by assigning a fresh object ID
        let target_pid = if out_doc.objects.contains_key(&orig_pid) {
            out_doc.new_object_id()
        } else {
            orig_pid
        };
        let mut dict = page_obj.as_dict().cloned().unwrap_or_default();
        dict.set(b"Parent".to_vec(), Object::Reference(pages_id));
        out_doc.objects.insert(target_pid, Object::Dictionary(dict));
        kids.push(Object::Reference(target_pid));
        final_page_count += 1;
    }

    let pages_dict = dictionary! {
        "Type" => "Pages",
        "Kids" => kids,
        "Count" => final_page_count as i64,
    };
    out_doc
        .objects
        .insert(pages_id, Object::Dictionary(pages_dict));

    let catalog_dict = dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    };
    out_doc
        .objects
        .insert(catalog_id, Object::Dictionary(catalog_dict));

    out_doc.trailer.set("Root", catalog_id);
    out_doc.prune_objects();
    out_doc.renumber_objects();

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|source| PrizelError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }

    out_doc.save(output_path).map_err(|err| PrizelError::ConversionFailed {
        engine,
        detail: format!("PDF kaydedilemedi: {err}"),
    })?;

    Ok(final_page_count)
}
