use crate::error::PrizelError;
use std::process::{Output, Stdio};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

pub async fn run_command(
    cmd: &mut Command,
    engine_name: &str,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<Output, PrizelError> {
    if cancel.is_cancelled() {
        return Err(PrizelError::Cancelled);
    }

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(unix)]
    cmd.process_group(0);

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|err| PrizelError::ConversionFailed {
        engine: engine_name.to_string(),
        detail: format!("Süreç başlatılamadı: {err}"),
    })?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let stdout_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(ref mut pipe) = stdout_pipe {
            let _ = pipe.read_to_end(&mut buf).await;
        }
        buf
    });

    let stderr_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(ref mut pipe) = stderr_pipe {
            let _ = pipe.read_to_end(&mut buf).await;
        }
        buf
    });

    tokio::select! {
        status_res = child.wait() => {
            let status = status_res.map_err(|err| PrizelError::ConversionFailed {
                engine: engine_name.to_string(),
                detail: format!("Süreç beklenirken hata oluştu: {err}"),
            })?;
            let stdout = stdout_task.await.unwrap_or_default();
            let stderr = stderr_task.await.unwrap_or_default();
            Ok(Output { status, stdout, stderr })
        }
        () = tokio::time::sleep(timeout) => {
            kill_process_tree(&mut child).await;
            stdout_task.abort();
            stderr_task.abort();
            Err(PrizelError::TimedOut {
                engine: engine_name.to_string(),
                seconds: timeout.as_secs(),
            })
        }
        () = cancel.cancelled() => {
            kill_process_tree(&mut child).await;
            stdout_task.abort();
            stderr_task.abort();
            Err(PrizelError::Cancelled)
        }
    }
}

/// Runs a command while streaming stdout lines to `on_stdout_line` (used for FFmpeg `-progress pipe:1`).
pub async fn run_command_with_progress<F>(
    cmd: &mut Command,
    engine_name: &str,
    timeout: Duration,
    cancel: CancellationToken,
    mut on_stdout_line: F,
) -> Result<Output, PrizelError>
where
    F: FnMut(&str) + Send + 'static,
{
    if cancel.is_cancelled() {
        return Err(PrizelError::Cancelled);
    }

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(unix)]
    cmd.process_group(0);

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|err| PrizelError::ConversionFailed {
        engine: engine_name.to_string(),
        detail: format!("Süreç başlatılamadı: {err}"),
    })?;

    let stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let stdout_task = tokio::spawn(async move {
        if let Some(pipe) = stdout_pipe {
            let mut lines = BufReader::new(pipe).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                on_stdout_line(&line);
            }
        }
    });

    let stderr_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        if let Some(ref mut pipe) = stderr_pipe {
            let _ = pipe.read_to_end(&mut buf).await;
        }
        buf
    });

    tokio::select! {
        status_res = child.wait() => {
            let status = status_res.map_err(|err| PrizelError::ConversionFailed {
                engine: engine_name.to_string(),
                detail: format!("Süreç beklenirken hata oluştu: {err}"),
            })?;
            let _ = stdout_task.await;
            let stderr = stderr_task.await.unwrap_or_default();
            Ok(Output { status, stdout: Vec::new(), stderr })
        }
        () = tokio::time::sleep(timeout) => {
            kill_process_tree(&mut child).await;
            stdout_task.abort();
            stderr_task.abort();
            Err(PrizelError::TimedOut {
                engine: engine_name.to_string(),
                seconds: timeout.as_secs(),
            })
        }
        () = cancel.cancelled() => {
            kill_process_tree(&mut child).await;
            stdout_task.abort();
            stderr_task.abort();
            Err(PrizelError::Cancelled)
        }
    }
}

async fn kill_process_tree(child: &mut tokio::process::Child) {
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        // Negative PID targets the entire process group created via process_group(0),
        // ensuring child processes like soffice.bin are killed cleanly.
        unsafe {
            libc::killpg(pid as libc::pid_t, libc::SIGKILL);
        }
    }

    let _ = child.kill().await;
    let _ = child.wait().await;
}
