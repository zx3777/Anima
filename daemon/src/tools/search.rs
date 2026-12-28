use anyhow::{Context, Result};
use ignore::{WalkBuilder, WalkState};
use regex::{Regex, RegexBuilder};
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::registry::ToolDefinition;
use crate::tools::{ToolContext, ToolOutput};
use crate::util::{decode_text_bytes, portable_rel_path, truncate_head_tail};

const DEFAULT_MAX_SEARCH_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MIN_SEARCH_FILE_BYTES: u64 = 1024;
const MAX_SEARCH_FILE_BYTES: u64 = 20 * 1024 * 1024;
const MAX_PARALLEL_THREADS: usize = 8;
const MAX_SKIPPED_LISTED: usize = 5;

pub fn definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "search_code".to_string(),
            description: "Fast parallel .gitignore-aware regex/literal code search inside allowed_roots (powered by ignore + regex), skipping binary files and oversized files (>2 MB by default when searching directories; reports skipped filenames).".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "pattern": { "type": "string", "description": "Regex pattern (or literal text when literal=true)." },
                    "path": { "type": "string", "description": "Directory or file inside allowed_roots (defaults to primary root)." },
                    "literal": { "type": "boolean", "description": "Escape regex metacharacters and treat pattern as literal string (default false)." },
                    "case_insensitive": { "type": "boolean", "description": "Case-insensitive matching (default false)." },
                    "glob": { "type": "string", "description": "Optional filename/path glob filter such as '*.rs' or 'src/*.ts'." },
                    "max_results": { "type": "integer", "minimum": 1, "maximum": 500, "description": "Maximum matching lines to return (default 100, max 500)." },
                    "context_lines": { "type": "integer", "minimum": 0, "maximum": 5, "description": "Lines of context before/after each match (default 0)." },
                    "max_file_bytes": { "type": "integer", "minimum": 1024, "maximum": 20971520, "description": "Skip files larger than this size in bytes (default 2097152 = 2 MB for directory scans; 20 MB when targeting a single file)." }
                },
                "required": ["pattern"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "find_files".to_string(),
            description: "Find files inside allowed_roots respecting .gitignore with substring or glob matching.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Optional case-insensitive substring or '*'/ '?' glob matched against relative path." },
                    "path": { "type": "string", "description": "Search root inside allowed_roots (defaults to primary root)." },
                    "max_depth": { "type": "integer", "minimum": 1, "maximum": 20, "description": "Maximum traversal depth (default 10)." },
                    "max_results": { "type": "integer", "minimum": 1, "maximum": 1000, "description": "Maximum files to return (default 200, max 1000)." }
                },
                "additionalProperties": false
            }),
        },
    ]
}

fn compile_glob(glob: &str) -> Result<Regex> {
    let mut rx = String::from("^");
    let has_slash = glob.contains('/');
    if !has_slash {
        rx.push_str("(?:.*/)?");
    }
    for ch in glob.chars() {
        match ch {
            '*' => rx.push_str(".*"),
            '?' => rx.push('.'),
            '.' | '+' | '(' | ')' | '|' | '^' | '$' | '[' | ']' | '{' | '}' | '\\' => {
                rx.push('\\');
                rx.push(ch);
            }
            c => rx.push(c),
        }
    }
    rx.push('$');
    Regex::new(&rx).context("invalid glob pattern")
}

fn is_path_within_roots(roots: &[PathBuf], path: &Path) -> bool {
    if let Ok(canon) = fs::canonicalize(path) {
        return roots.iter().any(|r| canon.starts_with(r));
    }
    false
}

fn is_path_within_sandbox(ctx: &ToolContext, path: &Path) -> bool {
    if let Ok(canon) = fs::canonicalize(path) {
        return ctx.is_within_readable_roots(&canon);
    }
    false
}

#[derive(Deserialize)]
struct SearchCodeArgs {
    pattern: String,
    path: Option<String>,
    #[serde(default)]
    literal: bool,
    #[serde(default)]
    case_insensitive: bool,
    glob: Option<String>,
    max_results: Option<usize>,
    context_lines: Option<usize>,
    max_file_bytes: Option<u64>,
}

struct SearchHit {
    display_path: String,
    line_no: usize,
    formatted: String,
    needs_separator: bool,
}

struct ParallelSearchParams {
    root: PathBuf,
    roots: Vec<PathBuf>,
    re: Regex,
    glob_re: Option<Regex>,
    max_results: usize,
    context_lines: usize,
    max_file_bytes: u64,
}

struct ParallelSearchOutcome {
    hits: Vec<SearchHit>,
    files_searched: usize,
    skipped_large_files: Vec<String>,
    truncated_hits: bool,
}

fn display_path_for(path: &Path, rel: String) -> String {
    if rel.is_empty() {
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string()
    } else {
        rel
    }
}

fn run_parallel_search(params: ParallelSearchParams) -> ParallelSearchOutcome {
    let ParallelSearchParams {
        root,
        roots,
        re,
        glob_re,
        max_results,
        context_lines,
        max_file_bytes,
    } = params;

    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, MAX_PARALLEL_THREADS))
        .unwrap_or(4);

    let root = Arc::new(root);
    let roots = Arc::new(roots);
    let re = Arc::new(re);
    let glob_re = Arc::new(glob_re);
    let files_searched = Arc::new(AtomicUsize::new(0));
    let skipped_large_files: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let hit_count = Arc::new(AtomicUsize::new(0));
    let truncated_hits = Arc::new(AtomicBool::new(false));
    let collected: Arc<Mutex<Vec<SearchHit>>> = Arc::new(Mutex::new(Vec::new()));

    let walker = WalkBuilder::new(root.as_ref())
        .threads(threads)
        .follow_links(false)
        .hidden(false)
        .require_git(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .filter_entry(|e| e.file_name().to_str() != Some(".git"))
        .build_parallel();

    walker.run(|| {
        let root = Arc::clone(&root);
        let roots = Arc::clone(&roots);
        let re = Arc::clone(&re);
        let glob_re = Arc::clone(&glob_re);
        let files_searched = Arc::clone(&files_searched);
        let skipped_large_files = Arc::clone(&skipped_large_files);
        let hit_count = Arc::clone(&hit_count);
        let truncated_hits = Arc::clone(&truncated_hits);
        let collected = Arc::clone(&collected);

        Box::new(move |entry_res| {
            if hit_count.load(Ordering::Relaxed) >= max_results {
                return WalkState::Quit;
            }
            let Ok(entry) = entry_res else {
                return WalkState::Continue;
            };
            let path = entry.path();
            if !path.is_file() {
                return WalkState::Continue;
            }
            if !is_path_within_roots(&roots, path) {
                return WalkState::Continue;
            }

            let rel = portable_rel_path(path, &root);
            if let Some(g) = glob_re.as_ref() {
                let cmp = if rel.is_empty() {
                    path.file_name().and_then(|s| s.to_str()).unwrap_or("")
                } else {
                    rel.as_str()
                };
                if !g.is_match(cmp) {
                    return WalkState::Continue;
                }
            }

            let display_path = display_path_for(path, rel);

            if let Ok(meta) = entry.metadata() {
                if meta.len() > max_file_bytes {
                    skipped_large_files.lock().unwrap().push(display_path);
                    return WalkState::Continue;
                }
            }

            let Ok(bytes) = fs::read(path) else {
                return WalkState::Continue;
            };
            if bytes.len() as u64 > max_file_bytes {
                skipped_large_files.lock().unwrap().push(display_path);
                return WalkState::Continue;
            }
            let Ok(content) = decode_text_bytes(bytes) else {
                return WalkState::Continue;
            };

            files_searched.fetch_add(1, Ordering::Relaxed);
            let lines: Vec<&str> = content.lines().collect();

            let mut local_hits: Vec<SearchHit> = Vec::new();
            for (idx, line) in lines.iter().enumerate() {
                if !re.is_match(line) {
                    continue;
                }
                if hit_count.load(Ordering::Relaxed) + local_hits.len() >= max_results {
                    truncated_hits.store(true, Ordering::Relaxed);
                    break;
                }

                if context_lines == 0 {
                    local_hits.push(SearchHit {
                        display_path: display_path.clone(),
                        line_no: idx + 1,
                        formatted: format!("{display_path}:{}: {line}", idx + 1),
                        needs_separator: false,
                    });
                } else {
                    let start = idx.saturating_sub(context_lines);
                    let end = (idx + context_lines + 1).min(lines.len());
                    let mut block = Vec::with_capacity(end - start);
                    for (j, ctx_line) in lines.iter().enumerate().take(end).skip(start) {
                        let marker = if j == idx { ':' } else { '-' };
                        block.push(format!("{display_path}{marker}{}: {ctx_line}", j + 1));
                    }
                    local_hits.push(SearchHit {
                        display_path: display_path.clone(),
                        line_no: idx + 1,
                        formatted: block.join("\n"),
                        needs_separator: end < lines.len(),
                    });
                }
            }

            if !local_hits.is_empty() {
                let mut guard = collected.lock().unwrap();
                let remaining = max_results.saturating_sub(guard.len());
                if remaining == 0 {
                    truncated_hits.store(true, Ordering::Relaxed);
                    return WalkState::Quit;
                }
                if local_hits.len() > remaining {
                    local_hits.truncate(remaining);
                    truncated_hits.store(true, Ordering::Relaxed);
                }
                let added = local_hits.len();
                guard.extend(local_hits);
                let total = hit_count.fetch_add(added, Ordering::Relaxed) + added;
                if total >= max_results {
                    return WalkState::Quit;
                }
            }

            WalkState::Continue
        })
    });

    let mut hits = match Arc::try_unwrap(collected) {
        Ok(mutex) => mutex.into_inner().unwrap(),
        Err(arc) => {
            let mut guard = arc.lock().unwrap();
            std::mem::take(&mut *guard)
        }
    };
    hits.sort_by(|a, b| {
        a.display_path
            .cmp(&b.display_path)
            .then_with(|| a.line_no.cmp(&b.line_no))
    });
    let mut was_truncated = truncated_hits.load(Ordering::Relaxed);
    if hits.len() > max_results {
        hits.truncate(max_results);
        was_truncated = true;
    }

    let mut skipped = match Arc::try_unwrap(skipped_large_files) {
        Ok(mutex) => mutex.into_inner().unwrap(),
        Err(arc) => {
            let mut guard = arc.lock().unwrap();
            std::mem::take(&mut *guard)
        }
    };
    skipped.sort();

    ParallelSearchOutcome {
        hits,
        files_searched: files_searched.load(Ordering::Relaxed),
        skipped_large_files: skipped,
        truncated_hits: was_truncated,
    }
}

pub async fn search_code(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: SearchCodeArgs =
        serde_json::from_value(args).context("invalid search_code arguments")?;
    if params.pattern.is_empty() {
        return Ok(ToolOutput::err("pattern must not be empty"));
    }

    let raw_pattern = if params.literal {
        regex::escape(&params.pattern)
    } else {
        params.pattern.clone()
    };
    let re = RegexBuilder::new(&raw_pattern)
        .case_insensitive(params.case_insensitive)
        .build()
        .context("invalid regex pattern")?;

    let glob_re = match &params.glob {
        Some(g) if !g.trim().is_empty() => Some(compile_glob(g.trim())?),
        _ => None,
    };

    let target_raw = match params.path {
        Some(p) => p,
        None => ctx.primary_root()?.to_string_lossy().to_string(),
    };
    let root = ctx.resolve_for_read(&target_raw)?;
    let roots = ctx.readable_roots_snapshot();
    let max_results = params.max_results.unwrap_or(100).clamp(1, 500);
    let context_lines = params.context_lines.unwrap_or(0).min(5);
    let default_limit = if root.is_file() {
        MAX_SEARCH_FILE_BYTES
    } else {
        DEFAULT_MAX_SEARCH_FILE_BYTES
    };
    let max_file_bytes = params
        .max_file_bytes
        .unwrap_or(default_limit)
        .clamp(MIN_SEARCH_FILE_BYTES, MAX_SEARCH_FILE_BYTES);

    let outcome = tokio::task::spawn_blocking(move || {
        run_parallel_search(ParallelSearchParams {
            root,
            roots,
            re,
            glob_re,
            max_results,
            context_lines,
            max_file_bytes,
        })
    })
    .await
    .context("parallel search task failed")?;

    let skipped_note = if outcome.skipped_large_files.is_empty() {
        String::new()
    } else {
        let total = outcome.skipped_large_files.len();
        let preview = outcome
            .skipped_large_files
            .iter()
            .take(MAX_SKIPPED_LISTED)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        let extra = if total > MAX_SKIPPED_LISTED {
            format!(" (+{} more)", total - MAX_SKIPPED_LISTED)
        } else {
            String::new()
        };
        format!(
            " | skipped >{} ({total}): {preview}{extra}",
            format_size(max_file_bytes)
        )
    };
    let header = format!(
        "[search_code: '{}' | files searched: {}{} | matches: {}{}]\n",
        params.pattern,
        outcome.files_searched,
        skipped_note,
        outcome.hits.len(),
        if outcome.truncated_hits {
            " (limit reached)"
        } else {
            ""
        }
    );

    let body = if outcome.hits.is_empty() {
        "(no matches)".to_string()
    } else {
        let mut rendered: Vec<String> = Vec::with_capacity(outcome.hits.len() * 2);
        for hit in &outcome.hits {
            rendered.push(hit.formatted.clone());
            if hit.needs_separator {
                rendered.push("--".to_string());
            }
        }
        rendered.join("\n")
    };
    let (bounded, _) = truncate_head_tail(&body, ctx.config_snapshot().exec.max_output_bytes);
    Ok(ToolOutput::ok(format!("{header}{bounded}")))
}

#[derive(Deserialize)]
struct FindFilesArgs {
    query: Option<String>,
    path: Option<String>,
    max_depth: Option<usize>,
    max_results: Option<usize>,
}

pub async fn find_files(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: FindFilesArgs =
        serde_json::from_value(args).context("invalid find_files arguments")?;
    let target_raw = match params.path {
        Some(p) => p,
        None => ctx.primary_root()?.to_string_lossy().to_string(),
    };
    let root = ctx.resolve_for_read(&target_raw)?;
    if !root.is_dir() {
        return Ok(ToolOutput::err(format!(
            "target is not a directory: {}",
            root.display()
        )));
    }

    let max_depth = params.max_depth.unwrap_or(10).clamp(1, 20);
    let max_results = params.max_results.unwrap_or(200).clamp(1, 1000);

    let query_trimmed = params
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let glob_re = match query_trimmed {
        Some(q) if q.contains('*') || q.contains('?') => Some(compile_glob(q)?),
        _ => None,
    };
    let substr_lower = query_trimmed
        .filter(|q| !q.contains('*') && !q.contains('?'))
        .map(str::to_lowercase);

    let mut matched: Vec<(String, u64)> = Vec::new();
    let walker = WalkBuilder::new(&root)
        .follow_links(false)
        .hidden(false)
        .max_depth(Some(max_depth))
        .require_git(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .filter_entry(|e| e.file_name().to_str() != Some(".git"))
        .build();

    for entry in walker {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if !path.is_file() || !is_path_within_sandbox(ctx, path) {
            continue;
        }
        let rel = portable_rel_path(path, &root);

        if let Some(g) = &glob_re {
            if !g.is_match(&rel) {
                continue;
            }
        } else if let Some(sub) = &substr_lower {
            if !rel.to_lowercase().contains(sub) {
                continue;
            }
        }

        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        matched.push((rel, size));
    }

    matched.sort_by(|a, b| a.0.cmp(&b.0));
    let total = matched.len();
    let truncated = total > max_results;
    matched.truncate(max_results);

    let mut out = format!(
        "[find_files: {} | showing {} of {} files]\n",
        root.display(),
        matched.len(),
        total
    );
    for (rel, size) in matched {
        out.push_str(&format!("  {:>8}  {}\n", format_size(size), rel));
    }
    if truncated {
        out.push_str("... (more files omitted; narrow query or raise max_results)\n");
    }
    Ok(ToolOutput::ok(out))
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parallel_search_finds_sorted_matches_and_reports_oversized() {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        fs::write(root.join("b.rs"), "fn alpha() {}\nfn target() {}\n").unwrap();
        fs::write(root.join("a.rs"), "fn target() {}\n").unwrap();
        fs::write(root.join("huge.txt"), "target\n".repeat(500)).unwrap();

        let re = Regex::new("target").unwrap();
        let outcome = run_parallel_search(ParallelSearchParams {
            root: root.clone(),
            roots: vec![root],
            re,
            glob_re: None,
            max_results: 50,
            context_lines: 0,
            max_file_bytes: 1024,
        });

        assert_eq!(outcome.skipped_large_files, vec!["huge.txt".to_string()]);
        assert_eq!(outcome.hits.len(), 2);
        assert_eq!(outcome.hits[0].display_path, "a.rs");
        assert_eq!(outcome.hits[0].line_no, 1);
        assert_eq!(outcome.hits[1].display_path, "b.rs");
        assert_eq!(outcome.hits[1].line_no, 2);
    }

    #[test]
    fn parallel_search_reads_utf16_bom_logs_and_skips_binary() {
        let dir = tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();

        let mut utf16_bytes = vec![0xFF, 0xFE];
        for unit in "info ok\r\n错误 target_hit\r\n".encode_utf16() {
            utf16_bytes.extend_from_slice(&unit.to_le_bytes());
        }
        fs::write(root.join("ps.log"), utf16_bytes).unwrap();
        fs::write(root.join("raw.bin"), b"target_hit\x00binary").unwrap();

        let re = Regex::new("target_hit").unwrap();
        let outcome = run_parallel_search(ParallelSearchParams {
            root: root.clone(),
            roots: vec![root],
            re,
            glob_re: None,
            max_results: 50,
            context_lines: 0,
            max_file_bytes: 1024 * 1024,
        });

        assert_eq!(outcome.hits.len(), 1);
        assert_eq!(outcome.hits[0].display_path, "ps.log");
        assert_eq!(outcome.hits[0].line_no, 2);
    }
}
