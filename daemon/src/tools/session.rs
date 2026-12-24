use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::registry::ToolDefinition;
use crate::tools::{ToolContext, ToolOutput};
use crate::util::atomic_write;

pub const MAX_PROJECT_RULES_BYTES: usize = 16 * 1024;
pub const MAX_SUMMARY_BYTES: usize = 16 * 1024;
pub const MAX_PROGRESS_BYTES: usize = 32 * 1024;
pub const MAX_HISTORY_FILES: usize = 5;

pub const ALLOWED_PROJECT_RULE_FILES: &[&str] = &[
    "AGENTS.md",
    "GEMINI.md",
    "CLAUDE.md",
    "RULE.md",
    "SKILL.md",
];

#[derive(Debug, Clone, Serialize)]
pub struct ProjectRuleEntry {
    pub name: String,
    pub content: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionStatusInfo {
    pub has_summary: bool,
    pub summary_title: Option<String>,
    pub summary_updated_at: Option<String>,
    pub has_progress: bool,
    pub progress_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectContextPayload {
    pub root: String,
    pub rules: Vec<ProjectRuleEntry>,
    pub session: SessionStatusInfo,
}

pub fn definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "save_session".to_string(),
            description: "Save mid-session progress checkpoints (mode='progress', appended) or a final consolidated session handoff summary (mode='summary', replaces summary and clears checkpoints) for the current workspace under ~/.anima/sessions/.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "mode": {
                        "type": "string",
                        "enum": ["progress", "summary"],
                        "description": "'progress' appends a timestamped milestone checkpoint; 'summary' writes the final consolidated handoff summary and clears prior checkpoints."
                    },
                    "content": {
                        "type": "string",
                        "description": "Concise Markdown text describing progress or the final handoff summary."
                    },
                    "title": {
                        "type": "string",
                        "description": "Optional short topic or milestone title (<= 80 chars)."
                    }
                },
                "required": ["mode", "content"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "load_session".to_string(),
            description: "Load the saved final session summary (target='summary', default, used when resuming in a new chat) or mid-session progress checkpoints (target='progress', used when compiling a final summary) for the current workspace.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "target": {
                        "type": "string",
                        "enum": ["summary", "progress"],
                        "description": "Which session record to read: 'summary' (default) or 'progress'."
                    }
                },
                "additionalProperties": false
            }),
        },
    ]
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn workspace_key(root: &Path) -> String {
    let raw = root.to_string_lossy();
    #[cfg(windows)]
    let normalized = raw.to_lowercase();
    #[cfg(not(windows))]
    let normalized = raw.into_owned();
    format!("{:016x}", fnv1a_64(normalized.as_bytes()))
}

fn sessions_dir(home_dir: &Path) -> PathBuf {
    home_dir.join("sessions")
}

fn summary_path(home_dir: &Path, key: &str) -> PathBuf {
    sessions_dir(home_dir).join(format!("{key}.summary.md"))
}

fn progress_path(home_dir: &Path, key: &str) -> PathBuf {
    sessions_dir(home_dir).join(format!("{key}.progress.md"))
}

fn history_dir(home_dir: &Path, key: &str) -> PathBuf {
    sessions_dir(home_dir).join(format!("{key}.history"))
}

fn epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn epoch_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn format_utc_timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;

    // Howard Hinnant civil-from-days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02} UTC")
}

fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> (&str, bool) {
    if s.len() <= max_bytes {
        return (s, false);
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    (&s[..end], true)
}

fn read_bounded_utf8(path: &Path, limit: usize) -> Result<(String, bool)> {
    let file = fs::File::open(path)
        .with_context(|| format!("failed to open file: {}", path.display()))?;
    let mut buf = Vec::new();
    file.take((limit + 1) as u64)
        .read_to_end(&mut buf)
        .with_context(|| format!("failed to read file: {}", path.display()))?;
    let truncated = buf.len() > limit;
    if truncated {
        buf.truncate(limit);
    }
    while !buf.is_empty() && std::str::from_utf8(&buf).is_err() {
        buf.pop();
    }
    let text = String::from_utf8_lossy(&buf)
        .trim_start_matches('\u{FEFF}')
        .to_string();
    Ok((text, truncated))
}

fn sanitize_header_value(raw: &str) -> String {
    raw.replace(['\r', '\n'], " ")
        .replace("-->", "")
        .trim()
        .chars()
        .take(80)
        .collect()
}

fn parse_summary_meta(raw: &str) -> (Option<String>, Option<String>) {
    let mut title = None;
    let mut updated_at = None;
    for line in raw.lines().take(6) {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("<!-- title:")
            .and_then(|s| s.strip_suffix("-->"))
        {
            let val = rest.trim();
            if !val.is_empty() {
                title = Some(val.to_string());
            }
        } else if let Some(rest) = trimmed
            .strip_prefix("<!-- updated_at:")
            .and_then(|s| s.strip_suffix("-->"))
        {
            let val = rest.trim();
            if !val.is_empty() {
                updated_at = Some(val.to_string());
            }
        }
    }
    (title, updated_at)
}

fn count_progress_entries(raw: &str) -> usize {
    raw.lines().filter(|l| l.starts_with("## [")).count()
}

pub fn collect_project_context(
    ctx: &ToolContext,
    requested_files: &[String],
) -> ProjectContextPayload {
    let Ok(root) = ctx.primary_root() else {
        return ProjectContextPayload {
            root: String::new(),
            rules: Vec::new(),
            session: SessionStatusInfo {
                has_summary: false,
                summary_title: None,
                summary_updated_at: None,
                has_progress: false,
                progress_count: 0,
            },
        };
    };

    let mut allowed_order: Vec<&'static str> = Vec::new();
    for req in requested_files {
        let trimmed = req.trim();
        if let Some(&canonical_name) = ALLOWED_PROJECT_RULE_FILES
            .iter()
            .find(|&&a| a.eq_ignore_ascii_case(trimmed))
        {
            if !allowed_order.contains(&canonical_name) {
                allowed_order.push(canonical_name);
            }
        }
    }

    let mut root_entries: Vec<(String, PathBuf)> = Vec::new();
    if !allowed_order.is_empty() {
        if let Ok(rd) = fs::read_dir(&root) {
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                root_entries.push((name, entry.path()));
            }
        }
    }

    let mut rules = Vec::new();
    let mut remaining = MAX_PROJECT_RULES_BYTES;
    for want in allowed_order {
        if remaining == 0 {
            break;
        }
        let Some((actual_name, path)) = root_entries
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(want))
        else {
            continue;
        };
        let Ok(canon) = ctx.resolve_for_read(&path.to_string_lossy()) else {
            continue;
        };
        if !canon.is_file() {
            continue;
        }
        if let Ok((content, truncated)) = read_bounded_utf8(&canon, remaining) {
            let trimmed = content.trim();
            if trimmed.is_empty() {
                continue;
            }
            let used = trimmed.len();
            remaining = remaining.saturating_sub(used);
            rules.push(ProjectRuleEntry {
                name: actual_name.clone(),
                content: trimmed.to_string(),
                truncated,
            });
        }
    }

    let session = inspect_session_status_for_root(&ctx.home_dir, &root);
    ProjectContextPayload {
        root: root.to_string_lossy().to_string(),
        rules,
        session,
    }
}

pub fn inspect_session_status_for_root(home_dir: &Path, root: &Path) -> SessionStatusInfo {
    let key = workspace_key(root);
    let sum_path = summary_path(home_dir, &key);
    let prog_path = progress_path(home_dir, &key);

    let (has_summary, summary_title, summary_updated_at) = match fs::read_to_string(&sum_path) {
        Ok(text) if !text.trim().is_empty() => {
            let (title, updated) = parse_summary_meta(&text);
            (true, title, updated)
        }
        _ => (false, None, None),
    };

    let (has_progress, progress_count) = match fs::read_to_string(&prog_path) {
        Ok(text) if !text.trim().is_empty() => {
            let count = count_progress_entries(&text).max(1);
            (true, count)
        }
        _ => (false, 0),
    };

    SessionStatusInfo {
        has_summary,
        summary_title,
        summary_updated_at,
        has_progress,
        progress_count,
    }
}

fn prune_history(dir: &Path) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    if files.len() > MAX_HISTORY_FILES {
        let remove_count = files.len() - MAX_HISTORY_FILES;
        for old in files.into_iter().take(remove_count) {
            let _ = fs::remove_file(old);
        }
    }
}

fn trim_progress_to_limit(raw: &str, max_bytes: usize) -> String {
    if raw.len() <= max_bytes {
        return raw.to_string();
    }
    let mut sections: Vec<&str> = Vec::new();
    let mut start = 0;
    for (idx, _) in raw.match_indices("\n## [") {
        if idx > start {
            sections.push(&raw[start..idx]);
        }
        start = idx + 1;
    }
    if start < raw.len() {
        sections.push(&raw[start..]);
    }

    while sections.len() > 1 {
        let joined = sections.join("\n");
        if joined.len() <= max_bytes {
            return joined;
        }
        sections.remove(0);
    }
    let joined = sections.join("\n");
    let (bounded, _) = truncate_utf8_bytes(&joined, max_bytes);
    bounded.to_string()
}

#[derive(Deserialize)]
struct SaveSessionArgs {
    mode: String,
    content: String,
    title: Option<String>,
}

pub async fn save_session(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: SaveSessionArgs =
        serde_json::from_value(args).context("invalid save_session arguments")?;
    let content_trimmed = params.content.trim();
    if content_trimmed.is_empty() {
        return Ok(ToolOutput::err("content must not be empty"));
    }

    let root = ctx.primary_root()?;
    let key = workspace_key(&root);
    let dir = sessions_dir(&ctx.home_dir);
    fs::create_dir_all(&dir)
        .with_context(|| format!("failed to create sessions dir: {}", dir.display()))?;

    let ts = format_utc_timestamp(epoch_secs());
    let title = params
        .title
        .as_deref()
        .map(sanitize_header_value)
        .filter(|s| !s.is_empty());

    match params.mode.as_str() {
        "progress" => {
            let path = progress_path(&ctx.home_dir, &key);
            let existing = fs::read_to_string(&path).unwrap_or_default();
            let heading = match &title {
                Some(t) => format!("## [{ts}] {t}"),
                None => format!("## [{ts}] Checkpoint"),
            };
            let mut combined = existing.trim_end().to_string();
            if !combined.is_empty() {
                combined.push_str("\n\n");
            }
            combined.push_str(&heading);
            combined.push('\n');
            combined.push_str(content_trimmed);
            combined.push('\n');

            let final_text = trim_progress_to_limit(&combined, MAX_PROGRESS_BYTES);
            atomic_write(&path, final_text.as_bytes())?;
            let count = count_progress_entries(&final_text);
            Ok(ToolOutput::ok(format!(
                "Saved mid-session progress checkpoint #{count} ({} bytes) for workspace {}.",
                final_text.len(),
                root.display()
            )))
        }
        "summary" => {
            let sum_path = summary_path(&ctx.home_dir, &key);
            if sum_path.exists() {
                let hdir = history_dir(&ctx.home_dir, &key);
                if fs::create_dir_all(&hdir).is_ok() {
                    let archive = hdir.join(format!("{}.summary.md", epoch_ms()));
                    let _ = fs::copy(&sum_path, &archive);
                    prune_history(&hdir);
                }
            }

            let mut header = format!("<!-- updated_at: {ts} -->\n");
            if let Some(t) = &title {
                header.push_str(&format!("<!-- title: {t} -->\n"));
            }
            let trunc_notice = "\n\n...(truncated at 16 KB limit)";
            let raw_budget = MAX_SUMMARY_BYTES.saturating_sub(header.len() + 1);
            let (bounded_body, truncated) = if content_trimmed.len() > raw_budget {
                let adj_budget = raw_budget.saturating_sub(trunc_notice.len());
                truncate_utf8_bytes(content_trimmed, adj_budget)
            } else {
                (content_trimmed, false)
            };
            let mut full = String::with_capacity(header.len() + bounded_body.len() + 48);
            full.push_str(&header);
            full.push_str(bounded_body);
            if truncated {
                full.push_str(trunc_notice);
            }
            full.push('\n');

            atomic_write(&sum_path, full.as_bytes())?;

            let prog_path = progress_path(&ctx.home_dir, &key);
            let cleared_progress = if prog_path.exists() {
                fs::remove_file(&prog_path).is_ok()
            } else {
                false
            };

            let note = if cleared_progress {
                " Cleared prior mid-session progress checkpoints."
            } else {
                ""
            };
            Ok(ToolOutput::ok(format!(
                "Saved final session summary ({} bytes) for workspace {}.{note}",
                full.len(),
                root.display()
            )))
        }
        other => bail!("invalid mode '{other}'; expected 'progress' or 'summary'"),
    }
}

#[derive(Deserialize)]
struct LoadSessionArgs {
    target: Option<String>,
}

pub async fn load_session(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: LoadSessionArgs =
        serde_json::from_value(args).context("invalid load_session arguments")?;
    let target = params.target.as_deref().unwrap_or("summary");
    let root = ctx.primary_root()?;
    let key = workspace_key(&root);

    match target {
        "summary" => {
            let path = summary_path(&ctx.home_dir, &key);
            if !path.exists() {
                return Ok(ToolOutput::ok(format!(
                    "(No saved final session summary found for workspace {}.)",
                    root.display()
                )));
            }
            let (text, _) = read_bounded_utf8(&path, MAX_SUMMARY_BYTES)?;
            Ok(ToolOutput::ok(format!(
                "[session summary | workspace: {}]\n{}",
                root.display(),
                text
            )))
        }
        "progress" => {
            let path = progress_path(&ctx.home_dir, &key);
            if !path.exists() {
                return Ok(ToolOutput::ok(format!(
                    "(No saved mid-session progress checkpoints found for workspace {}.)",
                    root.display()
                )));
            }
            let (text, _) = read_bounded_utf8(&path, MAX_PROGRESS_BYTES)?;
            Ok(ToolOutput::ok(format!(
                "[session progress checkpoints | workspace: {}]\n{}",
                root.display(),
                text
            )))
        }
        other => bail!("invalid target '{other}'; expected 'summary' or 'progress'"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::AuditLogger;
    use crate::config::AnimaConfig;
    use crate::grants::GrantManager;
    use crate::registry::ToolRegistry;
    use crate::sandbox::{CommandGuard, PathSandbox};
    use crate::snapshots::SnapshotStore;
    use crate::upstream::UpstreamManager;
    use std::sync::{Arc, RwLock};

    fn make_test_ctx(base: &Path) -> ToolContext {
        let home = base.join("home");
        let ws = base.join("workspace");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&ws).unwrap();
        let mut cfg = AnimaConfig::default();
        cfg.security.allowed_roots = vec![ws.to_string_lossy().to_string()];
        let sandbox = PathSandbox::new(&cfg.security.allowed_roots).unwrap();
        ToolContext {
            home_dir: home.clone(),
            config: Arc::new(RwLock::new(cfg)),
            sandbox: Arc::new(RwLock::new(sandbox)),
            command_guard: Arc::new(CommandGuard::new(&[]).unwrap()),
            registry: ToolRegistry::new(Vec::new()),
            tools_dir: home.join("tools"),
            upstream_manager: Arc::new(UpstreamManager::new()),
            grants: GrantManager::new(),
            audit: AuditLogger::new(&home),
            snapshots: SnapshotStore::new(home.join("snapshots")),
            current_turn: None,
        }
    }

    #[tokio::test]
    async fn progress_then_summary_lifecycle() {
        let id = uuid::Uuid::new_v4().simple();
        let base = std::env::temp_dir().join(format!("anima_session_test_{id}"));
        let ctx = make_test_ctx(&base);

        let r1 = save_session(
            &ctx,
            json!({ "mode": "progress", "title": "Step 1", "content": "Finished parser." }),
        )
        .await
        .unwrap();
        assert!(!r1.is_error);
        assert!(r1.text.contains("#1"));

        let r2 = save_session(
            &ctx,
            json!({ "mode": "progress", "title": "Step 2", "content": "Fixed tests." }),
        )
        .await
        .unwrap();
        assert!(r2.text.contains("#2"));

        let prog = load_session(&ctx, json!({ "target": "progress" }))
            .await
            .unwrap();
        assert!(prog.text.contains("Finished parser."));
        assert!(prog.text.contains("Fixed tests."));

        let sum_save = save_session(
            &ctx,
            json!({
                "mode": "summary",
                "title": "Parser refactor",
                "content": "Completed parser and tests. Next: deploy."
            }),
        )
        .await
        .unwrap();
        assert!(sum_save.text.contains("Cleared prior mid-session progress"));

        let sum_load = load_session(&ctx, json!({})).await.unwrap();
        assert!(sum_load.text.contains("Completed parser and tests."));

        let prog_after = load_session(&ctx, json!({ "target": "progress" }))
            .await
            .unwrap();
        assert!(prog_after.text.contains("No saved mid-session progress"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn project_rules_case_insensitive_and_bom_stripped() {
        let id = uuid::Uuid::new_v4().simple();
        let base = std::env::temp_dir().join(format!("anima_rules_test_{id}"));
        let ctx = make_test_ctx(&base);
        let ws = ctx.primary_root().unwrap();

        let agents_path = ws.join("agents.md");
        fs::write(&agents_path, "\u{FEFF}# Agent Rules\nUse batch_edit.").unwrap();
        fs::write(ws.join("Gemini.MD"), "Prefer concise replies.").unwrap();
        fs::write(ws.join("README.md"), "Should not be loaded.").unwrap();

        let payload = collect_project_context(
            &ctx,
            &[
                "AGENTS.md".to_string(),
                "GEMINI.md".to_string(),
                "README.md".to_string(),
                "../evil.md".to_string(),
            ],
        );
        assert_eq!(payload.rules.len(), 2);
        assert_eq!(payload.rules[0].name, "agents.md");
        assert!(payload.rules[0].content.starts_with("# Agent Rules"));
        assert_eq!(payload.rules[1].name, "Gemini.MD");
        assert_eq!(payload.rules[1].content, "Prefer concise replies.");

        let _ = fs::remove_dir_all(&base);
    }
}
