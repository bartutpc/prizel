use crate::converter::{
    convert_file_with_hooks, resolve_route, ConversionOptions, ConversionRequest, ProgressCallback,
};
use crate::engines::{EngineId, EngineRegistry};
use crate::error::{ErrorPayload, PrizelError};
use crate::format::{detect_from_path, Format};
use crate::paths::resolve_effective_output_dir;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, Semaphore};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

pub const MAX_LIBREOFFICE_CONCURRENCY: usize = 2;
pub const MAX_FFMPEG_CONCURRENCY: usize = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobItem {
    pub id: String,
    pub input_path: PathBuf,
    pub target_format: Format,
    #[serde(default)]
    pub options: Option<ConversionOptions>,
    #[serde(default)]
    pub relative_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running {
        engine: EngineId,
        engine_name: String,
        progress: Option<u8>,
    },
    Completed {
        output_path: PathBuf,
        output_files: Vec<PathBuf>,
        output_count: usize,
        engine: EngineId,
        engine_name: String,
        duration_ms: u64,
        output_size_bytes: u64,
    },
    Failed {
        error: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error_payload: Option<ErrorPayload>,
    },
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobUpdate {
    pub job_id: String,
    pub status: JobStatus,
}

#[derive(Clone, Default)]
pub struct QueueController {
    cancel_all: CancellationToken,
    job_tokens: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

impl QueueController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_job(&self, job_id: &str) -> CancellationToken {
        let mut guard = self.job_tokens.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard.get(job_id) {
            return existing.clone();
        }
        let token = self.cancel_all.child_token();
        guard.insert(job_id.to_string(), token.clone());
        token
    }

    pub fn cancel_job(&self, job_id: &str) {
        if let Ok(guard) = self.job_tokens.lock() {
            if let Some(token) = guard.get(job_id) {
                token.cancel();
            }
        }
    }

    pub fn cancel_all(&self) {
        self.cancel_all.cancel();
        if let Ok(guard) = self.job_tokens.lock() {
            for token in guard.values() {
                token.cancel();
            }
        }
    }

    pub fn is_all_cancelled(&self) -> bool {
        self.cancel_all.is_cancelled()
    }

    fn finish_job(&self, job_id: &str) {
        if let Ok(mut guard) = self.job_tokens.lock() {
            guard.remove(job_id);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn run_parallel_queue<F>(
    items: Vec<JobItem>,
    output_dir: Option<PathBuf>,
    default_options: ConversionOptions,
    engines: Arc<EngineRegistry>,
    timeout: Duration,
    max_concurrency: usize,
    controller: &QueueController,
    mut on_update: F,
) where
    F: FnMut(JobUpdate),
{
    let limit = max_concurrency.clamp(1, 8);
    let global_sem = Arc::new(Semaphore::new(limit));
    let lo_sem = Arc::new(Semaphore::new(limit.min(MAX_LIBREOFFICE_CONCURRENCY)));
    let ffmpeg_sem = Arc::new(Semaphore::new(limit.min(MAX_FFMPEG_CONCURRENCY)));
    let commit_lock = Arc::new(Mutex::new(()));

    let (tx, mut rx) = mpsc::unbounded_channel::<JobUpdate>();
    let mut join_set = JoinSet::new();

    for item in items {
        let job_token = controller.register_job(&item.id);
        let controller_clone = controller.clone();
        let tx = tx.clone();
        let engines = Arc::clone(&engines);
        let global_sem = Arc::clone(&global_sem);
        let lo_sem = Arc::clone(&lo_sem);
        let ffmpeg_sem = Arc::clone(&ffmpeg_sem);
        let commit_lock = Arc::clone(&commit_lock);
        let out_dir = output_dir.clone();
        let def_opts = default_options.clone();

        join_set.spawn(async move {
            let job_id = item.id;

            if job_token.is_cancelled() {
                controller_clone.finish_job(&job_id);
                let _ = tx.send(JobUpdate {
                    job_id,
                    status: JobStatus::Cancelled,
                });
                return;
            }

            let source = match detect_from_path(&item.input_path) {
                Ok(fmt) => fmt,
                Err(err) => {
                    let error_payload = Some(err.to_payload());
                    controller_clone.finish_job(&job_id);
                    let _ = tx.send(JobUpdate {
                        job_id,
                        status: JobStatus::Failed {
                            error: err.to_string(),
                            error_payload,
                        },
                    });
                    return;
                }
            };

            let route = match resolve_route(source, item.target_format, &engines) {
                Ok(r) => r,
                Err(err) => {
                    let error_payload = Some(err.to_payload());
                    controller_clone.finish_job(&job_id);
                    let _ = tx.send(JobUpdate {
                        job_id,
                        status: JobStatus::Failed {
                            error: err.to_string(),
                            error_payload,
                        },
                    });
                    return;
                }
            };

            // Fixed lock acquisition order: global_sem -> engine_sem (prevents deadlocks).
            let global_permit = tokio::select! {
                res = Arc::clone(&global_sem).acquire_owned() => match res {
                    Ok(permit) => permit,
                    Err(_) => {
                        controller_clone.finish_job(&job_id);
                        let _ = tx.send(JobUpdate { job_id, status: JobStatus::Cancelled });
                        return;
                    }
                },
                () = job_token.cancelled() => {
                    controller_clone.finish_job(&job_id);
                    let _ = tx.send(JobUpdate { job_id, status: JobStatus::Cancelled });
                    return;
                }
            };

            let engine_sem = match route.engine {
                EngineId::LibreOffice => Some(Arc::clone(&lo_sem)),
                EngineId::Ffmpeg => Some(Arc::clone(&ffmpeg_sem)),
                _ => None,
            };

            let engine_permit = if let Some(sem) = engine_sem {
                let p = tokio::select! {
                    res = sem.acquire_owned() => match res {
                        Ok(permit) => permit,
                        Err(_) => {
                            drop(global_permit);
                            controller_clone.finish_job(&job_id);
                            let _ = tx.send(JobUpdate { job_id, status: JobStatus::Cancelled });
                            return;
                        }
                    },
                    () = job_token.cancelled() => {
                        drop(global_permit);
                        controller_clone.finish_job(&job_id);
                        let _ = tx.send(JobUpdate { job_id, status: JobStatus::Cancelled });
                        return;
                    }
                };
                Some(p)
            } else {
                None
            };

            let initial_progress = if route.engine == EngineId::Ffmpeg {
                Some(0)
            } else {
                None
            };

            let _ = tx.send(JobUpdate {
                job_id: job_id.clone(),
                status: JobStatus::Running {
                    engine: route.engine,
                    engine_name: route.engine_name.clone(),
                    progress: initial_progress,
                },
            });

            let progress_cb: Option<ProgressCallback> = if route.engine == EngineId::Ffmpeg {
                let tx_p = tx.clone();
                let id_p = job_id.clone();
                let eng = route.engine;
                let eng_name = route.engine_name.clone();
                Some(Arc::new(move |pct| {
                    let _ = tx_p.send(JobUpdate {
                        job_id: id_p.clone(),
                        status: JobStatus::Running {
                            engine: eng,
                            engine_name: eng_name.clone(),
                            progress: Some(pct),
                        },
                    });
                }))
            } else {
                None
            };

            let eff_opts = item.options.unwrap_or(def_opts);
            let job_output_dir = resolve_effective_output_dir(
                out_dir.as_deref(),
                item.relative_dir.as_deref(),
                eff_opts.preserve_folder_structure,
            );
            let req = ConversionRequest {
                input_path: item.input_path,
                target_format: item.target_format,
                output_dir: job_output_dir,
                options: eff_opts,
            };

            let status = match convert_file_with_hooks(
                &req,
                &engines,
                timeout,
                job_token,
                Some(commit_lock),
                progress_cb,
            )
            .await
            {
                Ok(res) => JobStatus::Completed {
                    output_path: res.output_path,
                    output_files: res.output_files,
                    output_count: res.output_count,
                    engine: res.engine,
                    engine_name: res.engine_name,
                    duration_ms: res.duration_ms,
                    output_size_bytes: res.output_size_bytes,
                },
                Err(PrizelError::Cancelled) => JobStatus::Cancelled,
                Err(err) => JobStatus::Failed {
                    error: err.to_string(),
                    error_payload: Some(err.to_payload()),
                },
            };

            drop(engine_permit);
            drop(global_permit);
            controller_clone.finish_job(&job_id);
            let _ = tx.send(JobUpdate { job_id, status });
        });
    }

    drop(tx);

    while let Some(update) = rx.recv().await {
        on_update(update);
    }

    while join_set.join_next().await.is_some() {}
}

pub async fn run_sequential_queue<F>(
    items: Vec<JobItem>,
    output_dir: Option<PathBuf>,
    default_options: ConversionOptions,
    engines: &EngineRegistry,
    timeout: Duration,
    controller: &QueueController,
    on_update: F,
) where
    F: FnMut(JobUpdate),
{
    run_parallel_queue(
        items,
        output_dir,
        default_options,
        Arc::new(engines.clone()),
        timeout,
        1,
        controller,
        on_update,
    )
    .await;
}
