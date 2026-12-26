use morpho_core::config::{AppConfig, ConfigStore};
use morpho_core::converter::{inspect_file, ConversionOptions, InspectedFile};
use morpho_core::engines::{EngineInfo, EngineRegistry};
use morpho_core::paths::cleanup_stale_temp_dirs;
use morpho_core::queue::{run_sequential_queue, JobItem, JobUpdate, QueueController};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

struct AppState {
    engines: Mutex<EngineRegistry>,
    config_store: ConfigStore,
    config: Mutex<AppConfig>,
    active_queue: Arc<Mutex<Option<QueueController>>>,
}

#[tauri::command]
fn get_engines(state: State<'_, AppState>) -> Vec<EngineInfo> {
    let guard = state.engines.lock().expect("engines lock");
    guard.list().to_vec()
}

#[tauri::command]
fn refresh_engines(state: State<'_, AppState>) -> Vec<EngineInfo> {
    let fresh = EngineRegistry::detect_all();
    let list = fresh.list().to_vec();
    let mut guard = state.engines.lock().expect("engines lock");
    *guard = fresh;
    list
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    let guard = state.config.lock().expect("config lock");
    guard.clone()
}

#[tauri::command]
fn save_config(state: State<'_, AppState>, config: AppConfig) -> Result<AppConfig, String> {
    let saved = state
        .config_store
        .save(&config)
        .map_err(|err| err.to_string())?;
    let mut guard = state.config.lock().expect("config lock");
    *guard = saved.clone();
    Ok(saved)
}

#[tauri::command]
fn reset_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    let defaults = AppConfig::default();
    let saved = state
        .config_store
        .save(&defaults)
        .map_err(|err| err.to_string())?;
    let mut guard = state.config.lock().expect("config lock");
    *guard = saved.clone();
    Ok(saved)
}

#[tauri::command]
fn get_config_path(state: State<'_, AppState>) -> String {
    state.config_store.config_file_path().display().to_string()
}

#[tauri::command]
fn cleanup_temp() -> usize {
    cleanup_stale_temp_dirs()
}

#[tauri::command]
fn inspect_files(paths: Vec<String>, state: State<'_, AppState>) -> Vec<InspectedFile> {
    let engines = state.engines.lock().expect("engines lock").clone();
    paths
        .into_iter()
        .map(|p| inspect_file(&PathBuf::from(p), &engines))
        .collect()
}

#[tauri::command]
fn start_queue(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<JobItem>,
    output_dir: Option<String>,
) -> Result<(), String> {
    if items.is_empty() {
        return Err("Dönüştürülecek dosya seçilmedi".to_string());
    }

    let controller = {
        let mut active = state.active_queue.lock().expect("queue lock");
        if active.is_some() {
            return Err("Zaten çalışan bir dönüştürme kuyruğu var".to_string());
        }
        let ctrl = QueueController::new();
        *active = Some(ctrl.clone());
        ctrl
    };

    let engines = state.engines.lock().expect("engines lock").clone();
    let config = state.config.lock().expect("config lock").clone();
    let default_options = ConversionOptions::from(&config);
    let timeout = Duration::from_secs(config.timeout_secs);
    let out_dir = output_dir
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or(config.default_output_dir);
    let active_queue = Arc::clone(&state.active_queue);

    tauri::async_runtime::spawn(async move {
        let app_for_updates = app.clone();
        run_sequential_queue(
            items,
            out_dir,
            default_options,
            &engines,
            timeout,
            &controller,
            move |update: JobUpdate| {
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
fn reveal_file(app: AppHandle, path: String) -> Result<(), String> {
    app.opener()
        .reveal_item_in_dir(PathBuf::from(path))
        .map_err(|err| format!("Dosya klasörde gösterilemedi: {err}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    cleanup_stale_temp_dirs();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_engines,
            refresh_engines,
            get_config,
            save_config,
            reset_config,
            get_config_path,
            cleanup_temp,
            inspect_files,
            start_queue,
            cancel_job,
            cancel_all,
            reveal_file,
        ])
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("morpho-config"));
            let config_store = ConfigStore::new(config_dir);
            let config = config_store.load();

            app.manage(AppState {
                engines: Mutex::new(EngineRegistry::detect_all()),
                config_store,
                config: Mutex::new(config),
                active_queue: Arc::new(Mutex::new(None)),
            });

            let _ = app.get_webview_window("main");
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Morpho başlatılırken hata oluştu");
}
