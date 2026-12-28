#[cfg(desktop)]
mod engine_installer;
#[cfg(desktop)]
mod update_checker;

use prizel_core::config::{AppConfig, ConfigStore};
use prizel_core::converter::{inspect_file, ConversionOptions, InspectedFile};
use prizel_core::engines::{
    detect_host_platform, EngineId, EngineInfo, EngineRegistry, HostPlatform,
};
use prizel_core::error::ErrorPayload;
use prizel_core::format::{clean_file_stem, detect_from_path, Format};
use prizel_core::history::{HistoryEntry, HistoryStore};
use prizel_core::image_conv::write_images_as_pdf;
use prizel_core::paths::{
    cleanup_stale_temp_dirs, expand_input_paths, extract_file_args, resolve_output_path,
    resolve_output_path_protected, ExpandPathsResult,
};
use prizel_core::pdf_tools::{
    merge_pdfs_sync, parse_page_ranges, pdf_page_count, rotate_pdf_pages_sync,
    split_pdf_all_pages_sync, split_pdf_extract_range_sync, PdfRotation,
};
use prizel_core::queue::{run_parallel_queue, JobItem, JobStatus, JobUpdate, QueueController};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio_util::sync::CancellationToken;

struct AppState {
    engines: Arc<Mutex<EngineRegistry>>,
    managed_engines_dir: Option<PathBuf>,
    config_store: ConfigStore,
    config: Arc<Mutex<AppConfig>>,
    config_io_lock: Arc<Mutex<()>>,
    history_store: Arc<Mutex<HistoryStore>>,
    active_queue: Arc<Mutex<Option<QueueController>>>,
    active_engine_install: Arc<Mutex<Option<CancellationToken>>>,
    pending_files: Mutex<Vec<String>>,
    frontend_ready: AtomicBool,
}

#[derive(Debug, Clone, Serialize)]
struct PdfToolResult {
    output_path: PathBuf,
    output_files: Vec<PathBuf>,
    output_count: usize,
    page_count: usize,
    duration_ms: u64,
    output_size_bytes: u64,
}

#[tauri::command]
fn get_engines(state: State<'_, AppState>) -> Vec<EngineInfo> {
    let guard = state.engines.lock().expect("engines lock");
    guard.list().to_vec()
}

#[tauri::command]
async fn get_host_platform() -> HostPlatform {
    tokio::task::spawn_blocking(detect_host_platform)
        .await
        .unwrap_or(HostPlatform::LinuxOther)
}

#[tauri::command]
async fn refresh_engines(state: State<'_, AppState>) -> Result<Vec<EngineInfo>, ErrorPayload> {
    let managed_dir = state.managed_engines_dir.clone();
    let engines = Arc::clone(&state.engines);
    tokio::task::spawn_blocking(move || {
        let fresh = EngineRegistry::detect_all_with_managed_dir(managed_dir.as_deref());
        let list = fresh.list().to_vec();
        let mut guard = engines.lock().expect("engines lock");
        *guard = fresh;
        list
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })
}

#[cfg(desktop)]
#[tauri::command]
fn get_engine_install_plan(
    state: State<'_, AppState>,
) -> Vec<engine_installer::EngineInstallPlanItem> {
    let platform = detect_host_platform();
    let guard = state.engines.lock().expect("engines lock");
    engine_installer::build_install_plan(platform, &guard)
}

#[cfg(desktop)]
#[tauri::command]
async fn install_engines(
    app: AppHandle,
    state: State<'_, AppState>,
    engine_ids: Vec<EngineId>,
) -> Result<Vec<EngineInfo>, ErrorPayload> {
    let managed_dir = state
        .managed_engines_dir
        .clone()
        .or_else(prizel_core::engines::managed_engines_dir)
        .ok_or_else(|| ErrorPayload::InvalidInput {
            detail: "Yönetilen motor klasörü belirlenemedi.".to_string(),
        })?;

    let cancel = {
        let mut active = state
            .active_engine_install
            .lock()
            .expect("active_engine_install lock");
        if active.is_some() {
            return Err(ErrorPayload::InvalidInput {
                detail: "Zaten devam eden bir motor kurulumu var.".to_string(),
            });
        }
        let token = CancellationToken::new();
        *active = Some(token.clone());
        token
    };

    let registry_snapshot = state.engines.lock().expect("engines lock").clone();
    let platform = detect_host_platform();
    let app_for_progress = app.clone();
    let active_install = Arc::clone(&state.active_engine_install);

    let install_result = engine_installer::install_engines(
        platform,
        &managed_dir,
        &engine_ids,
        &registry_snapshot,
        &cancel,
        move |progress| {
            let _ = app_for_progress.emit("engine:install-progress", &progress);
        },
    )
    .await;

    if let Ok(mut active) = active_install.lock() {
        *active = None;
    }

    let detect_dir = managed_dir.clone();
    let engines_lock = Arc::clone(&state.engines);
    let list = tokio::task::spawn_blocking(move || {
        let fresh = EngineRegistry::detect_all_with_managed_dir(Some(&detect_dir));
        let list = fresh.list().to_vec();
        let mut guard = engines_lock.lock().expect("engines lock");
        *guard = fresh;
        list
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?;
    let _ = app.emit("engines:updated", &list);

    match install_result {
        Ok(()) => Ok(list),
        Err(err) => Err(ErrorPayload::InvalidInput { detail: err }),
    }
}

#[cfg(desktop)]
#[tauri::command]
fn cancel_engine_install(state: State<'_, AppState>) {
    if let Ok(active) = state.active_engine_install.lock() {
        if let Some(token) = active.as_ref() {
            token.cancel();
        }
    }
}

#[cfg(desktop)]
#[tauri::command]
async fn uninstall_managed_engine(
    app: AppHandle,
    state: State<'_, AppState>,
    engine_id: EngineId,
) -> Result<Vec<EngineInfo>, ErrorPayload> {
    let managed_dir = state
        .managed_engines_dir
        .clone()
        .or_else(prizel_core::engines::managed_engines_dir)
        .ok_or_else(|| ErrorPayload::InvalidInput {
            detail: "Yönetilen motor klasörü belirlenemedi.".to_string(),
        })?;

    let dir_for_remove = managed_dir.clone();
    tokio::task::spawn_blocking(move || {
        engine_installer::uninstall_managed_pack(&dir_for_remove, engine_id)
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
    .map_err(|detail| ErrorPayload::InvalidInput { detail })?;

    let detect_dir = managed_dir.clone();
    let engines_lock = Arc::clone(&state.engines);
    let list = tokio::task::spawn_blocking(move || {
        let fresh = EngineRegistry::detect_all_with_managed_dir(Some(&detect_dir));
        let list = fresh.list().to_vec();
        let mut guard = engines_lock.lock().expect("engines lock");
        *guard = fresh;
        list
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?;
    let _ = app.emit("engines:updated", &list);
    Ok(list)
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    let guard = state.config.lock().expect("config lock");
    guard.clone()
}

#[tauri::command]
async fn save_config(
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, ErrorPayload> {
    let store = state.config_store.clone();
    let cfg_lock = Arc::clone(&state.config);
    let io_lock = Arc::clone(&state.config_io_lock);
    tokio::task::spawn_blocking(move || {
        let _io = io_lock.lock().expect("config io lock");
        let saved = store.save(&config).map_err(|err| err.to_payload())?;
        let mut guard = cfg_lock.lock().expect("config lock");
        *guard = saved.clone();
        Ok(saved)
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
}

#[tauri::command]
async fn reset_config(state: State<'_, AppState>) -> Result<AppConfig, ErrorPayload> {
    let store = state.config_store.clone();
    let cfg_lock = Arc::clone(&state.config);
    let io_lock = Arc::clone(&state.config_io_lock);
    tokio::task::spawn_blocking(move || {
        let _io = io_lock.lock().expect("config io lock");
        let defaults = AppConfig::default();
        let saved = store.save(&defaults).map_err(|err| err.to_payload())?;
        let mut guard = cfg_lock.lock().expect("config lock");
        *guard = saved.clone();
        Ok(saved)
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
}

#[tauri::command]
fn get_config_path(state: State<'_, AppState>) -> String {
    state.config_store.config_file_path().display().to_string()
}

#[tauri::command]
async fn get_history(state: State<'_, AppState>) -> Result<Vec<HistoryEntry>, ErrorPayload> {
    let history_store = Arc::clone(&state.history_store);
    tokio::task::spawn_blocking(move || {
        let guard = history_store.lock().expect("history lock");
        guard.load()
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })
}

#[tauri::command]
async fn remove_history_item(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<HistoryEntry>, ErrorPayload> {
    let history_store = Arc::clone(&state.history_store);
    tokio::task::spawn_blocking(move || {
        let guard = history_store.lock().expect("history lock");
        guard.remove(&id).map_err(|err| err.to_payload())
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
}

#[tauri::command]
async fn clear_history(state: State<'_, AppState>) -> Result<(), ErrorPayload> {
    let history_store = Arc::clone(&state.history_store);
    tokio::task::spawn_blocking(move || {
        let guard = history_store.lock().expect("history lock");
        guard.clear().map_err(|err| err.to_payload())
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
}

#[tauri::command]
async fn cleanup_temp() -> Result<usize, ErrorPayload> {
    tokio::task::spawn_blocking(cleanup_stale_temp_dirs)
        .await
        .map_err(|err| ErrorPayload::InvalidInput {
            detail: err.to_string(),
        })
}

#[tauri::command]
async fn get_image_thumbnail(path: String) -> Result<String, ErrorPayload> {
    tokio::task::spawn_blocking(move || {
        prizel_core::image_conv::generate_thumbnail_data_url(std::path::Path::new(&path), 96)
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
    .map_err(|err| err.to_payload())
}

#[tauri::command]
async fn inspect_pdf(path: String) -> Result<usize, ErrorPayload> {
    tokio::task::spawn_blocking(move || pdf_page_count(std::path::Path::new(&path)))
        .await
        .map_err(|err| ErrorPayload::InvalidInput {
            detail: err.to_string(),
        })?
        .map_err(|err| err.to_payload())
}

fn sanitize_pdf_stem(name: &str, fallback: &str) -> String {
    let trimmed = name.trim();
    let without_ext = if trimmed.to_ascii_lowercase().ends_with(".pdf") && trimmed.len() > 4 {
        &trimmed[..trimmed.len() - 4]
    } else {
        trimmed
    };
    let cleaned: String = without_ext
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | '\0'))
        .collect();
    if cleaned.trim().is_empty() {
        fallback.to_string()
    } else {
        cleaned.trim().to_string()
    }
}

#[tauri::command]
async fn pdf_merge(
    inputs: Vec<String>,
    output_dir: String,
    output_name: String,
    state: State<'_, AppState>,
) -> Result<PdfToolResult, ErrorPayload> {
    let policy = state.config.lock().expect("config lock").conflict_policy;
    let paths: Vec<PathBuf> = inputs.into_iter().map(PathBuf::from).collect();
    let dir = PathBuf::from(output_dir);
    let stem = sanitize_pdf_stem(&output_name, "merged");

    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        let out_path =
            resolve_output_path(&dir, &stem, "pdf", policy).map_err(|e| e.to_payload())?;
        let page_count = merge_pdfs_sync(&paths, &out_path).map_err(|e| e.to_payload())?;
        let size = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
        Ok(PdfToolResult {
            output_path: out_path.clone(),
            output_files: vec![out_path],
            output_count: 1,
            page_count,
            duration_ms: started.elapsed().as_millis() as u64,
            output_size_bytes: size,
        })
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
}

#[tauri::command]
async fn pdf_split_range(
    input: String,
    ranges: String,
    output_dir: Option<String>,
    state: State<'_, AppState>,
) -> Result<PdfToolResult, ErrorPayload> {
    let policy = state.config.lock().expect("config lock").conflict_policy;
    let input_path = PathBuf::from(input);
    let custom_dir = output_dir
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        let total = pdf_page_count(&input_path).map_err(|e| e.to_payload())?;
        let pages = parse_page_ranges(&ranges, total).map_err(|e| e.to_payload())?;
        let stem = format!("{}_selected", clean_file_stem(&input_path));
        let target_dir = custom_dir
            .or_else(|| input_path.parent().map(std::path::Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        let out_path =
            resolve_output_path(&target_dir, &stem, "pdf", policy).map_err(|e| e.to_payload())?;
        let page_count = split_pdf_extract_range_sync(&input_path, &pages, &out_path)
            .map_err(|e| e.to_payload())?;
        let size = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
        Ok(PdfToolResult {
            output_path: out_path.clone(),
            output_files: vec![out_path],
            output_count: 1,
            page_count,
            duration_ms: started.elapsed().as_millis() as u64,
            output_size_bytes: size,
        })
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
}

#[tauri::command]
async fn pdf_split_all(
    input: String,
    output_dir: Option<String>,
    state: State<'_, AppState>,
) -> Result<PdfToolResult, ErrorPayload> {
    let policy = state.config.lock().expect("config lock").conflict_policy;
    let input_path = PathBuf::from(input);
    let custom_dir = output_dir
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        let stem = clean_file_stem(&input_path);
        let target_dir = custom_dir
            .or_else(|| input_path.parent().map(std::path::Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        let (subfolder, created) =
            split_pdf_all_pages_sync(&input_path, &target_dir, &stem, policy)
                .map_err(|e| e.to_payload())?;
        let total_size: u64 = created
            .iter()
            .filter_map(|p| fs::metadata(p).ok().map(|m| m.len()))
            .sum();
        let count = created.len();
        Ok(PdfToolResult {
            output_path: subfolder,
            output_files: created,
            output_count: count,
            page_count: count,
            duration_ms: started.elapsed().as_millis() as u64,
            output_size_bytes: total_size,
        })
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
}

#[tauri::command]
async fn pdf_rotate(
    input: String,
    degrees: i32,
    ranges: Option<String>,
    output_dir: Option<String>,
    state: State<'_, AppState>,
) -> Result<PdfToolResult, ErrorPayload> {
    let policy = state.config.lock().expect("config lock").conflict_policy;
    let rotation = PdfRotation::from_degrees(degrees).map_err(|e| e.to_payload())?;
    let input_path = PathBuf::from(input);
    let custom_dir = output_dir
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let range_spec = ranges
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        let selected_pages = match range_spec {
            Some(spec) => {
                let total = pdf_page_count(&input_path).map_err(|e| e.to_payload())?;
                Some(parse_page_ranges(&spec, total).map_err(|e| e.to_payload())?)
            }
            None => None,
        };
        let stem = format!("{}_rotated", clean_file_stem(&input_path));
        let target_dir = custom_dir
            .or_else(|| input_path.parent().map(std::path::Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        let out_path = resolve_output_path_protected(
            &target_dir,
            &stem,
            "pdf",
            policy,
            &input_path,
        )
        .map_err(|e| e.to_payload())?;
        let page_count = rotate_pdf_pages_sync(
            &input_path,
            rotation,
            selected_pages.as_deref(),
            &out_path,
        )
        .map_err(|e| e.to_payload())?;
        let size = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
        Ok(PdfToolResult {
            output_path: out_path.clone(),
            output_files: vec![out_path],
            output_count: 1,
            page_count,
            duration_ms: started.elapsed().as_millis() as u64,
            output_size_bytes: size,
        })
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
}

#[tauri::command]
async fn images_to_single_pdf(
    inputs: Vec<String>,
    output_dir: String,
    output_name: String,
    jpeg_quality: u8,
    state: State<'_, AppState>,
) -> Result<PdfToolResult, ErrorPayload> {
    let policy = state.config.lock().expect("config lock").conflict_policy;
    let paths: Vec<PathBuf> = inputs.into_iter().map(PathBuf::from).collect();
    let dir = PathBuf::from(output_dir);
    let stem = sanitize_pdf_stem(&output_name, "gallery");

    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        let out_path =
            resolve_output_path(&dir, &stem, "pdf", policy).map_err(|e| e.to_payload())?;
        let page_count = write_images_as_pdf(&paths, &out_path, jpeg_quality)
            .map_err(|e| e.to_payload())?;
        let size = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
        Ok(PdfToolResult {
            output_path: out_path.clone(),
            output_files: vec![out_path],
            output_count: 1,
            page_count,
            duration_ms: started.elapsed().as_millis() as u64,
            output_size_bytes: size,
        })
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })?
}

#[derive(Debug, Clone, Serialize)]
struct InspectedPathEntry {
    #[serde(flatten)]
    file: InspectedFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relative_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
struct ExpandedInspectResult {
    entries: Vec<InspectedPathEntry>,
    truncated: bool,
    depth_limited: bool,
    skipped_symlinks: usize,
    skipped_hidden: usize,
}

#[tauri::command]
async fn inspect_files(
    paths: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<InspectedFile>, ErrorPayload> {
    let engines = state.engines.lock().expect("engines lock").clone();
    tokio::task::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|p| inspect_file(&PathBuf::from(p), &engines))
            .collect()
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })
}

#[tauri::command]
async fn expand_paths(paths: Vec<String>) -> Result<ExpandPathsResult, ErrorPayload> {
    let input_paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    tokio::task::spawn_blocking(move || expand_input_paths(&input_paths))
        .await
        .map_err(|err| ErrorPayload::InvalidInput {
            detail: err.to_string(),
        })
}

#[tauri::command]
async fn inspect_paths(
    paths: Vec<String>,
    state: State<'_, AppState>,
) -> Result<ExpandedInspectResult, ErrorPayload> {
    let engines = state.engines.lock().expect("engines lock").clone();
    let input_paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    tokio::task::spawn_blocking(move || {
        let expanded = expand_input_paths(&input_paths);
        let entries = expanded
            .files
            .into_iter()
            .map(|item| InspectedPathEntry {
                file: inspect_file(&item.path, &engines),
                relative_dir: item.relative_dir,
            })
            .collect();
        ExpandedInspectResult {
            entries,
            truncated: expanded.truncated,
            depth_limited: expanded.depth_limited,
            skipped_symlinks: expanded.skipped_symlinks,
            skipped_hidden: expanded.skipped_hidden,
        }
    })
    .await
    .map_err(|err| ErrorPayload::InvalidInput {
        detail: err.to_string(),
    })
}

#[tauri::command]
fn start_queue(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<JobItem>,
    output_dir: Option<String>,
) -> Result<(), ErrorPayload> {
    if items.is_empty() {
        return Err(ErrorPayload::QueueEmpty);
    }

    let controller = {
        let mut active = state.active_queue.lock().expect("queue lock");
        if active.is_some() {
            return Err(ErrorPayload::QueueAlreadyRunning);
        }
        let ctrl = QueueController::new();
        *active = Some(ctrl.clone());
        ctrl
    };

    let engines = Arc::new(state.engines.lock().expect("engines lock").clone());
    let config = state.config.lock().expect("config lock").clone();
    let default_options = ConversionOptions::from(&config);
    let timeout = Duration::from_secs(config.timeout_secs);
    let max_concurrency = config.max_concurrency;
    let out_dir = output_dir
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or(config.default_output_dir);
    let active_queue = Arc::clone(&state.active_queue);
    let history_store = Arc::clone(&state.history_store);

    let job_meta: HashMap<String, (PathBuf, Option<Format>, Format)> = items
        .iter()
        .map(|item| {
            let src = detect_from_path(&item.input_path).ok();
            (item.id.clone(), (item.input_path.clone(), src, item.target_format))
        })
        .collect();

    tauri::async_runtime::spawn(async move {
        let app_for_updates = app.clone();
        run_parallel_queue(
            items,
            out_dir,
            default_options,
            engines,
            timeout,
            max_concurrency,
            &controller,
            move |update: JobUpdate| {
                if let JobStatus::Completed {
                    output_path,
                    output_files,
                    output_count,
                    engine,
                    engine_name,
                    duration_ms,
                    output_size_bytes,
                } = &update.status
                {
                    if let Some((input_path, Some(source_format), target_format)) =
                        job_meta.get(&update.job_id)
                    {
                        let entry = HistoryEntry::new(
                            input_path.clone(),
                            *source_format,
                            *target_format,
                            output_path.clone(),
                            output_files.clone(),
                            *output_count,
                            engine_name.clone(),
                            *duration_ms,
                            *output_size_bytes,
                        )
                        .with_engine(*engine);
                        if let Ok(store) = history_store.lock() {
                            if let Ok(updated) = store.append(entry) {
                                let _ = app_for_updates.emit("history:updated", &updated);
                            }
                        }
                    }
                }
                let _ = app_for_updates.emit("queue:job-updated", &update);
            },
        )
        .await;

        if let Ok(mut active) = active_queue.lock() {
            *active = None;
        }
        let _ = app.emit("queue:finished", ());
    });

    Ok(())
}

#[tauri::command]
fn cancel_job(job_id: String, state: State<'_, AppState>) {
    if let Ok(active) = state.active_queue.lock() {
        if let Some(ctrl) = active.as_ref() {
            ctrl.cancel_job(&job_id);
        }
    }
}

#[tauri::command]
fn cancel_all(state: State<'_, AppState>) {
    if let Ok(active) = state.active_queue.lock() {
        if let Some(ctrl) = active.as_ref() {
            ctrl.cancel_all();
        }
    }
}

#[tauri::command]
async fn reveal_file(app: AppHandle, path: String) -> Result<(), ErrorPayload> {
    tokio::task::spawn_blocking(move || {
        app.opener()
            .reveal_item_in_dir(PathBuf::from(path))
            .map_err(|err| ErrorPayload::RevealFailed {
                detail: err.to_string(),
            })
    })
    .await
    .map_err(|err| ErrorPayload::RevealFailed {
        detail: err.to_string(),
    })?
}

#[tauri::command]
fn take_initial_files(state: State<'_, AppState>) -> Vec<String> {
    state.frontend_ready.store(true, Ordering::SeqCst);
    let mut pending = state.pending_files.lock().expect("pending_files lock");
    std::mem::take(&mut *pending)
}

#[cfg(desktop)]
#[tauri::command]
async fn check_for_updates() -> Result<update_checker::UpdateCheckResult, String> {
    update_checker::check_latest_release().await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    cleanup_stale_temp_dirs();

    let initial_cwd = std::env::current_dir().ok();
    let initial_files = extract_file_args(std::env::args(), initial_cwd.as_deref());

    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
        let paths = extract_file_args(argv, Some(std::path::Path::new(&cwd)));
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
        if !paths.is_empty() {
            if let Some(state) = app.try_state::<AppState>() {
                if state.frontend_ready.load(Ordering::SeqCst) {
                    let _ = app.emit("app:open-files", &paths);
                } else if let Ok(mut pending) = state.pending_files.lock() {
                    pending.extend(paths);
                }
            }
        }
    }));

    macro_rules! build_invoke_handler {
        ($($extra:path),* $(,)?) => {
            tauri::generate_handler![
                get_engines,
                get_host_platform,
                refresh_engines,
                get_config,
                save_config,
                reset_config,
                get_config_path,
                get_history,
                remove_history_item,
                clear_history,
                cleanup_temp,
                get_image_thumbnail,
                inspect_pdf,
                pdf_merge,
                pdf_split_range,
                pdf_split_all,
                pdf_rotate,
                images_to_single_pdf,
                inspect_files,
                expand_paths,
                inspect_paths,
                start_queue,
                cancel_job,
                cancel_all,
                reveal_file,
                take_initial_files,
                $($extra,)*
            ]
        };
    }

    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());

    #[cfg(desktop)]
    let builder = builder.invoke_handler(build_invoke_handler!(
        get_engine_install_plan,
        install_engines,
        cancel_engine_install,
        uninstall_managed_engine,
        check_for_updates,
    ));

    #[cfg(not(desktop))]
    let builder = builder.invoke_handler(build_invoke_handler!());

    builder
        .setup(move |app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("prizel-config"));
            let config_store = ConfigStore::new(config_dir.clone());
            let config = config_store.load();
            let history_store = Arc::new(Mutex::new(HistoryStore::new(config_dir)));
            let managed_engines_dir = app
                .path()
                .app_local_data_dir()
                .ok()
                .map(|d| d.join("engines"))
                .or_else(prizel_core::engines::managed_engines_dir);
            let engines =
                EngineRegistry::detect_all_with_managed_dir(managed_engines_dir.as_deref());

            app.manage(AppState {
                engines: Arc::new(Mutex::new(engines)),
                managed_engines_dir,
                config_store,
                config: Arc::new(Mutex::new(config)),
                config_io_lock: Arc::new(Mutex::new(())),
                history_store,
                active_queue: Arc::new(Mutex::new(None)),
                active_engine_install: Arc::new(Mutex::new(None)),
                pending_files: Mutex::new(initial_files),
                frontend_ready: AtomicBool::new(false),
            });

            let _ = app.get_webview_window("main");
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Prizel başlatılırken hata oluştu");
}
