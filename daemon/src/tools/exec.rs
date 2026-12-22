use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

use crate::git_snapshot::GitSnapshotSession;
use crate::registry::ToolDefinition;
use crate::tools::{ToolContext, ToolOutput};
use crate::util::truncate_head_tail;

pub fn definitions() -> Vec<ToolDefinition> {
    vec![ToolDefinition {
        name: "exec_command".to_string(),
        description: "Run a stateless command with sandboxed cwd, blocked-pattern guard, timeout process-group kill, and bounded stdout/stderr.".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "command": { "type": "string", "description": "Shell command line (when args omitted) or executable name (when args provided)." },
                "args": { "type": "array", "items": { "type": "string" }, "description": "Optional argument array (bypasses /bin/sh)." },
                "cwd": { "type": "string", "description": "Working directory inside allowed_roots (defaults to primary allowed root)." },
                "env": { "type": "object", "additionalProperties": { "type": "string" }, "description": "Optional environment variables." },
                "timeout_ms": { "type": "integer", "minimum": 100, "description": "Timeout in milliseconds (clamped to config.exec.max_timeout_ms)." }
            },
            "required": ["command"],
            "additionalProperties": false
        }),
    }]
}

#[derive(Deserialize)]
struct ExecCommandArgs {
    command: String,
    args: Option<Vec<String>>,
    cwd: Option<String>,
    env: Option<HashMap<String, String>>,
    timeout_ms: Option<u64>,
}

pub async fn exec_command(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: ExecCommandArgs =
        serde_json::from_value(args).context("invalid exec_command arguments")?;
    if params.command.trim().is_empty() {
        return Ok(ToolOutput::err("command must not be empty"));
    }

    let check_line = match &params.args {
        Some(a) if !a.is_empty() => format!("{} {}", params.command, a.join(" ")),
        _ => params.command.clone(),
    };
    ctx.command_guard.check(&check_line)?;

    let cwd_raw = match params.cwd {
        Some(c) => c,
        None => ctx.primary_root()?.to_string_lossy().to_string(),
    };
    let cwd = ctx.resolve_existing(&cwd_raw)?;
    if !cwd.is_dir() {
        return Ok(ToolOutput::err(format!(
            "cwd is not a directory: {}",
            cwd.display()
        )));
    }

    let cfg_snapshot = ctx.config_snapshot();
    let exec_cfg = cfg_snapshot.exec;
    let snap_cfg = cfg_snapshot.snapshots;
    let timeout_ms = params
        .timeout_ms
        .unwrap_or(exec_cfg.default_timeout_ms)
        .clamp(100, exec_cfg.max_timeout_ms);

    let git_snap = GitSnapshotSession::prepare_before(ctx, &cwd, &check_line).await;

    let result = run_command_with_pgroup(
        &params.command,
        params.args.as_deref(),
        &cwd,
        params.env.as_ref(),
        None,
        Duration::from_millis(timeout_ms),
        exec_cfg.max_output_bytes,
    )
    .await?;

    let snap_outcome = match git_snap {
        Some(session) => {
            session
                .capture_after_and_record(ctx, &snap_cfg, ctx.current_turn.as_ref())
                .await
        }
        None => None,
    };

    let mut summary = format!(
        "exit_code: {}{}\ncwd: {}\n",
        result
            .exit_code
            .map(|c| c.to_string())
            .unwrap_or_else(|| "null".to_string()),
        if result.timed_out {
            format!(" (TIMED OUT after {timeout_ms}ms; process group killed)")
        } else {
            String::new()
        },
        cwd.display()
    );

    if !result.stdout.is_empty() {
        summary.push_str("\n--- stdout ---\n");
        summary.push_str(&result.stdout);
        if !result.stdout.ends_with('\n') {
            summary.push('\n');
        }
    }
    if !result.stderr.is_empty() {
        summary.push_str("\n--- stderr ---\n");
        summary.push_str(&result.stderr);
        if !result.stderr.ends_with('\n') {
            summary.push('\n');
        }
    }

    if let Some(outcome) = snap_outcome {
        if let Some(note) = outcome.skipped_note {
            summary.push('\n');
            summary.push_str(&note);
            summary.push('\n');
        } else if outcome.recorded_count > 0 {
            summary.push_str(&format!(
                "\n[snapshots: {} file(s) recorded]\n",
                outcome.recorded_count
            ));
        }
    }

    let is_error = result.timed_out || result.exit_code != Some(0);
    Ok(ToolOutput {
        text: summary,
        is_error,
    })
}

pub struct ProcessRunResult {
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
}

pub async fn run_command_with_pgroup(
    program_or_shell_cmd: &str,
    args: Option<&[String]>,
    cwd: &Path,
    env: Option<&HashMap<String, String>>,
    stdin_payload: Option<&[u8]>,
    timeout: Duration,
    max_output_bytes: usize,
) -> Result<ProcessRunResult> {
    let mut cmd = match args {
        Some(arg_list) => {
            let mut c = Command::new(program_or_shell_cmd);
            c.args(arg_list);
            c
        }
        None => {
            #[cfg(unix)]
            let c = {
                let mut sh = Command::new("/bin/sh");
                sh.arg("-c").arg(program_or_shell_cmd);
                sh
            };
            #[cfg(windows)]
            let c = {
                let mut sh = Command::new("cmd");
                sh.args(["/C", program_or_shell_cmd]);
                sh
            };
            c
        }
    };

    cmd.current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if stdin_payload.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });

    if let Some(vars) = env {
        cmd.envs(vars);
    }

    #[cfg(unix)]
    unsafe {
        cmd.pre_exec(|| {
            if libc::setpgid(0, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }

    let mut child = cmd
        .spawn()
        .with_context(|| format!("failed to spawn command '{program_or_shell_cmd}'"))?;
    let pid = child.id();

    if let Some(payload) = stdin_payload {
        if let Some(mut stdin) = child.stdin.take() {
            use tokio::io::AsyncWriteExt;
            let _ = stdin.write_all(payload).await;
            let _ = stdin.shutdown().await;
        }
    }

    let mut stdout_pipe = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();

    let stdout_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buf).await;
        buf
    });
    let stderr_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut buf).await;
        buf
    });

    let mut timed_out = false;
    let status = match tokio::time::timeout(timeout, child.wait()).await {
        Ok(wait_res) => Some(wait_res?),
        Err(_) => {
            timed_out = true;
            #[cfg(unix)]
            if let Some(pid_u32) = pid {
                let pgid = -(pid_u32 as libc::pid_t);
                unsafe {
                    libc::kill(pgid, libc::SIGKILL);
                }
            }
            #[cfg(windows)]
            if let Some(pid_u32) = pid {
                let _ = Command::new("taskkill")
                    .args(["/PID", &pid_u32.to_string(), "/T", "/F"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .await;
            }
            let _ = child.kill().await;
            let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
            None
        }
    };

    let stdout_bytes = tokio::time::timeout(Duration::from_secs(2), stdout_task)
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();
    let stderr_bytes = tokio::time::timeout(Duration::from_secs(2), stderr_task)
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();

    let stdout_raw = String::from_utf8_lossy(&stdout_bytes);
    let stderr_raw = String::from_utf8_lossy(&stderr_bytes);
    let (stdout, _) = truncate_head_tail(&stdout_raw, max_output_bytes);
    let (stderr, _) = truncate_head_tail(&stderr_raw, max_output_bytes);

    Ok(ProcessRunResult {
        exit_code: status.and_then(|s| s.code()),
        timed_out,
        stdout,
        stderr,
    })
}
