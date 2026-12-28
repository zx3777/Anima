use anyhow::{bail, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use similar::TextDiff;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

use crate::registry::ToolDefinition;
use crate::tools::{ToolContext, ToolOutput};
use crate::util::{
    atomic_write, decode_text_bytes, portable_rel_path, truncate_head_tail, TextDecodeError,
};

const MAX_READ_FILES_BATCH: usize = 20;
const MAX_BATCH_EDITS: usize = 30;

pub fn definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "read_file".to_string(),
            description: "Read a text file inside allowed_roots with optional 1-based line slicing and byte limit.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path (absolute or relative to primary allowed root)." },
                    "start_line": { "type": "integer", "minimum": 1, "description": "Optional 1-based start line." },
                    "end_line": { "type": "integer", "minimum": 1, "description": "Optional 1-based inclusive end line." },
                    "max_bytes": { "type": "integer", "minimum": 64, "description": "Maximum UTF-8 bytes to return (default 65536)." }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "read_files".to_string(),
            description: "Read multiple text files inside allowed_roots in a single call with per-file line slicing and a shared byte budget (max 20 files).".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "files": {
                        "type": "array",
                        "minItems": 1,
                        "maxItems": 20,
                        "description": "List of file read requests.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "path": { "type": "string", "description": "File path (absolute or relative to primary allowed root)." },
                                "start_line": { "type": "integer", "minimum": 1, "description": "Optional 1-based start line." },
                                "end_line": { "type": "integer", "minimum": 1, "description": "Optional 1-based inclusive end line." },
                                "max_bytes": { "type": "integer", "minimum": 64, "description": "Optional per-file UTF-8 byte limit." }
                            },
                            "required": ["path"],
                            "additionalProperties": false
                        }
                    },
                    "max_total_bytes": { "type": "integer", "minimum": 256, "description": "Maximum combined UTF-8 bytes across all files (default config max_output_bytes, typically 65536)." }
                },
                "required": ["files"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "write_file".to_string(),
            description: "Atomically write or overwrite a file inside allowed_roots using temp-file + sync + rename.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Target file path inside allowed_roots." },
                    "content": { "type": "string", "description": "Full text content to write." },
                    "create_dirs": { "type": "boolean", "description": "Create missing parent directories if needed (default true)." }
                },
                "required": ["path", "content"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "edit_file".to_string(),
            description: "Edit a file via exact snippet match (with CRLF and indent-tolerant unique-match fallback) or 1-based line range replacement, returning a unified diff. Supports dry_run preview.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Target file path inside allowed_roots." },
                    "old_text": { "type": "string", "description": "Text snippet to replace (exact match preferred; falls back to CRLF-normalized and unique indent-tolerant matching)." },
                    "new_text": { "type": "string", "description": "Replacement text." },
                    "replace_all": { "type": "boolean", "description": "Replace all occurrences of old_text (default false)." },
                    "start_line": { "type": "integer", "minimum": 1, "description": "1-based start line for line-range replacement." },
                    "end_line": { "type": "integer", "minimum": 1, "description": "1-based inclusive end line (defaults to start_line)." },
                    "dry_run": { "type": "boolean", "description": "Return unified diff without modifying the file (default false)." }
                },
                "required": ["path", "new_text"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "batch_edit".to_string(),
            description: "Apply multiple edits across one or more files in a single call (max 30 edits). Validates in memory first when atomic=true so no files are modified on error, captures snapshots per modified file, and returns unified diffs.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "edits": {
                        "type": "array",
                        "minItems": 1,
                        "maxItems": 30,
                        "description": "Ordered list of edits to apply. Multiple edits may target the same file.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "path": { "type": "string", "description": "Target file path inside allowed_roots." },
                                "old_text": { "type": "string", "description": "Text snippet to replace (supports CRLF and indent-tolerant unique-match fallback)." },
                                "new_text": { "type": "string", "description": "Replacement text." },
                                "replace_all": { "type": "boolean", "description": "Replace all occurrences of old_text (default false)." },
                                "start_line": { "type": "integer", "minimum": 1, "description": "1-based start line for line-range replacement." },
                                "end_line": { "type": "integer", "minimum": 1, "description": "1-based inclusive end line (defaults to start_line)." }
                            },
                            "required": ["path", "new_text"],
                            "additionalProperties": false
                        }
                    },
                    "dry_run": { "type": "boolean", "description": "Preview unified diffs without modifying any files (default false)." },
                    "atomic": { "type": "boolean", "description": "Abort the entire batch without writing any files if any edit fails (default true)." }
                },
                "required": ["edits"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "list_dir".to_string(),
            description: "List directory contents inside allowed_roots with depth limit and sorting by name, size, or modified time.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Directory path inside allowed_roots (defaults to primary root)." },
                    "max_depth": { "type": "integer", "minimum": 1, "maximum": 6, "description": "Traversal depth (default 2, max 6)." },
                    "sort_by": { "type": "string", "enum": ["name", "size", "modified"], "description": "Sort criterion (default name)." },
                    "include_hidden": { "type": "boolean", "description": "Include dotfiles (default false)." },
                    "max_entries": { "type": "integer", "minimum": 1, "maximum": 1000, "description": "Maximum entries to return (default 200)." }
                },
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "move_file".to_string(),
            description: "Move or rename a file or directory within allowed_roots.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "source": { "type": "string", "description": "Existing source path inside allowed_roots." },
                    "destination": { "type": "string", "description": "Destination path inside allowed_roots." },
                    "overwrite": { "type": "boolean", "description": "Overwrite destination if it already exists (default false)." }
                },
                "required": ["source", "destination"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "delete_file".to_string(),
            description: "Safely delete a file or directory by moving it to the OS trash by default. Permanent deletion requires both permanent=true and config permission.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path inside allowed_roots to delete." },
                    "permanent": { "type": "boolean", "description": "Bypass OS trash and delete permanently if allowed by config (default false)." }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        },
    ]
}

#[derive(Deserialize)]
struct ReadFileArgs {
    path: String,
    start_line: Option<usize>,
    end_line: Option<usize>,
    max_bytes: Option<usize>,
}

fn read_resolved_file(
    resolved: &Path,
    start_line: Option<usize>,
    end_line: Option<usize>,
    max_bytes: usize,
) -> std::result::Result<String, String> {
    if !resolved.is_file() {
        return Err(format!(
            "target is not a regular file: {}",
            resolved.display()
        ));
    }

    let bytes = fs::read(resolved)
        .map_err(|err| format!("failed to read {}: {err}", resolved.display()))?;
    let byte_len = bytes.len();

    let display = resolved.display();
    let text = decode_text_bytes(bytes).map_err(|err| match err {
        TextDecodeError::Binary => {
            format!("refusing to read binary file ({byte_len} bytes): {display}")
        }
        TextDecodeError::InvalidEncoding => format!("file is not valid UTF-8/UTF-16: {display}"),
    })?;

    let lines: Vec<&str> = text.lines().collect();
    let total_lines = lines.len();

    if total_lines == 0 {
        return Ok(format!(
            "[file: {} | 0 lines | 0 bytes]\n",
            resolved.display()
        ));
    }

    let start = start_line.unwrap_or(1).max(1);
    let end = end_line.unwrap_or(total_lines).min(total_lines);
    if start > total_lines {
        return Ok(format!(
            "[file: {} | requested start_line {start} exceeds total {total_lines} lines]\n",
            resolved.display()
        ));
    }
    if end < start {
        return Err(format!("end_line ({end}) must be >= start_line ({start})"));
    }

    let slice = lines[start - 1..end].join("\n");
    let (body, truncated) = truncate_head_tail(&slice, max_bytes.max(64));
    let header = format!(
        "[file: {} | lines {start}-{end} of {total_lines}{}]\n",
        resolved.display(),
        if truncated { " | truncated" } else { "" }
    );
    Ok(format!("{header}{body}"))
}

pub async fn read_file(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: ReadFileArgs =
        serde_json::from_value(args).context("invalid read_file arguments")?;
    let resolved = ctx.resolve_for_read(&params.path)?;
    let max_output = ctx.config_snapshot().exec.max_output_bytes;
    let max_bytes = params.max_bytes.unwrap_or(max_output).max(64);
    match read_resolved_file(&resolved, params.start_line, params.end_line, max_bytes) {
        Ok(text) => Ok(ToolOutput::ok(text)),
        Err(err) => Ok(ToolOutput::err(err)),
    }
}

#[derive(Deserialize)]
struct ReadFilesArgs {
    files: Vec<ReadFileArgs>,
    max_total_bytes: Option<usize>,
}

pub async fn read_files(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: ReadFilesArgs =
        serde_json::from_value(args).context("invalid read_files arguments")?;
    if params.files.is_empty() {
        return Ok(ToolOutput::err("files must not be empty"));
    }
    if params.files.len() > MAX_READ_FILES_BATCH {
        return Ok(ToolOutput::err(format!(
            "read_files supports at most {MAX_READ_FILES_BATCH} files per call (got {})",
            params.files.len()
        )));
    }

    let default_budget = ctx.config_snapshot().exec.max_output_bytes;
    let total_budget = params.max_total_bytes.unwrap_or(default_budget).max(256);
    let mut remaining_budget = total_budget;

    let mut sections: Vec<String> = Vec::with_capacity(params.files.len());
    let mut ok_count: usize = 0;
    let mut err_count: usize = 0;

    for (idx, item) in params.files.iter().enumerate() {
        let remaining_files = params.files.len() - idx;
        if remaining_budget < 64 {
            err_count += 1;
            sections.push(format!(
                "[file: {} | skipped: max_total_bytes ({total_budget}) budget exhausted]",
                item.path
            ));
            continue;
        }
        let fair_share = (remaining_budget / remaining_files).max(64);
        let per_file_limit = item
            .max_bytes
            .unwrap_or(fair_share)
            .min(remaining_budget)
            .max(64);

        let res = match ctx.resolve_for_read(&item.path) {
            Ok(resolved) => {
                read_resolved_file(&resolved, item.start_line, item.end_line, per_file_limit)
            }
            Err(err) => Err(err.to_string()),
        };
        match res {
            Ok(content) => {
                ok_count += 1;
                remaining_budget = remaining_budget.saturating_sub(content.len());
                sections.push(content.trim_end_matches('\n').to_string());
            }
            Err(err) => {
                err_count += 1;
                sections.push(format!("[file: {} | error: {err}]", item.path));
            }
        }
    }

    let header = format!(
        "[read_files: {} requested | {ok_count} ok | {err_count} errors]\n\n",
        params.files.len()
    );
    let body = sections.join("\n\n");
    let full = format!("{header}{body}");
    if ok_count == 0 && err_count > 0 {
        Ok(ToolOutput::err(full))
    } else {
        Ok(ToolOutput::ok(full))
    }
}

#[derive(Deserialize)]
struct WriteFileArgs {
    path: String,
    content: String,
    #[serde(default = "default_true")]
    create_dirs: bool,
}

fn default_true() -> bool {
    true
}

pub async fn write_file(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: WriteFileArgs =
        serde_json::from_value(args).context("invalid write_file arguments")?;
    let resolved = ctx.resolve_for_write(&params.path)?;

    if !params.create_dirs {
        if let Some(parent) = resolved.parent() {
            if !parent.exists() {
                bail!(
                    "parent directory does not exist and create_dirs=false: {}",
                    parent.display()
                );
            }
        }
    }

    let before = if resolved.is_file() {
        fs::read(&resolved).ok()
    } else {
        None
    };

    let keep_crlf = before
        .as_deref()
        .filter(|b| !crate::snapshots::is_binary_bytes(b))
        .and_then(|b| std::str::from_utf8(b).ok())
        .is_some_and(|s| s.contains("\r\n"));
    let content_to_write = if keep_crlf {
        normalize_line_endings(&params.content, true)
    } else {
        params.content.clone()
    };
    let content_bytes = content_to_write.as_bytes();

    atomic_write(&resolved, content_bytes)
        .with_context(|| format!("failed to write {}", resolved.display()))?;

    let unchanged = before.as_deref() == Some(content_bytes);
    let snap = if unchanged {
        None
    } else {
        let snap_cfg = ctx.config_snapshot().snapshots;
        ctx.snapshots.record_text_change_with_turn(
            &snap_cfg,
            "write_file",
            &resolved,
            before.as_deref(),
            content_bytes,
            None,
            ctx.current_turn.as_ref(),
        )
    };

    let msg = match snap {
        Some(rec) if !rec.existed => format!(
            "Wrote {} bytes atomically to {} (created, +{} lines | snapshot: {})",
            content_bytes.len(),
            resolved.display(),
            rec.added_lines,
            rec.id
        ),
        Some(rec) => format!(
            "Wrote {} bytes atomically to {} (+{}/-{} lines | snapshot: {})",
            content_bytes.len(),
            resolved.display(),
            rec.added_lines,
            rec.removed_lines,
            rec.id
        ),
        None => format!(
            "Wrote {} bytes atomically to {}",
            content_bytes.len(),
            resolved.display()
        ),
    };
    Ok(ToolOutput::ok(msg))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchMode {
    Exact,
    LineRange,
    CrlfNormalized,
    IndentTolerant,
}

impl MatchMode {
    fn note(self) -> Option<&'static str> {
        match self {
            Self::Exact | Self::LineRange => None,
            Self::CrlfNormalized => Some("matched via crlf-normalized fallback"),
            Self::IndentTolerant => Some("matched via indent-tolerant fallback"),
        }
    }
}

struct EditSpec<'a> {
    old_text: Option<&'a str>,
    new_text: &'a str,
    replace_all: bool,
    start_line: Option<usize>,
    end_line: Option<usize>,
}

fn normalize_line_endings(input: &str, to_crlf: bool) -> String {
    let lf = input.replace("\r\n", "\n");
    if to_crlf {
        lf.replace('\n', "\r\n")
    } else {
        lf
    }
}

fn split_lines_with_endings(input: &str) -> Vec<(&str, &str)> {
    if input.is_empty() {
        return Vec::new();
    }
    let bytes = input.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            if i > start && bytes[i - 1] == b'\r' {
                out.push((&input[start..i - 1], "\r\n"));
            } else {
                out.push((&input[start..i], "\n"));
            }
            start = i + 1;
        }
        i += 1;
    }
    if start < bytes.len() {
        out.push((&input[start..], ""));
    }
    out
}

fn leading_ws(line: &str) -> &str {
    let end = line
        .bytes()
        .take_while(|&b| b == b' ' || b == b'\t')
        .count();
    &line[..end]
}

fn indent_cols(line: &str) -> usize {
    leading_ws(line)
        .bytes()
        .map(|b| if b == b'\t' { 4 } else { 1 })
        .sum()
}

fn rebase_line_indent(line: &str, old_anchor_ws: &str, orig_anchor_ws: &str) -> String {
    if line.trim().is_empty() {
        return String::new();
    }
    if let Some(rest) = line.strip_prefix(old_anchor_ws) {
        return format!("{orig_anchor_ws}{rest}");
    }
    let old_cols = indent_cols(old_anchor_ws) as isize;
    let line_cols = indent_cols(line) as isize;
    let orig_cols = indent_cols(orig_anchor_ws) as isize;
    let delta = line_cols - old_cols;
    let target_cols = (orig_cols + delta).max(0) as usize;
    let content = line.trim_start_matches([' ', '\t']);

    if delta == 0 {
        return format!("{orig_anchor_ws}{content}");
    }
    if orig_anchor_ws.contains('\t') && !orig_anchor_ws.contains(' ') {
        let tabs = target_cols / 4;
        let spaces = target_cols % 4;
        let mut out = String::with_capacity(tabs + spaces + content.len());
        for _ in 0..tabs {
            out.push('\t');
        }
        for _ in 0..spaces {
            out.push(' ');
        }
        out.push_str(content);
        return out;
    }
    format!("{}{content}", " ".repeat(target_cols))
}

fn try_indent_tolerant_replace(
    original: &str,
    old_text: &str,
    new_text: &str,
    replace_all: bool,
    display_path: &Path,
) -> std::result::Result<Option<String>, String> {
    let old_norm = old_text.replace("\r\n", "\n");
    let old_body = old_norm.strip_suffix('\n').unwrap_or(&old_norm);
    let old_lines: Vec<&str> = old_body.split('\n').collect();
    if old_lines.is_empty() || old_lines.iter().all(|l| l.trim().is_empty()) {
        return Ok(None);
    }

    let orig_lines = split_lines_with_endings(original);
    let window = old_lines.len();
    if window > orig_lines.len() {
        return Ok(None);
    }

    let anchor_idx = old_lines
        .iter()
        .position(|l| !l.trim().is_empty())
        .unwrap_or(0);
    let old_anchor_ws = leading_ws(old_lines[anchor_idx]);
    let old_anchor_cols = indent_cols(old_lines[anchor_idx]) as isize;
    let old_uses_tab = old_anchor_ws.contains('\t');

    let mut matched_starts: Vec<usize> = Vec::new();
    let mut i = 0usize;
    while i + window <= orig_lines.len() {
        let mut all_match = true;
        for k in 0..window {
            let old_trimmed = old_lines[k].trim();
            let orig_trimmed = orig_lines[i + k].0.trim();
            if old_trimmed != orig_trimmed {
                all_match = false;
                break;
            }
        }
        if all_match {
            let orig_anchor_ws = leading_ws(orig_lines[i + anchor_idx].0);
            let orig_anchor_cols = indent_cols(orig_lines[i + anchor_idx].0) as isize;
            let orig_uses_tab = orig_anchor_ws.contains('\t');
            let same_style = old_uses_tab == orig_uses_tab;

            for k in 0..window {
                if old_lines[k].trim().is_empty() {
                    continue;
                }
                let old_rel = indent_cols(old_lines[k]) as isize - old_anchor_cols;
                let orig_rel = indent_cols(orig_lines[i + k].0) as isize - orig_anchor_cols;
                let indent_ok = if same_style {
                    orig_rel == old_rel
                } else {
                    // Do not guess multi-level indent conversion between tabs and spaces
                    old_rel == 0 && orig_rel == 0
                };
                if !indent_ok {
                    all_match = false;
                    break;
                }
            }
        }

        if all_match {
            matched_starts.push(i);
            i += window;
        } else {
            i += 1;
        }
    }

    if matched_starts.is_empty() {
        return Ok(None);
    }
    if matched_starts.len() > 1 && !replace_all {
        return Err(format!(
            "old_text matched {} times (indent-tolerant) in {}; provide more context or set replace_all=true",
            matched_starts.len(),
            display_path.display()
        ));
    }

    let file_uses_crlf = original.contains("\r\n");
    let block_eol = if file_uses_crlf { "\r\n" } else { "\n" };
    let new_norm = new_text.replace("\r\n", "\n");
    let new_lines: Vec<&str> = if new_text.is_empty() {
        Vec::new()
    } else {
        let stripped = new_norm.strip_suffix('\n').unwrap_or(&new_norm);
        stripped.split('\n').collect()
    };

    let mut out = String::with_capacity(original.len() + new_text.len());
    let mut cursor = 0usize;
    let targets = if replace_all {
        matched_starts.as_slice()
    } else {
        &matched_starts[..1]
    };

    for &start in targets {
        for &(line, eol) in &orig_lines[cursor..start] {
            out.push_str(line);
            out.push_str(eol);
        }
        let orig_anchor_ws = leading_ws(orig_lines[start + anchor_idx].0);
        let block_last_eol = orig_lines[start + window - 1].1;
        for (idx, nl) in new_lines.iter().enumerate() {
            let rebased = rebase_line_indent(nl, old_anchor_ws, orig_anchor_ws);
            out.push_str(&rebased);
            if idx + 1 < new_lines.len() {
                out.push_str(block_eol);
            } else {
                out.push_str(block_last_eol);
            }
        }
        cursor = start + window;
    }
    for &(line, eol) in &orig_lines[cursor..] {
        out.push_str(line);
        out.push_str(eol);
    }

    Ok(Some(out))
}

fn apply_edit_operation(
    original: &str,
    display_path: &Path,
    spec: &EditSpec<'_>,
) -> std::result::Result<(String, MatchMode), String> {
    if let Some(old_text) = spec.old_text {
        if old_text.is_empty() {
            return Err("old_text must not be empty when provided".to_string());
        }

        // Tier 1: exact match (preserving the file's dominant line ending on replacement)
        let file_uses_crlf = original.contains("\r\n");
        let exact_matches = original.match_indices(old_text).count();
        if exact_matches > 0 {
            if exact_matches > 1 && !spec.replace_all {
                return Err(format!(
                    "old_text matched {exact_matches} times in {}; provide more context or set replace_all=true",
                    display_path.display()
                ));
            }
            let new_adapted = normalize_line_endings(spec.new_text, file_uses_crlf);
            let updated = if spec.replace_all {
                original.replace(old_text, &new_adapted)
            } else {
                original.replacen(old_text, &new_adapted, 1)
            };
            return Ok((updated, MatchMode::Exact));
        }

        // Tier 2: CRLF <-> LF normalized exact match
        let old_adapted = normalize_line_endings(old_text, file_uses_crlf);
        if old_adapted != old_text {
            let crlf_matches = original.match_indices(&old_adapted).count();
            if crlf_matches > 0 {
                if crlf_matches > 1 && !spec.replace_all {
                    return Err(format!(
                        "old_text matched {crlf_matches} times (after line-ending normalization) in {}; provide more context or set replace_all=true",
                        display_path.display()
                    ));
                }
                let new_adapted = normalize_line_endings(spec.new_text, file_uses_crlf);
                let updated = if spec.replace_all {
                    original.replace(&old_adapted, &new_adapted)
                } else {
                    original.replacen(&old_adapted, &new_adapted, 1)
                };
                return Ok((updated, MatchMode::CrlfNormalized));
            }
        }

        // Tier 3: line-based indent-tolerant unique-match fallback with indentation rebasing
        if let Some(updated) = try_indent_tolerant_replace(
            original,
            old_text,
            spec.new_text,
            spec.replace_all,
            display_path,
        )? {
            return Ok((updated, MatchMode::IndentTolerant));
        }

        return Err(format!("old_text not found in {}", display_path.display()));
    }

    if let Some(start_line) = spec.start_line {
        if start_line == 0 {
            return Err("start_line must be >= 1".to_string());
        }
        let file_uses_crlf = original.contains("\r\n");
        let eol = if file_uses_crlf { "\r\n" } else { "\n" };
        let had_trailing_newline = original.ends_with('\n');
        let mut lines: Vec<String> = original.lines().map(str::to_string).collect();
        if start_line > lines.len() {
            return Err(format!(
                "start_line {start_line} exceeds file line count {}",
                lines.len()
            ));
        }
        let end_line = spec.end_line.unwrap_or(start_line);
        if end_line < start_line || end_line > lines.len() {
            return Err(format!(
                "invalid line range {start_line}..={end_line} for file with {} lines",
                lines.len()
            ));
        }
        let replacement_lines: Vec<String> = if spec.new_text.is_empty() {
            Vec::new()
        } else {
            spec.new_text.lines().map(str::to_string).collect()
        };
        lines.splice((start_line - 1)..end_line, replacement_lines);
        let mut joined = lines.join(eol);
        if had_trailing_newline && !joined.is_empty() {
            joined.push_str(eol);
        }
        return Ok((joined, MatchMode::LineRange));
    }

    Err("edit_file requires either old_text or start_line".to_string())
}

#[derive(Deserialize)]
struct EditFileArgs {
    path: String,
    old_text: Option<String>,
    new_text: String,
    #[serde(default)]
    replace_all: bool,
    start_line: Option<usize>,
    end_line: Option<usize>,
    #[serde(default)]
    dry_run: bool,
}

pub async fn edit_file(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: EditFileArgs =
        serde_json::from_value(args).context("invalid edit_file arguments")?;
    let resolved = ctx.resolve_existing(&params.path)?;
    if !resolved.is_file() {
        return Ok(ToolOutput::err(format!(
            "target is not a regular file: {}",
            resolved.display()
        )));
    }

    let original = fs::read_to_string(&resolved)
        .with_context(|| format!("failed to read {}", resolved.display()))?;

    let spec = EditSpec {
        old_text: params.old_text.as_deref(),
        new_text: &params.new_text,
        replace_all: params.replace_all,
        start_line: params.start_line,
        end_line: params.end_line,
    };
    let (updated, match_mode) = match apply_edit_operation(&original, &resolved, &spec) {
        Ok(res) => res,
        Err(err) => return Ok(ToolOutput::err(err)),
    };

    let before_norm = crate::snapshots::normalize_diff_text(&original);
    let after_norm = crate::snapshots::normalize_diff_text(&updated);
    let diff = TextDiff::from_lines(before_norm.as_ref(), after_norm.as_ref());
    let unified = diff
        .unified_diff()
        .context_radius(3)
        .header(
            &format!("a/{}", resolved.display()),
            &format!("b/{}", resolved.display()),
        )
        .to_string();

    let mode_suffix = match_mode
        .note()
        .map(|n| format!(" [{n}]"))
        .unwrap_or_default();

    if params.dry_run {
        return Ok(ToolOutput::ok(format!(
            "[dry_run] preview diff for {}{}:\n{}",
            resolved.display(),
            mode_suffix,
            if unified.is_empty() {
                "(no changes)".to_string()
            } else {
                unified
            }
        )));
    }

    let mut snapshot_id = None;
    if original != updated {
        atomic_write(&resolved, updated.as_bytes())
            .with_context(|| format!("failed to write {}", resolved.display()))?;
        let snap_cfg = ctx.config_snapshot().snapshots;
        snapshot_id = ctx
            .snapshots
            .record_text_change_with_turn(
                &snap_cfg,
                "edit_file",
                &resolved,
                Some(original.as_bytes()),
                updated.as_bytes(),
                None,
                ctx.current_turn.as_ref(),
            )
            .map(|r| r.id);
    }

    let snap_suffix = snapshot_id
        .map(|id| format!(" [snapshot: {id}]"))
        .unwrap_or_default();

    Ok(ToolOutput::ok(format!(
        "Edited {}{}{}:\n{}",
        resolved.display(),
        mode_suffix,
        snap_suffix,
        if unified.is_empty() {
            "(no changes)".to_string()
        } else {
            unified
        }
    )))
}

#[derive(Deserialize)]
struct BatchEditItem {
    path: String,
    old_text: Option<String>,
    new_text: String,
    #[serde(default)]
    replace_all: bool,
    start_line: Option<usize>,
    end_line: Option<usize>,
}

#[derive(Deserialize)]
struct BatchEditArgs {
    edits: Vec<BatchEditItem>,
    #[serde(default)]
    dry_run: bool,
    #[serde(default = "default_true")]
    atomic: bool,
}

struct FileStage {
    path: PathBuf,
    original: String,
    current: String,
    applied_edits: usize,
    notes: Vec<&'static str>,
}

pub async fn batch_edit(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: BatchEditArgs =
        serde_json::from_value(args).context("invalid batch_edit arguments")?;
    if params.edits.is_empty() {
        return Ok(ToolOutput::err("edits must not be empty"));
    }
    if params.edits.len() > MAX_BATCH_EDITS {
        return Ok(ToolOutput::err(format!(
            "batch_edit supports at most {MAX_BATCH_EDITS} edits per call (got {})",
            params.edits.len()
        )));
    }

    let mut stages: Vec<FileStage> = Vec::new();
    let mut index_by_path: HashMap<PathBuf, usize> = HashMap::new();
    let mut errors: Vec<String> = Vec::new();
    let mut applied_total: usize = 0;

    // Phase 1: validate and stage every edit in memory before touching disk
    for (idx, item) in params.edits.iter().enumerate() {
        let edit_num = idx + 1;
        let resolved = match ctx.resolve_existing(&item.path) {
            Ok(p) => p,
            Err(err) => {
                let msg = format!("edit #{edit_num} ({}): {err}", item.path);
                if params.atomic {
                    return Ok(ToolOutput::err(format!(
                        "batch_edit aborted (atomic=true, 0 files modified): {msg}"
                    )));
                }
                errors.push(msg);
                continue;
            }
        };
        if !resolved.is_file() {
            let msg = format!(
                "edit #{edit_num} ({}): target is not a regular file",
                resolved.display()
            );
            if params.atomic {
                return Ok(ToolOutput::err(format!(
                    "batch_edit aborted (atomic=true, 0 files modified): {msg}"
                )));
            }
            errors.push(msg);
            continue;
        }

        let stage_idx = if let Some(&existing_idx) = index_by_path.get(&resolved) {
            existing_idx
        } else {
            let content = match fs::read_to_string(&resolved) {
                Ok(c) => c,
                Err(err) => {
                    let msg = format!(
                        "edit #{edit_num} ({}): failed to read: {err}",
                        resolved.display()
                    );
                    if params.atomic {
                        return Ok(ToolOutput::err(format!(
                            "batch_edit aborted (atomic=true, 0 files modified): {msg}"
                        )));
                    }
                    errors.push(msg);
                    continue;
                }
            };
            let new_idx = stages.len();
            stages.push(FileStage {
                path: resolved.clone(),
                original: content.clone(),
                current: content,
                applied_edits: 0,
                notes: Vec::new(),
            });
            index_by_path.insert(resolved.clone(), new_idx);
            new_idx
        };

        let spec = EditSpec {
            old_text: item.old_text.as_deref(),
            new_text: &item.new_text,
            replace_all: item.replace_all,
            start_line: item.start_line,
            end_line: item.end_line,
        };
        match apply_edit_operation(&stages[stage_idx].current, &resolved, &spec) {
            Ok((updated, mode)) => {
                stages[stage_idx].current = updated;
                stages[stage_idx].applied_edits += 1;
                if let Some(note) = mode.note() {
                    if !stages[stage_idx].notes.contains(&note) {
                        stages[stage_idx].notes.push(note);
                    }
                }
                applied_total += 1;
            }
            Err(err) => {
                let msg = format!("edit #{edit_num} ({}): {err}", resolved.display());
                if params.atomic {
                    return Ok(ToolOutput::err(format!(
                        "batch_edit aborted (atomic=true, 0 files modified): {msg}"
                    )));
                }
                errors.push(msg);
            }
        }
    }

    // Phase 2: commit changed files (unless dry_run), capture snapshots, and build diffs
    let snap_cfg = ctx.config_snapshot().snapshots;
    let mut modified_files: usize = 0;
    let mut file_sections: Vec<String> = Vec::with_capacity(stages.len());

    for stage in &stages {
        if stage.applied_edits == 0 {
            continue;
        }
        let changed = stage.original != stage.current;
        let before_norm = crate::snapshots::normalize_diff_text(&stage.original);
        let after_norm = crate::snapshots::normalize_diff_text(&stage.current);
        let diff = TextDiff::from_lines(before_norm.as_ref(), after_norm.as_ref());
        let unified = diff
            .unified_diff()
            .context_radius(3)
            .header(
                &format!("a/{}", stage.path.display()),
                &format!("b/{}", stage.path.display()),
            )
            .to_string();

        let note_suffix = if stage.notes.is_empty() {
            String::new()
        } else {
            format!(" [{}]", stage.notes.join("; "))
        };

        let mut snap_suffix = String::new();
        if changed {
            modified_files += 1;
            if !params.dry_run {
                atomic_write(&stage.path, stage.current.as_bytes())
                    .with_context(|| format!("failed to write {}", stage.path.display()))?;
                if let Some(rec) = ctx.snapshots.record_text_change_with_turn(
                    &snap_cfg,
                    "batch_edit",
                    &stage.path,
                    Some(stage.original.as_bytes()),
                    stage.current.as_bytes(),
                    None,
                    ctx.current_turn.as_ref(),
                ) {
                    snap_suffix = format!(" [snapshot: {}]", rec.id);
                }
            }
        }

        let body = if unified.is_empty() {
            "(no changes)".to_string()
        } else {
            unified
        };
        file_sections.push(format!(
            "--- {}{}{} ({} edit{}) ---\n{}",
            stage.path.display(),
            note_suffix,
            snap_suffix,
            stage.applied_edits,
            if stage.applied_edits == 1 { "" } else { "s" },
            body
        ));
    }

    let prefix = if params.dry_run { "[dry_run] " } else { "" };
    let header = format!(
        "{prefix}[batch_edit: {applied_total}/{} edits applied | {modified_files} files modified | {} errors]\n",
        params.edits.len(),
        errors.len()
    );

    let mut body = String::new();
    if !errors.is_empty() {
        body.push_str("Errors:\n");
        for err in &errors {
            body.push_str(&format!("  - {err}\n"));
        }
        body.push('\n');
    }
    body.push_str(&file_sections.join("\n\n"));

    let max_output = ctx.config_snapshot().exec.max_output_bytes;
    let (bounded, truncated) = truncate_head_tail(&body, max_output);
    let footer = if truncated {
        "\n[output truncated; inspect full per-file diffs in the Snapshots tab]"
    } else {
        ""
    };
    let full = format!("{header}{bounded}{footer}");
    if applied_total == 0 && !errors.is_empty() {
        Ok(ToolOutput::err(full))
    } else {
        Ok(ToolOutput::ok(full))
    }
}

#[derive(Deserialize)]
struct ListDirArgs {
    path: Option<String>,
    max_depth: Option<usize>,
    sort_by: Option<String>,
    #[serde(default)]
    include_hidden: bool,
    max_entries: Option<usize>,
}

struct DirEntryItem {
    rel_path: String,
    is_dir: bool,
    size: u64,
    modified_secs: u64,
}

pub async fn list_dir(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: ListDirArgs = serde_json::from_value(args).context("invalid list_dir arguments")?;
    let target_raw = match params.path {
        Some(p) => p,
        None => ctx.primary_root()?.to_string_lossy().to_string(),
    };
    let resolved = ctx.resolve_for_read(&target_raw)?;
    if !resolved.is_dir() {
        return Ok(ToolOutput::err(format!(
            "target is not a directory: {}",
            resolved.display()
        )));
    }

    let max_depth = params.max_depth.unwrap_or(2).clamp(1, 6);
    let max_entries = params.max_entries.unwrap_or(200).clamp(1, 1000);
    let sort_by = params.sort_by.as_deref().unwrap_or("name");

    let mut items: Vec<DirEntryItem> = Vec::new();
    let walker = WalkDir::new(&resolved)
        .min_depth(1)
        .max_depth(max_depth)
        .follow_links(false);

    for entry in walker.into_iter().filter_entry(|e| {
        if params.include_hidden {
            return true;
        }
        e.file_name()
            .to_str()
            .map(|name| !name.starts_with('.'))
            .unwrap_or(true)
    }) {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if let Ok(canon) = fs::canonicalize(path) {
            if !ctx.is_within_readable_roots(&canon) {
                continue;
            }
        }
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let rel = portable_rel_path(path, &resolved);
        let modified_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        items.push(DirEntryItem {
            rel_path: rel,
            is_dir: meta.is_dir(),
            size: if meta.is_dir() { 0 } else { meta.len() },
            modified_secs,
        });
    }

    match sort_by {
        "size" => items.sort_by(|a, b| {
            b.size
                .cmp(&a.size)
                .then_with(|| a.rel_path.cmp(&b.rel_path))
        }),
        "modified" => items.sort_by(|a, b| {
            b.modified_secs
                .cmp(&a.modified_secs)
                .then_with(|| a.rel_path.cmp(&b.rel_path))
        }),
        _ => items.sort_by(|a, b| a.rel_path.cmp(&b.rel_path)),
    }

    let total = items.len();
    let truncated = total > max_entries;
    items.truncate(max_entries);

    let mut out = format!(
        "[dir: {} | entries: {}{} | sort: {}]\n",
        resolved.display(),
        items.len(),
        if truncated {
            format!(" of {total}")
        } else {
            String::new()
        },
        sort_by
    );
    for item in items {
        if item.is_dir {
            out.push_str(&format!("  [dir]  {}/\n", item.rel_path));
        } else {
            out.push_str(&format!(
                "  {:>9}  {}\n",
                format_bytes(item.size),
                item.rel_path
            ));
        }
    }
    Ok(ToolOutput::ok(out))
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[derive(Deserialize)]
struct MoveFileArgs {
    source: String,
    destination: String,
    #[serde(default)]
    overwrite: bool,
}

pub async fn move_file(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: MoveFileArgs =
        serde_json::from_value(args).context("invalid move_file arguments")?;
    let src = ctx.resolve_existing(&params.source)?;
    if ctx.is_root_dir(&src) {
        return Ok(ToolOutput::err(
            "refusing to move an allowed_root directory",
        ));
    }
    let dst = ctx.resolve_for_write(&params.destination)?;

    if dst.exists() && !params.overwrite {
        return Ok(ToolOutput::err(format!(
            "destination already exists and overwrite=false: {}",
            dst.display()
        )));
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }

    let src_is_file = src.is_file();
    let src_bytes = if src_is_file {
        fs::read(&src).ok()
    } else {
        None
    };
    let dst_before = if src_is_file && dst.is_file() {
        fs::read(&dst).ok()
    } else {
        None
    };

    if let Err(err) = fs::rename(&src, &dst) {
        // Fallback for cross-device moves of regular files
        if src.is_file() {
            fs::copy(&src, &dst).with_context(|| {
                format!(
                    "failed to copy {} -> {} ({err})",
                    src.display(),
                    dst.display()
                )
            })?;
            fs::remove_file(&src)?;
        } else {
            return Err(err)
                .with_context(|| format!("failed to move {} -> {}", src.display(), dst.display()));
        }
    }

    let snap_suffix = if let Some(sb) = src_bytes.as_deref() {
        let snap_cfg = ctx.config_snapshot().snapshots;
        ctx.snapshots
            .record_move_file_with_turn(
                &snap_cfg,
                &src,
                &dst,
                sb,
                dst_before.as_deref(),
                ctx.current_turn.as_ref(),
            )
            .map(|r| format!(" [snapshot: {}]", r.id))
            .unwrap_or_default()
    } else {
        String::new()
    };

    Ok(ToolOutput::ok(format!(
        "Moved {} -> {}{}",
        src.display(),
        dst.display(),
        snap_suffix
    )))
}

#[derive(Deserialize)]
struct DeleteFileArgs {
    path: String,
    #[serde(default)]
    permanent: bool,
}

pub async fn delete_file(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: DeleteFileArgs =
        serde_json::from_value(args).context("invalid delete_file arguments")?;
    let resolved = ctx.resolve_existing(&params.path)?;

    if ctx.is_root_dir(&resolved) {
        return Ok(ToolOutput::err(format!(
            "refusing to delete configured allowed_root: {}",
            resolved.display()
        )));
    }

    let before_bytes = if resolved.is_file() {
        fs::read(&resolved).ok()
    } else {
        None
    };

    if params.permanent {
        if !ctx.config_snapshot().security.allow_permanent_delete {
            return Ok(ToolOutput::err(
                "permanent deletion is disabled by security.allow_permanent_delete=false in config.toml",
            ));
        }
        if resolved.is_dir() {
            fs::remove_dir_all(&resolved).with_context(|| {
                format!(
                    "failed to permanently remove directory {}",
                    resolved.display()
                )
            })?;
        } else {
            fs::remove_file(&resolved).with_context(|| {
                format!("failed to permanently remove file {}", resolved.display())
            })?;
        }
        let snap_suffix = if let Some(b) = before_bytes.as_deref() {
            let snap_cfg = ctx.config_snapshot().snapshots;
            ctx.snapshots
                .record_delete_file_with_turn(&snap_cfg, &resolved, b, ctx.current_turn.as_ref())
                .map(|r| format!(" [snapshot: {}]", r.id))
                .unwrap_or_default()
        } else {
            String::new()
        };
        return Ok(ToolOutput::ok(format!(
            "Permanently deleted {}{}",
            resolved.display(),
            snap_suffix
        )));
    }

    trash::delete(&resolved)
        .with_context(|| format!("failed to move {} to OS trash", resolved.display()))?;
    let snap_suffix = if let Some(b) = before_bytes.as_deref() {
        let snap_cfg = ctx.config_snapshot().snapshots;
        ctx.snapshots
            .record_delete_file_with_turn(&snap_cfg, &resolved, b, ctx.current_turn.as_ref())
            .map(|r| format!(" [snapshot: {}]", r.id))
            .unwrap_or_default()
    } else {
        String::new()
    };
    Ok(ToolOutput::ok(format!(
        "Moved {} to OS trash{}",
        resolved.display(),
        snap_suffix
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_match_preferred() {
        let orig = "fn main() {\n    let x = 1;\n}\n";
        let spec = EditSpec {
            old_text: Some("    let x = 1;"),
            new_text: "    let x = 2;",
            replace_all: false,
            start_line: None,
            end_line: None,
        };
        let (updated, mode) = apply_edit_operation(orig, Path::new("main.rs"), &spec).unwrap();
        assert_eq!(mode, MatchMode::Exact);
        assert_eq!(updated, "fn main() {\n    let x = 2;\n}\n");
    }

    #[test]
    fn crlf_normalized_preserves_crlf() {
        let orig = "line1\r\nline2\r\nline3\r\n";
        let spec = EditSpec {
            old_text: Some("line1\nline2"),
            new_text: "line1\nline2_edited",
            replace_all: false,
            start_line: None,
            end_line: None,
        };
        let (updated, mode) = apply_edit_operation(orig, Path::new("win.txt"), &spec).unwrap();
        assert_eq!(mode, MatchMode::CrlfNormalized);
        assert_eq!(updated, "line1\r\nline2_edited\r\nline3\r\n");
    }

    #[test]
    fn indent_tolerant_rebases_indentation_safely() {
        let orig = "def f():\n    if True:\n        x = 1\n        y = 2\n    return x\n";
        let spec = EditSpec {
            old_text: Some("  if True:\n      x = 1\n      y = 2"),
            new_text: "  if True:\n      x = 10\n      y = 20",
            replace_all: false,
            start_line: None,
            end_line: None,
        };
        let (updated, mode) = apply_edit_operation(orig, Path::new("app.py"), &spec).unwrap();
        assert_eq!(mode, MatchMode::IndentTolerant);
        assert_eq!(
            updated,
            "def f():\n    if True:\n        x = 10\n        y = 20\n    return x\n"
        );
    }

    #[test]
    fn indent_tolerant_rejects_ambiguous_matches() {
        let orig = "    if ok:\n        a = 1\n    if ok:\n        a = 1\n";
        let spec = EditSpec {
            old_text: Some("  if ok:\n      a = 1"),
            new_text: "  if ok:\n      a = 2",
            replace_all: false,
            start_line: None,
            end_line: None,
        };
        let err = apply_edit_operation(orig, Path::new("dup.py"), &spec).unwrap_err();
        assert!(err.contains("matched 2 times (indent-tolerant)"));
    }

    #[test]
    fn indent_tolerant_rejects_mismatched_relative_indent() {
        let orig = "    if ok:\n        run()\n";
        let spec = EditSpec {
            old_text: Some("if ok:\nrun()"),
            new_text: "if ok:\n    run2()",
            replace_all: false,
            start_line: None,
            end_line: None,
        };
        let err = apply_edit_operation(orig, Path::new("py.py"), &spec).unwrap_err();
        assert!(err.contains("not found"));
    }

    #[test]
    fn exact_single_line_match_preserves_crlf_in_multiline_replacement() {
        let orig = "a\r\nMARKER\r\nb\r\n";
        let spec = EditSpec {
            old_text: Some("MARKER"),
            new_text: "line1\nline2",
            replace_all: false,
            start_line: None,
            end_line: None,
        };
        let (updated, mode) = apply_edit_operation(orig, Path::new("t.txt"), &spec).unwrap();
        assert_eq!(mode, MatchMode::Exact);
        assert_eq!(updated, "a\r\nline1\r\nline2\r\nb\r\n");
    }

    #[test]
    fn read_resolved_file_decodes_utf16_le_bom_and_rejects_binary() {
        let dir = tempfile::tempdir().unwrap();
        let utf16_path = dir.path().join("log.txt");
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "第一行\r\nsecond line".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        fs::write(&utf16_path, bytes).unwrap();

        let out = read_resolved_file(&utf16_path, None, None, 4096).unwrap();
        assert!(out.contains("lines 1-2 of 2"));
        assert!(out.contains("第一行\nsecond line"));

        let bin_path = dir.path().join("bin.dat");
        fs::write(&bin_path, [0x7F, b'E', b'L', b'F', 0x00, 0x02]).unwrap();
        let err = read_resolved_file(&bin_path, None, None, 4096).unwrap_err();
        assert!(err.contains("refusing to read binary file"));
    }
}
