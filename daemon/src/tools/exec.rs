use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

use crate::config::ExecConfig;
use crate::git_snapshot::GitSnapshotSession;
use crate::registry::ToolDefinition;
use crate::tools::{ToolContext, ToolOutput};
use crate::util::truncate_head_tail;

const MAX_STDIN_BYTES: usize = 1024 * 1024;

pub fn description_for(exec_cfg: &ExecConfig) -> String {
    let max_ms = exec_cfg.max_timeout_ms.max(100);
    let default_ms = exec_cfg.default_timeout_ms.clamp(100, max_ms);
    format!(
        "Run a stateless command with sandboxed cwd, blocked-pattern guard, timeout process-group kill, and bounded stdout/stderr; timeout_ms (default {default_ms}, max {max_ms}). Pass args to bypass /bin/sh and cmd.exe when arguments have quotes/special chars (omit for shell pipes/&& or .bat/.cmd); use stdin for multi-line scripts (e.g. command='python', args=['-X', 'utf8', '-'])."
    )
}

pub fn definitions() -> Vec<ToolDefinition> {
    definitions_for(&ExecConfig::default())
}

pub fn definitions_for(exec_cfg: &ExecConfig) -> Vec<ToolDefinition> {
    let max_ms = exec_cfg.max_timeout_ms.max(100);
    vec![ToolDefinition {
        name: "exec_command".to_string(),
        description: description_for(exec_cfg),
        input_schema: json!({
            "type": "object",
            "properties": {
                "command": { "type": "string", "description": "Shell command line (when args omitted) or executable name (when args provided)." },
                "args": { "type": "array", "items": { "type": "string" }, "description": "Optional argument array (bypasses /bin/sh and cmd.exe; prefer when arguments contain quotes or special chars; omit for shell pipes/&&/redirects or .bat/.cmd scripts)." },
                "stdin": { "type": "string", "description": "Optional UTF-8 text piped to stdin (e.g. command='python', args=['-X', 'utf8', '-'] for multi-line scripts)." },
                "cwd": { "type": "string", "description": "Working directory inside allowed_roots (defaults to primary allowed root)." },
                "env": { "type": "object", "additionalProperties": { "type": "string" }, "description": "Optional environment variables." },
                "timeout_ms": { "type": "integer", "minimum": 100, "maximum": max_ms, "description": "Timeout in milliseconds (clamped to config.exec.max_timeout_ms)." }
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
    stdin: Option<String>,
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

    if let Some(stdin_text) = params.stdin.as_deref() {
        if stdin_text.len() > MAX_STDIN_BYTES {
            return Ok(ToolOutput::err(format!(
                "stdin exceeds maximum allowed size ({MAX_STDIN_BYTES} bytes, got {})",
                stdin_text.len()
            )));
        }
        if !stdin_text.is_empty() {
            ctx.command_guard.check(stdin_text)?;
        }
    }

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
    let max_timeout_ms = exec_cfg.max_timeout_ms.max(100);
    let timeout_ms = params
        .timeout_ms
        .unwrap_or(exec_cfg.default_timeout_ms)
        .clamp(100, max_timeout_ms);

    let snap_command_line = if params.stdin.is_some() {
        format!("{check_line}\n<stdin>")
    } else {
        check_line
    };
    let git_snap = GitSnapshotSession::prepare_before(ctx, &cwd, &snap_command_line).await;

    let result = run_command_with_pgroup(
        &params.command,
        params.args.as_deref(),
        &cwd,
        params.env.as_ref(),
        params.stdin.as_deref().map(str::as_bytes),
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

    let stdin_task = stdin_payload.and_then(|payload| {
        let payload_owned = payload.to_vec();
        child.stdin.take().map(|mut stdin| {
            tokio::spawn(async move {
                let _ = stdin.write_all(&payload_owned).await;
                let _ = stdin.shutdown().await;
            })
        })
    });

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

    if let Some(task) = stdin_task {
        if timed_out {
            task.abort();
        } else {
            let abort_handle = task.abort_handle();
            let waited = tokio::time::timeout(Duration::from_secs(2), task).await;
            if waited.is_err() {
                abort_handle.abort();
            }
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_exposes_stdin_property() {
        let defs = definitions();
        assert_eq!(defs.len(), 1);
        let props = defs[0].input_schema["properties"].as_object().unwrap();
        assert!(props.contains_key("stdin"));
        let args_desc = props["args"]["description"].as_str().unwrap();
        assert!(args_desc.contains("cmd.exe"));
    }

    #[test]
    fn definitions_for_reflects_custom_exec_timeouts() {
        let cfg = ExecConfig {
            default_timeout_ms: 45_000,
            max_timeout_ms: 300_000,
            max_output_bytes: 65_536,
        };
        let defs = definitions_for(&cfg);
        assert!(defs[0].description.contains("default 45000, max 300000"));
        let max_val = &defs[0].input_schema["properties"]["timeout_ms"]["maximum"];
        assert_eq!(max_val.as_u64(), Some(300_000));

        let low_cfg = ExecConfig {
            default_timeout_ms: 500_000,
            max_timeout_ms: 50,
            max_output_bytes: 65_536,
        };
        let low_defs = definitions_for(&low_cfg);
        assert!(low_defs[0].description.contains("default 100, max 100"));
        let low_max = &low_defs[0].input_schema["properties"]["timeout_ms"]["maximum"];
        assert_eq!(low_max.as_u64(), Some(100));
    }

    #[tokio::test]
    async fn run_command_pipes_utf8_stdin_without_shell_escaping() {
        let dir = tempfile::tempdir().unwrap();
        #[cfg(windows)]
        let python = "python";
        #[cfg(not(windows))]
        let python = "python3";

        let args = vec!["-X".to_string(), "utf8".to_string(), "-".to_string()];
        let script = "msg = '中文 & | \"ok\"'\nprint(msg)\n";
        let res = run_command_with_pgroup(
            python,
            Some(&args),
            dir.path(),
            None,
            Some(script.as_bytes()),
            Duration::from_secs(10),
            4096,
        )
        .await
        .unwrap();

        assert!(!res.timed_out);
        assert_eq!(res.exit_code, Some(0));
        assert_eq!(res.stdout.trim(), "中文 & | \"ok\"");
    }

    #[tokio::test]
    async fn run_command_does_not_deadlock_when_child_ignores_large_stdin() {
        let dir = tempfile::tempdir().unwrap();
        #[cfg(windows)]
        let python = "python";
        #[cfg(not(windows))]
        let python = "python3";

        let args = vec!["-c".to_string(), "import time; time.sleep(5)".to_string()];
        let large_stdin = vec![b'x'; 256 * 1024];
        let res = run_command_with_pgroup(
            python,
            Some(&args),
            dir.path(),
            None,
            Some(&large_stdin),
            Duration::from_millis(300),
            4096,
        )
        .await
        .unwrap();

        assert!(res.timed_out);
    }
}
