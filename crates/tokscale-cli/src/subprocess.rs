use std::process::{Command, Output, Stdio};
use std::time::Duration;

const MAX_CAPTURED_SUBPROCESS_BYTES: usize = 16 * 1024 * 1024;

async fn drain_subprocess_pipe(
    mut pipe: impl tokio::io::AsyncRead + Unpin,
) -> std::io::Result<Vec<u8>> {
    use tokio::io::AsyncReadExt;

    let mut output = Vec::new();
    let mut chunk = [0_u8; 8192];
    loop {
        let read = pipe.read(&mut chunk).await?;
        if read == 0 {
            return Ok(output);
        }
        if output.len().saturating_add(read) > MAX_CAPTURED_SUBPROCESS_BYTES {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("subprocess output exceeded {MAX_CAPTURED_SUBPROCESS_BYTES} byte limit"),
            ));
        }
        output.extend_from_slice(&chunk[..read]);
    }
}

async fn terminate_and_reap(child: &mut tokio::process::Child) {
    let _ = child.start_kill();
    let _ = child.wait().await;
}

async fn run_command_async(
    mut cmd: Command,
    stdin_bytes: Option<Vec<u8>>,
    timeout: Duration,
) -> std::io::Result<Output> {
    use tokio::io::AsyncWriteExt;

    let deadline = tokio::time::Instant::now() + timeout;
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    if stdin_bytes.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let mut cmd = tokio::process::Command::from(cmd);
    cmd.kill_on_drop(true);
    let mut child = cmd.spawn()?;
    if let Some(bytes) = stdin_bytes {
        if let Some(mut stdin) = child.stdin.take() {
            match tokio::time::timeout_at(deadline, stdin.write_all(&bytes)).await {
                Ok(result) => result?,
                Err(_) => {
                    terminate_and_reap(&mut child).await;
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "subprocess stdin write timed out",
                    ));
                }
            }
        }
    }
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| std::io::Error::other("failed to capture subprocess stdout"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| std::io::Error::other("failed to capture subprocess stderr"))?;
    let mut stdout_drain = Box::pin(drain_subprocess_pipe(stdout));
    let mut stderr_drain = Box::pin(drain_subprocess_pipe(stderr));
    let mut status = None;
    let mut stdout = None;
    let mut stderr = None;

    loop {
        tokio::select! {
            result = child.wait(), if status.is_none() => {
                match result {
                    Ok(value) => status = Some(value),
                    Err(error) => {
                        terminate_and_reap(&mut child).await;
                        return Err(error);
                    }
                }
            }
            result = &mut stdout_drain, if stdout.is_none() => {
                match result {
                    Ok(value) => stdout = Some(value),
                    Err(error) => {
                        terminate_and_reap(&mut child).await;
                        return Err(error);
                    }
                }
            }
            result = &mut stderr_drain, if stderr.is_none() => {
                match result {
                    Ok(value) => stderr = Some(value),
                    Err(error) => {
                        terminate_and_reap(&mut child).await;
                        return Err(error);
                    }
                }
            }
            _ = tokio::time::sleep_until(deadline) => {
                if status.is_none() {
                    terminate_and_reap(&mut child).await;
                }
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "subprocess or output drain timed out",
                ));
            }
        }

        if let (Some(status), Some(stdout), Some(stderr)) = (&status, &stdout, &stderr) {
            return Ok(Output {
                status: *status,
                stdout: stdout.clone(),
                stderr: stderr.clone(),
            });
        }
    }
}

/// Spawn `cmd`, optionally write `stdin_bytes` to its stdin, and wait up to
/// `timeout` for the direct child and both bounded output drains to finish.
///
/// The async drains are owned by the invocation. Timing out drops and closes
/// them before the dedicated runtime thread returns, so a descendant retaining
/// a pipe cannot leak a blocked reader across repeated commands.
///
/// On timeout the child is killed and an `io::Error` of kind `TimedOut` is
/// returned, which callers treat as a recoverable "skip this backend" signal.
pub fn run_command_with_timeout(
    cmd: Command,
    timeout: Duration,
    stdin_bytes: Option<&[u8]>,
) -> std::io::Result<Output> {
    let stdin_bytes = stdin_bytes.map(<[u8]>::to_vec);
    std::thread::scope(|scope| {
        scope
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                runtime.block_on(run_command_async(cmd, stdin_bytes, timeout))
            })
            .join()
            .map_err(|_| std::io::Error::other("subprocess runtime thread panicked"))?
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_subprocess_drain_rejects_oversized_output() {
        let bytes = vec![0_u8; MAX_CAPTURED_SUBPROCESS_BYTES + 1];
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let error = runtime
            .block_on(drain_subprocess_pipe(&bytes[..]))
            .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    }
}
