use crate::converter::{convert_file, resolve_route, ConversionOptions, ConversionRequest};
use crate::engines::{EngineId, EngineRegistry};
use crate::error::MorphoError;
use crate::format::{detect_from_path, Format};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobItem {
    pub id: String,
    pub input_path: PathBuf,
    pub target_format: Format,
    #[serde(default)]
    pub options: Option<ConversionOptions>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running {
        engine: EngineId,
        engine_name: String,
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
    active_job: Arc<Mutex<Option<(String, CancellationToken)>>>,
}

impl QueueController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel_job(&self, job_id: &str) {
        if let Ok(guard) = self.active_job.lock() {
            if let Some((active_id, token)) = guard.as_ref() {
                if active_id == job_id {
                    token.cancel();
                }
            }
        }
    }

    pub fn cancel_all(&self) {
        self.cancel_all.cancel();
        if let Ok(guard) = self.active_job.lock() {
            if let Some((_, token)) = guard.as_ref() {
                token.cancel();
            }
        }
    }

    pub fn is_all_cancelled(&self) -> bool {
        self.cancel_all.is_cancelled()
    }

    fn begin_job(&self, job_id: &str) -> CancellationToken {
        let token = self.cancel_all.child_token();
        if let Ok(mut guard) = self.active_job.lock() {
            *guard = Some((job_id.to_string(), token.clone()));
        }
        token
    }

    fn finish_job(&self) {
        if let Ok(mut guard) = self.active_job.lock() {
            *guard = None;
        }
    }
}

pub async fn run_sequential_queue<F>(
    items: Vec<JobItem>,
    output_dir: Option<PathBuf>,
    default_options: ConversionOptions,
    engines: &EngineRegistry,
    timeout: Duration,
    controller: &QueueController,
    mut on_update: F,
) where
    F: FnMut(JobUpdate),
{
    for item in items {
        if controller.is_all_cancelled() {
            on_update(JobUpdate {
                job_id: item.id,
                status: JobStatus::Cancelled,
            });
            continue;
        }

        let source = match detect_from_path(&item.input_path) {
            Ok(fmt) => fmt,
            Err(err) => {
                on_update(JobUpdate {
                    job_id: item.id,
                    status: JobStatus::Failed {
                        error: err.to_string(),
                    },
                });
                continue;
            }
        };

        let route = match resolve_route(source, item.target_format, engines) {
            Ok(r) => r,
            Err(err) => {
                on_update(JobUpdate {
                    job_id: item.id,
                    status: JobStatus::Failed {
                        error: err.to_string(),
                    },
                });
                continue;
            }
        };

        let job_token = controller.begin_job(&item.id);
        on_update(JobUpdate {
            job_id: item.id.clone(),
            status: JobStatus::Running {
                engine: route.engine,
                engine_name: route.engine_name.clone(),
            },
        });

        let req = ConversionRequest {
            input_path: item.input_path,
            target_format: item.target_format,
            output_dir: output_dir.clone(),
            options: item.options.unwrap_or_else(|| default_options.clone()),
        };

        let status = match convert_file(&req, engines, timeout, job_token).await {
            Ok(res) => JobStatus::Completed {
                output_path: res.output_path,
                output_files: res.output_files,
                output_count: res.output_count,
                engine: res.engine,
                engine_name: res.engine_name,
                duration_ms: res.duration_ms,
                output_size_bytes: res.output_size_bytes,
            },
            Err(MorphoError::Cancelled) => JobStatus::Cancelled,
            Err(err) => JobStatus::Failed {
                error: err.to_string(),
            },
        };

        controller.finish_job();
        on_update(JobUpdate {
            job_id: item.id,
            status,
        });
    }
}
