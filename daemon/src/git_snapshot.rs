use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::process::Command;

use crate::config::SnapshotsConfig;
use crate::snapshots::SnapshotTurn;
use crate::tools::ToolContext;

const REAL_REPO_SHADOW_EXCLUDE: &str = ".git/\n";
const NESTED_GIT_MAX_REPOS: usize = 8;
const NESTED_GIT_WALK_BUDGET: usize = 2_048;

type ShadowLockMap = std::sync::Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>;

static SHADOW_REPO_LOCKS: std::sync::OnceLock<ShadowLockMap> = std::sync::OnceLock::new();
static SHADOW_GLOBAL_PRUNE_RUNNING: AtomicBool = AtomicBool::new(false);

struct AtomicFlagGuard(&'static AtomicBool);

impl Drop for AtomicFlagGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn shadow_repo_lock(shadow_dir: &Path) -> Arc<tokio::sync::Mutex<()>> {
    let map_lock = SHADOW_REPO_LOCKS.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    let mut map = map_lock.lock().unwrap_or_else(|e| e.into_inner());
    map.entry(shadow_dir.to_path_buf())
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .clone()
}

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let mut lock_os = self.0.as_os_str().to_os_string();
        lock_os.push(".lock");
        let _ = fs::remove_file(PathBuf::from(lock_os));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitChangeKind {
    Added,
    Modified,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitDiffEntry {
    pub kind: GitChangeKind,
    pub old_oid: String,
    pub rel_path: String,
}

pub struct ExecSnapshotOutcome {
    pub recorded_count: usize,
    pub skipped_note: Option<String>,
}

struct SingleRepoSession {
    work_tree_raw: PathBuf,
    work_tree_git: PathBuf,
    shadow_dir_git: PathBuf,
    real_git_objects: Option<PathBuf>,
    before_tree: String,
}

pub struct GitSnapshotSession {
    repos: Vec<SingleRepoSession>,
    timeout: Duration,
    cold_timeout: Duration,
    compression: u8,
    reuse_index: bool,
    respect_autocrlf: bool,
}

#[derive(Clone, Copy)]
struct GitExecOpts {
    timeout: Duration,
    compression: u8,
    respect_autocrlf: bool,
}

/// Conservative fast-path filter that skips before/after tree snapshots for
/// clearly read-only commands without shell redirections or chaining.
pub fn is_likely_readonly_command(command_line: &str) -> bool {
    let trimmed = command_line.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.contains('>')
        || trimmed.contains('|')
        || trimmed.contains('&')
        || trimmed.contains(';')
        || trimmed.contains('`')
        || trimmed.contains("$(")
        || trimmed.contains('\n')
    {
        return false;
    }

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.is_empty() {
        return true;
    }

    let raw_head = tokens[0].trim_matches(|c| c == '"' || c == '\'');
    let head = Path::new(raw_head)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(raw_head)
        .to_ascii_lowercase();
    let head = head.strip_suffix(".exe").unwrap_or(&head);

    if tokens.len() == 2 && matches!(tokens[1], "--version" | "-v" | "-V" | "version") {
        return true;
    }

    if matches!(
        head,
        "ls" | "dir"
            | "pwd"
            | "echo"
            | "cat"
            | "type"
            | "head"
            | "tail"
            | "wc"
            | "where"
            | "which"
            | "whoami"
            | "hostname"
            | "date"
            | "ver"
            | "uname"
            | "rg"
            | "grep"
            | "findstr"
            | "tree"
            | "stat"
            | "file"
            | "env"
            | "printenv"
            | "ps"
            | "tasklist"
    ) {
        return true;
    }

    if head == "git" {
        return tokens.get(1).is_some_and(|sub| {
            matches!(
                *sub,
                "status"
                    | "log"
                    | "diff"
                    | "show"
                    | "rev-parse"
                    | "describe"
                    | "ls-files"
                    | "blame"
                    | "shortlog"
            )
        });
    }

    false
}

/// Strips Windows `\\?\` verbatim prefixes that Git for Windows / MSYS2 cannot
/// consume in `GIT_DIR` / `GIT_WORK_TREE` / `GIT_ALTERNATE_OBJECT_DIRECTORIES`.
pub fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

fn fnv1a_hex(input: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn find_snapshot_root(cwd: &Path, allowed_roots: &[PathBuf]) -> (PathBuf, Option<PathBuf>) {
    let matching_root = allowed_roots
        .iter()
        .filter(|r| cwd.starts_with(r))
        .max_by_key(|r| r.as_os_str().len())
        .cloned();

    let stop_at = matching_root.as_deref().unwrap_or(cwd);
    let mut cur = Some(cwd);
    while let Some(dir) = cur {
        let objects = dir.join(".git").join("objects");
        if objects.is_dir() {
            return (dir.to_path_buf(), Some(objects));
        }
        if dir == stop_at {
            break;
        }
        cur = dir.parent();
    }

    (stop_at.to_path_buf(), None)
}

fn is_skipped_nested_dir_name(name: &str) -> bool {
    matches!(
        name,
        ".git"
            | "node_modules"
            | ".venv"
            | "venv"
            | "__pycache__"
            | "target"
            | "dist"
            | "build"
            | ".next"
            | ".nuxt"
            | ".cache"
            | ".idea"
    )
}

fn find_nested_git_repos(parent_root: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut found: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut visited: usize = 0;

    let Ok(level1) = fs::read_dir(parent_root) else {
        return found;
    };
    let mut level1_dirs: Vec<PathBuf> = Vec::new();
    for entry in level1.flatten() {
        visited += 1;
        if visited > NESTED_GIT_WALK_BUDGET {
            break;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() {
            continue;
        }
        let name = entry.file_name();
        if is_skipped_nested_dir_name(&name.to_string_lossy()) {
            continue;
        }
        level1_dirs.push(entry.path());
    }
    level1_dirs.sort();

    let mut pending_level2: Vec<PathBuf> = Vec::new();
    for dir in level1_dirs {
        let objects = dir.join(".git").join("objects");
        if objects.is_dir() {
            found.push((dir, objects));
            if found.len() >= NESTED_GIT_MAX_REPOS {
                return found;
            }
        } else {
            pending_level2.push(dir);
        }
    }

    for dir in pending_level2 {
        if found.len() >= NESTED_GIT_MAX_REPOS || visited > NESTED_GIT_WALK_BUDGET {
            break;
        }
        let Ok(level2) = fs::read_dir(&dir) else {
            continue;
        };
        let mut sub_dirs: Vec<PathBuf> = Vec::new();
        for entry in level2.flatten() {
            visited += 1;
            if visited > NESTED_GIT_WALK_BUDGET {
                break;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if !ft.is_dir() {
                continue;
            }
            let name = entry.file_name();
            if is_skipped_nested_dir_name(&name.to_string_lossy()) {
                continue;
            }
            sub_dirs.push(entry.path());
        }
        sub_dirs.sort();
        for sub in sub_dirs {
            let objects = sub.join(".git").join("objects");
            if objects.is_dir() {
                found.push((sub, objects));
                if found.len() >= NESTED_GIT_MAX_REPOS {
                    return found;
                }
            }
        }
    }

    found
}

fn dir_size_exceeds(root: &Path, max_bytes: u64, max_entries: usize) -> bool {
    if max_bytes == 0 && max_entries == 0 {
        return false;
    }
    let mut total: u64 = 0;
    let mut visited: usize = 0;
    for entry in walkdir::WalkDir::new(root).into_iter().flatten() {
        visited += 1;
        if max_entries > 0 && visited > max_entries {
            return true;
        }
        if max_bytes > 0 && entry.file_type().is_file() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            total = total.saturating_add(meta.len());
            if total > max_bytes {
                return true;
            }
        }
    }
    false
}

#[allow(clippy::permissions_set_readonly_false)]
fn remove_dir_all_force(dir: &Path) {
    if fs::remove_dir_all(dir).is_ok() {
        return;
    }
    for entry in walkdir::WalkDir::new(dir).into_iter().flatten() {
        if let Ok(meta) = entry.metadata() {
            let mut perms = meta.permissions();
            if perms.readonly() {
                perms.set_readonly(false);
                let _ = fs::set_permissions(entry.path(), perms);
            }
        }
    }
    let _ = fs::remove_dir_all(dir);
}

fn total_dir_bytes_exceeds(root: &Path, max_bytes: u64) -> bool {
    let mut total: u64 = 0;
    for entry in walkdir::WalkDir::new(root).into_iter().flatten() {
        if entry.file_type().is_file() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            total = total.saturating_add(meta.len());
            if total > max_bytes {
                return true;
            }
        }
    }
    false
}

fn prune_shadow_base_if_exceeds(shadow_base: &Path, max_total_bytes: u64, keep_dirs: &[PathBuf]) {
    if max_total_bytes == 0 || !shadow_base.is_dir() {
        return;
    }
    if !total_dir_bytes_exceeds(shadow_base, max_total_bytes) {
        return;
    }
    let keep_names: HashSet<OsString> = keep_dirs
        .iter()
        .filter_map(|p| p.file_name().map(OsString::from))
        .collect();
    let Ok(entries) = fs::read_dir(shadow_base) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() {
            continue;
        }
        if keep_names.contains(&entry.file_name()) {
            continue;
        }
        let child_path = strip_windows_verbatim_prefix(&entry.path());
        let repo_lock = shadow_repo_lock(&child_path);
        let lock_res = repo_lock.try_lock();
        if lock_res.is_ok() {
            remove_dir_all_force(&child_path);
        }
    }
}

async fn run_git_bytes(
    git_dir: &Path,
    work_tree: Option<&Path>,
    index_file: Option<&Path>,
    alternates: Option<&Path>,
    args: &[&str],
    opts: GitExecOpts,
) -> Option<Vec<u8>> {
    let mut cmd = Command::new("git");
    cmd.arg("-c")
        .arg("core.quotepath=false")
        .arg("-c")
        .arg("core.safecrlf=false")
        .arg("-c")
        .arg("core.longpaths=true")
        .arg("-c")
        .arg("core.fsmonitor=false")
        .arg("-c")
        .arg(format!("core.compression={}", opts.compression));
    if !opts.respect_autocrlf {
        cmd.arg("-c").arg("core.autocrlf=false");
    }
    if work_tree.is_some() {
        cmd.arg("-c").arg("core.bare=false");
    }
    cmd.args(args)
        .env("GIT_DIR", git_dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    if let Some(wt) = work_tree {
        cmd.env("GIT_WORK_TREE", wt).current_dir(wt);
    }
    if let Some(idx) = index_file {
        cmd.env("GIT_INDEX_FILE", idx);
    }
    if let Some(alt) = alternates {
        cmd.env("GIT_ALTERNATE_OBJECT_DIRECTORIES", alt);
    }

    let mut child = cmd.spawn().ok()?;
    let mut stdout_pipe = child.stdout.take()?;
    let stdout_task = tokio::spawn(async move {
        use tokio::io::AsyncReadExt;
        let mut buf = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buf).await;
        buf
    });

    let status = match tokio::time::timeout(opts.timeout, child.wait()).await {
        Ok(Ok(s)) => s,
        _ => {
            let _ = child.kill().await;
            let _ = tokio::time::timeout(Duration::from_millis(500), child.wait()).await;
            return None;
        }
    };

    if !status.success() {
        return None;
    }

    tokio::time::timeout(Duration::from_secs(1), stdout_task)
        .await
        .ok()
        .and_then(|r| r.ok())
}

fn build_shadow_exclude_content(has_real_git: bool, excludes: &[String]) -> String {
    if has_real_git {
        return REAL_REPO_SHADOW_EXCLUDE.to_string();
    }
    let mut out = String::from(".git/\n");
    for item in excludes {
        let trimmed = item.trim();
        if trimmed.is_empty() || trimmed == ".git/" || trimmed == ".git" {
            continue;
        }
        out.push_str(trimmed);
        out.push('\n');
    }
    out
}

async fn ensure_shadow_repo(
    shadow_dir: &Path,
    has_real_git: bool,
    timeout: Duration,
    max_object_bytes: u64,
    max_walk_entries: usize,
    excludes: &[String],
) -> Option<bool> {
    let repo_lock = shadow_repo_lock(shadow_dir);
    let _lock = repo_lock.lock().await;
    let objects_dir = shadow_dir.join("objects");
    let mut created_fresh = false;
    if (max_object_bytes > 0 || max_walk_entries > 0)
        && objects_dir.is_dir()
        && dir_size_exceeds(&objects_dir, max_object_bytes, max_walk_entries)
    {
        remove_dir_all_force(shadow_dir);
    }

    if !shadow_dir.join("HEAD").is_file() {
        created_fresh = true;
        fs::create_dir_all(shadow_dir).ok()?;
        let mut init_cmd = Command::new("git");
        init_cmd
            .args(["init", "--bare", "--quiet"])
            .arg(shadow_dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut child = init_cmd.spawn().ok()?;
        let status = match tokio::time::timeout(timeout, child.wait()).await {
            Ok(Ok(s)) => s,
            _ => {
                let _ = child.kill().await;
                return None;
            }
        };
        if !status.success() {
            return None;
        }
    }

    let info_dir = shadow_dir.join("info");
    let _ = fs::create_dir_all(&info_dir);
    let exclude_content = build_shadow_exclude_content(has_real_git, excludes);
    let _ = fs::write(info_dir.join("exclude"), exclude_content);
    Some(created_fresh)
}

async fn capture_tree_oid_with_index(
    shadow_dir: &Path,
    work_tree: &Path,
    idx_path: &Path,
    alternates: Option<&Path>,
    opts: GitExecOpts,
) -> Option<String> {
    run_git_bytes(
        shadow_dir,
        Some(work_tree),
        Some(idx_path),
        alternates,
        &["add", "-A"],
        opts,
    )
    .await?;

    let out = run_git_bytes(
        shadow_dir,
        Some(work_tree),
        Some(idx_path),
        alternates,
        &["write-tree"],
        opts,
    )
    .await?;

    let oid = String::from_utf8_lossy(&out).trim().to_string();
    if oid.len() >= 40 && oid.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(oid)
    } else {
        None
    }
}

#[derive(Clone, Copy)]
struct CaptureOpts {
    timeout: Duration,
    cold_timeout: Duration,
    is_cold_hint: bool,
    compression: u8,
    reuse_index: bool,
    respect_autocrlf: bool,
}

async fn capture_tree_oid(
    shadow_dir: &Path,
    work_tree: &Path,
    alternates: Option<&Path>,
    opts: CaptureOpts,
) -> Option<String> {
    if !opts.reuse_index {
        let idx_path = shadow_dir.join(format!("tmp_idx_{}", uuid::Uuid::new_v4().simple()));
        let _guard = TempFileGuard(idx_path.clone());
        let eff_timeout = if opts.is_cold_hint {
            opts.cold_timeout
        } else {
            opts.timeout
        };
        return capture_tree_oid_with_index(
            shadow_dir,
            work_tree,
            &idx_path,
            alternates,
            GitExecOpts {
                timeout: eff_timeout,
                compression: opts.compression,
                respect_autocrlf: opts.respect_autocrlf,
            },
        )
        .await;
    }

    let repo_lock = shadow_repo_lock(shadow_dir);
    let _lock = repo_lock.lock().await;

    let idx_path = shadow_dir.join("index");
    let lock_path = shadow_dir.join("index.lock");
    let _ = fs::remove_file(&lock_path);

    let had_index = idx_path.is_file();
    let eff_timeout = if !had_index || opts.is_cold_hint {
        opts.cold_timeout
    } else {
        opts.timeout
    };
    let started = Instant::now();
    let first = capture_tree_oid_with_index(
        shadow_dir,
        work_tree,
        &idx_path,
        alternates,
        GitExecOpts {
            timeout: eff_timeout,
            compression: opts.compression,
            respect_autocrlf: opts.respect_autocrlf,
        },
    )
    .await;
    if first.is_some() {
        return first;
    }

    let _ = fs::remove_file(&lock_path);
    if had_index && started.elapsed() < eff_timeout / 2 {
        let _ = fs::remove_file(&idx_path);
        let retry = capture_tree_oid_with_index(
            shadow_dir,
            work_tree,
            &idx_path,
            alternates,
            GitExecOpts {
                timeout: opts.cold_timeout,
                compression: opts.compression,
                respect_autocrlf: opts.respect_autocrlf,
            },
        )
        .await;
        if retry.is_none() {
            let _ = fs::remove_file(&lock_path);
        }
        return retry;
    }

    None
}

/// Parses `git diff-tree -r --raw --no-renames -z <tree_a> <tree_b>` output.
pub fn parse_diff_tree_raw_z(raw: &[u8]) -> Vec<GitDiffEntry> {
    let parts: Vec<&[u8]> = raw.split(|&b| b == 0).collect();
    let mut entries = Vec::new();
    let mut i = 0usize;
    while i + 1 < parts.len() {
        let meta = String::from_utf8_lossy(parts[i]);
        let path_bytes = parts[i + 1];
        i += 2;

        if !meta.starts_with(':') || path_bytes.is_empty() {
            continue;
        }
        let cols: Vec<&str> = meta[1..].split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        let old_mode = cols[0];
        let new_mode = cols[1];
        if old_mode == "160000" || new_mode == "160000" {
            continue;
        }
        let old_oid = cols[2].to_string();
        let status = cols[4];
        let kind = match status.as_bytes().first().copied() {
            Some(b'A') => GitChangeKind::Added,
            Some(b'M') | Some(b'T') => GitChangeKind::Modified,
            Some(b'D') => GitChangeKind::Deleted,
            _ => continue,
        };
        let rel_path = String::from_utf8_lossy(path_bytes).to_string();
        entries.push(GitDiffEntry {
            kind,
            old_oid,
            rel_path,
        });
    }
    entries
}

async fn read_before_blob(
    repo: &SingleRepoSession,
    entry: &GitDiffEntry,
    opts: GitExecOpts,
) -> Option<Vec<u8>> {
    if opts.respect_autocrlf {
        let spec = format!("{}:{}", repo.before_tree, entry.rel_path);
        if let Some(filtered) = run_git_bytes(
            &repo.shadow_dir_git,
            Some(&repo.work_tree_git),
            None,
            repo.real_git_objects.as_deref(),
            &["cat-file", "--filters", &spec],
            opts,
        )
        .await
        {
            return Some(filtered);
        }
    }
    run_git_bytes(
        &repo.shadow_dir_git,
        None,
        None,
        repo.real_git_objects.as_deref(),
        &["cat-file", "blob", &entry.old_oid],
        opts,
    )
    .await
}

impl GitSnapshotSession {
    pub async fn prepare_before(ctx: &ToolContext, cwd: &Path, command_line: &str) -> Option<Self> {
        let snap_cfg = ctx.config_snapshot().snapshots;
        if !snap_cfg.enabled || !snap_cfg.snapshot_exec_command {
            return None;
        }
        if is_likely_readonly_command(command_line) {
            return None;
        }

        let roots = ctx.roots_snapshot();
        let (root_raw, root_git_objects) = find_snapshot_root(cwd, &roots);
        let is_non_git_parent = root_git_objects.is_none();
        let mut targets = vec![(root_raw.clone(), root_git_objects)];
        if is_non_git_parent {
            for (nested_dir, nested_objects) in find_nested_git_repos(&root_raw) {
                targets.push((nested_dir, Some(nested_objects)));
            }
        }

        let shadow_base = ctx.home_dir.join("shadow-git");
        let timeout = Duration::from_millis(snap_cfg.exec_snapshot_timeout_ms.clamp(500, 15_000));
        let cold_timeout =
            Duration::from_millis(snap_cfg.exec_snapshot_cold_timeout_ms.clamp(500, 120_000))
                .max(timeout);
        let compression = snap_cfg.exec_snapshot_compression.min(9);
        let max_object_bytes = if snap_cfg.exec_shadow_max_bytes == 0 {
            0
        } else {
            snap_cfg.exec_shadow_max_bytes.max(1024 * 1024)
        };
        let max_walk_entries = if snap_cfg.exec_shadow_max_objects == 0 {
            0
        } else {
            snap_cfg.exec_shadow_max_objects.max(256)
        };
        let reuse_index = snap_cfg.exec_snapshot_reuse_index;
        let respect_autocrlf = snap_cfg.exec_snapshot_respect_autocrlf;

        let total_max_bytes = if snap_cfg.exec_shadow_total_max_bytes == 0 {
            0
        } else {
            snap_cfg.exec_shadow_total_max_bytes.max(1024 * 1024)
        };
        let mut any_created_fresh = false;
        let mut repos = Vec::with_capacity(targets.len());
        for (work_tree_raw, real_git_objects_raw) in targets {
            let work_tree_git = strip_windows_verbatim_prefix(&work_tree_raw);
            let real_git_objects = real_git_objects_raw
                .as_deref()
                .map(strip_windows_verbatim_prefix);
            let repo_respect_autocrlf = respect_autocrlf && real_git_objects.is_some();
            let hash = fnv1a_hex(&work_tree_git.to_string_lossy().to_ascii_lowercase());
            let shadow_dir_git = strip_windows_verbatim_prefix(&shadow_base.join(hash));

            let Some(created_fresh) = ensure_shadow_repo(
                &shadow_dir_git,
                real_git_objects.is_some(),
                cold_timeout,
                max_object_bytes,
                max_walk_entries,
                &snap_cfg.exec_shadow_excludes,
            )
            .await
            else {
                continue;
            };

            any_created_fresh |= created_fresh;

            let Some(before_tree) = capture_tree_oid(
                &shadow_dir_git,
                &work_tree_git,
                real_git_objects.as_deref(),
                CaptureOpts {
                    timeout,
                    cold_timeout,
                    is_cold_hint: created_fresh,
                    compression,
                    reuse_index,
                    respect_autocrlf: repo_respect_autocrlf,
                },
            )
            .await
            else {
                continue;
            };

            repos.push(SingleRepoSession {
                work_tree_raw,
                work_tree_git,
                shadow_dir_git,
                real_git_objects,
                before_tree,
            });
        }

        if repos.is_empty() {
            return None;
        }

        if any_created_fresh
            && total_max_bytes > 0
            && SHADOW_GLOBAL_PRUNE_RUNNING
                .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
        {
            let shadow_base_git = strip_windows_verbatim_prefix(&shadow_base);
            let keep: Vec<PathBuf> = repos.iter().map(|r| r.shadow_dir_git.clone()).collect();
            tokio::task::spawn_blocking(move || {
                let _flag_guard = AtomicFlagGuard(&SHADOW_GLOBAL_PRUNE_RUNNING);
                prune_shadow_base_if_exceeds(&shadow_base_git, total_max_bytes, &keep);
            });
        }

        Some(Self {
            repos,
            timeout,
            cold_timeout,
            compression,
            reuse_index,
            respect_autocrlf,
        })
    }

    pub async fn capture_after_and_record(
        self,
        ctx: &ToolContext,
        snap_cfg: &SnapshotsConfig,
        turn: Option<&SnapshotTurn>,
    ) -> Option<ExecSnapshotOutcome> {
        let mut all_changes: Vec<(usize, GitDiffEntry)> = Vec::new();
        for (idx, repo) in self.repos.iter().enumerate() {
            let repo_respect_autocrlf = self.respect_autocrlf && repo.real_git_objects.is_some();
            let Some(after_tree) = capture_tree_oid(
                &repo.shadow_dir_git,
                &repo.work_tree_git,
                repo.real_git_objects.as_deref(),
                CaptureOpts {
                    timeout: self.timeout,
                    cold_timeout: self.cold_timeout,
                    is_cold_hint: false,
                    compression: self.compression,
                    reuse_index: self.reuse_index,
                    respect_autocrlf: repo_respect_autocrlf,
                },
            )
            .await
            else {
                continue;
            };

            if after_tree == repo.before_tree {
                continue;
            }

            let Some(diff_raw) = run_git_bytes(
                &repo.shadow_dir_git,
                None,
                None,
                repo.real_git_objects.as_deref(),
                &[
                    "diff-tree",
                    "-r",
                    "--raw",
                    "--no-renames",
                    "-z",
                    &repo.before_tree,
                    &after_tree,
                ],
                GitExecOpts {
                    timeout: self.timeout,
                    compression: self.compression,
                    respect_autocrlf: repo_respect_autocrlf,
                },
            )
            .await
            else {
                continue;
            };

            for entry in parse_diff_tree_raw_z(&diff_raw) {
                all_changes.push((idx, entry));
            }
        }

        if all_changes.is_empty() {
            return None;
        }

        let max_files = snap_cfg.exec_snapshot_max_files.max(1);
        if all_changes.len() > max_files {
            return Some(ExecSnapshotOutcome {
                recorded_count: 0,
                skipped_note: Some(format!(
                    "[snapshots: skipped ({} files changed, exceeds exec_snapshot_max_files={})]",
                    all_changes.len(),
                    max_files
                )),
            });
        }

        let mut recorded_count = 0usize;
        for (idx, entry) in all_changes {
            let repo = &self.repos[idx];
            let candidate = repo.work_tree_raw.join(&entry.rel_path);
            let canonical = ctx
                .resolve_for_write(&candidate.to_string_lossy())
                .unwrap_or(candidate);

            match entry.kind {
                GitChangeKind::Added => {
                    let Ok(after_bytes) = fs::read(&canonical) else {
                        continue;
                    };
                    if ctx
                        .snapshots
                        .record_text_change_with_turn(
                            snap_cfg,
                            "exec_command",
                            &canonical,
                            None,
                            &after_bytes,
                            None,
                            turn,
                        )
                        .is_some()
                    {
                        recorded_count += 1;
                    }
                }
                GitChangeKind::Modified => {
                    let before_bytes = read_before_blob(
                        repo,
                        &entry,
                        GitExecOpts {
                            timeout: self.timeout,
                            compression: self.compression,
                            respect_autocrlf: self.respect_autocrlf
                                && repo.real_git_objects.is_some(),
                        },
                    )
                    .await;
                    let after_res = fs::read(&canonical);
                    let (Some(before), Ok(after_bytes)) = (before_bytes, after_res) else {
                        continue;
                    };
                    if before != after_bytes
                        && ctx
                            .snapshots
                            .record_text_change_with_turn(
                                snap_cfg,
                                "exec_command",
                                &canonical,
                                Some(&before),
                                &after_bytes,
                                None,
                                turn,
                            )
                            .is_some()
                    {
                        recorded_count += 1;
                    }
                }
                GitChangeKind::Deleted => {
                    let before_opt = read_before_blob(
                        repo,
                        &entry,
                        GitExecOpts {
                            timeout: self.timeout,
                            compression: self.compression,
                            respect_autocrlf: self.respect_autocrlf
                                && repo.real_git_objects.is_some(),
                        },
                    )
                    .await;
                    let Some(before) = before_opt else {
                        continue;
                    };
                    if ctx
                        .snapshots
                        .record_delete_file_with_turn(snap_cfg, &canonical, &before, turn)
                        .is_some()
                    {
                        recorded_count += 1;
                    }
                }
            }
        }

        if recorded_count == 0 {
            return None;
        }

        Some(ExecSnapshotOutcome {
            recorded_count,
            skipped_note: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readonly_command_detection() {
        assert!(is_likely_readonly_command("git status"));
        assert!(is_likely_readonly_command("git log -n 5"));
        assert!(is_likely_readonly_command("python --version"));
        assert!(is_likely_readonly_command("dir"));
        assert!(!is_likely_readonly_command("echo hi > a.txt"));
        assert!(!is_likely_readonly_command("python fix.py"));
        assert!(!is_likely_readonly_command("git checkout -- a.txt"));
        assert!(!is_likely_readonly_command("ls && touch a.txt"));
    }

    #[test]
    fn strip_verbatim_prefix_handles_windows_paths() {
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"\\?\A:\AI\demo")),
            PathBuf::from(r"A:\AI\demo")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"\\?\UNC\srv\share\dir")),
            PathBuf::from(r"\\srv\share\dir")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new("/tmp/demo")),
            PathBuf::from("/tmp/demo")
        );
    }

    #[test]
    fn parse_diff_tree_raw_z_handles_add_modify_delete_and_unicode() {
        let z0 = "0".repeat(40);
        let z1 = "1".repeat(40);
        let z2 = "2".repeat(40);
        let z3 = "3".repeat(40);
        let z4 = "4".repeat(40);
        let raw = format!(
            ":000000 100644 {z0} {z1} A\0新建.txt\0\
             :100644 100644 {z2} {z3} M\0src/main.rs\0\
             :100644 000000 {z4} {z0} D\0old.txt\0\
             :160000 160000 {z2} {z3} M\0submod\0"
        );
        let entries = parse_diff_tree_raw_z(raw.as_bytes());
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].kind, GitChangeKind::Added);
        assert_eq!(entries[0].rel_path, "新建.txt");
        assert_eq!(entries[1].kind, GitChangeKind::Modified);
        assert_eq!(entries[1].rel_path, "src/main.rs");
        assert_eq!(entries[2].kind, GitChangeKind::Deleted);
        assert_eq!(entries[2].rel_path, "old.txt");
    }

    #[test]
    fn prune_shadow_base_clears_old_repos_and_keeps_active() {
        let id = uuid::Uuid::new_v4().simple();
        let base = std::env::temp_dir().join(format!("anima_shadow_cap_{id}"));
        let old_a = base.join("old_a");
        let old_b = base.join("old_b");
        let fresh = base.join("fresh");
        fs::create_dir_all(&old_a).unwrap();
        fs::create_dir_all(&old_b).unwrap();
        fs::create_dir_all(&fresh).unwrap();
        let old_a_file = old_a.join("data.bin");
        fs::write(&old_a_file, vec![1u8; 200]).unwrap();
        let mut ro = fs::metadata(&old_a_file).unwrap().permissions();
        ro.set_readonly(true);
        let _ = fs::set_permissions(&old_a_file, ro);
        fs::write(old_b.join("data.bin"), vec![2u8; 200]).unwrap();
        fs::write(fresh.join("data.bin"), vec![3u8; 200]).unwrap();

        // Zero cap disables pruning.
        prune_shadow_base_if_exceeds(&base, 0, std::slice::from_ref(&fresh));
        assert!(old_a.is_dir() && old_b.is_dir() && fresh.is_dir());

        // Under cap (600 <= 1000) keeps everything.
        prune_shadow_base_if_exceeds(&base, 1000, std::slice::from_ref(&fresh));
        assert!(old_a.is_dir() && old_b.is_dir() && fresh.is_dir());

        // Over cap (600 > 500) removes unlocked old repos, keeps fresh and locked old_b.
        let old_b_lock = shadow_repo_lock(&strip_windows_verbatim_prefix(&old_b));
        let _locked = old_b_lock.try_lock().unwrap();
        prune_shadow_base_if_exceeds(&base, 500, std::slice::from_ref(&fresh));
        assert!(!old_a.exists());
        assert!(old_b.is_dir());
        assert!(fresh.is_dir());

        drop(_locked);
        remove_dir_all_force(&base);
    }

    #[test]
    fn dir_size_exceeds_supports_zero_caps() {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("anima_dir_cap_{id}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.bin"), vec![1u8; 200]).unwrap();
        fs::write(dir.join("b.bin"), vec![2u8; 200]).unwrap();

        assert!(!dir_size_exceeds(&dir, 0, 0));
        assert!(!dir_size_exceeds(&dir, 0, 10));
        assert!(dir_size_exceeds(&dir, 0, 2));
        assert!(!dir_size_exceeds(&dir, 500, 0));
        assert!(dir_size_exceeds(&dir, 300, 0));

        remove_dir_all_force(&dir);
    }
}
