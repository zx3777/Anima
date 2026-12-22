use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

use crate::config::SnapshotsConfig;
use crate::util::atomic_write;

pub const DEFAULT_DIFF_MAX_CHARS: usize = 64 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SnapshotRecord {
    pub id: String,
    pub timestamp_ms: u64,
    pub tool: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_path: Option<String>,
    pub existed: bool,
    #[serde(default)]
    pub dest_existed: bool,
    pub added_lines: usize,
    pub removed_lines: usize,
    pub bytes_before: usize,
    pub bytes_after: usize,
    pub restorable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restored_from: Option<String>,
    #[serde(default)]
    pub stored_bytes: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_round: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotTurn {
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_round: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotTurnRestoreResult {
    pub turn_id: String,
    pub restored_count: usize,
    pub skipped_count: usize,
    pub restored: Vec<SnapshotRestoreResult>,
    pub errors: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotDiffResult {
    pub record: SnapshotRecord,
    pub mode: String,
    pub diff: String,
    pub truncated: bool,
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotRestoreResult {
    pub restored_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_snapshot_id: Option<String>,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_path: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotDiffMode {
    Change,
    Current,
}

impl SnapshotDiffMode {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("current") => Self::Current,
            _ => Self::Change,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Change => "change",
            Self::Current => "current",
        }
    }
}

pub fn is_binary_bytes(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|&b| b == 0)
}

pub fn is_valid_snapshot_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn is_valid_turn_id(id: &str) -> bool {
    is_valid_snapshot_id(id)
}

pub fn normalize_diff_text(input: &str) -> std::borrow::Cow<'_, str> {
    if input.contains('\r') {
        std::borrow::Cow::Owned(input.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        std::borrow::Cow::Borrowed(input)
    }
}

pub fn count_line_changes(before: &str, after: &str) -> (usize, usize) {
    let before_norm = normalize_diff_text(before);
    let after_norm = normalize_diff_text(after);
    let diff = TextDiff::from_lines(before_norm.as_ref(), after_norm.as_ref());
    let mut added = 0usize;
    let mut removed = 0usize;
    for change in diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Insert => added += 1,
            ChangeTag::Delete => removed += 1,
            ChangeTag::Equal => {}
        }
    }
    (added, removed)
}

pub fn compute_unified_diff(
    before: &str,
    after: &str,
    display_path: &str,
    max_chars: usize,
) -> (String, bool) {
    let before_norm = normalize_diff_text(before);
    let after_norm = normalize_diff_text(after);
    let diff = TextDiff::from_lines(before_norm.as_ref(), after_norm.as_ref());
    let unified = diff
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{display_path}"), &format!("b/{display_path}"))
        .to_string();

    if unified.len() <= max_chars {
        return (unified, false);
    }

    let mut cut = max_chars;
    while cut > 0 && !unified.is_char_boundary(cut) {
        cut -= 1;
    }
    let truncated = format!(
        "{}\n... [diff truncated at {} bytes]",
        &unified[..cut],
        max_chars
    );
    (truncated, true)
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn generate_snapshot_id() -> String {
    let u = Uuid::new_v4().simple().to_string();
    u[..12].to_string()
}

fn remove_file_prefer_trash(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    if trash::delete(path).is_err() {
        fs::remove_file(path)
            .with_context(|| format!("failed to remove file {}", path.display()))?;
    }
    Ok(())
}

struct SnapshotStoreInner {
    dir: PathBuf,
    records: Vec<SnapshotRecord>,
}

impl SnapshotStoreInner {
    fn index_path(&self) -> PathBuf {
        self.dir.join("index.json")
    }

    fn blobs_dir(&self) -> PathBuf {
        self.dir.join("blobs")
    }

    fn before_blob_path(&self, id: &str) -> PathBuf {
        self.blobs_dir().join(format!("{id}.before"))
    }

    fn after_blob_path(&self, id: &str) -> PathBuf {
        self.blobs_dir().join(format!("{id}.after"))
    }

    fn dest_before_blob_path(&self, id: &str) -> PathBuf {
        self.blobs_dir().join(format!("{id}.dest_before"))
    }

    fn remove_blobs(&self, id: &str) {
        let _ = fs::remove_file(self.before_blob_path(id));
        let _ = fs::remove_file(self.after_blob_path(id));
        let _ = fs::remove_file(self.dest_before_blob_path(id));
    }

    fn persist_index(&self) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        let bytes = serde_json::to_vec_pretty(&self.records)
            .context("failed to serialize snapshot index")?;
        atomic_write(&self.index_path(), &bytes).context("failed to write snapshot index")?;
        Ok(())
    }

    fn prune(&mut self, cfg: &SnapshotsConfig) {
        let max_entries = cfg.max_entries.max(1);
        let max_total_bytes = cfg.max_total_bytes;

        while self.records.len() > max_entries {
            if let Some(removed) = self.records.pop() {
                self.remove_blobs(&removed.id);
            }
        }

        if max_total_bytes > 0 {
            let mut total: usize = self.records.iter().map(|r| r.stored_bytes).sum();
            while total > max_total_bytes && self.records.len() > 1 {
                if let Some(removed) = self.records.pop() {
                    total = total.saturating_sub(removed.stored_bytes);
                    self.remove_blobs(&removed.id);
                }
            }
        }
    }

    fn insert_record(&mut self, record: SnapshotRecord, cfg: &SnapshotsConfig) -> Result<()> {
        self.records.insert(0, record);
        self.prune(cfg);
        self.persist_index()
    }
}

#[derive(Clone)]
pub struct SnapshotStore {
    inner: Arc<Mutex<SnapshotStoreInner>>,
}

impl SnapshotStore {
    pub fn new(dir: PathBuf) -> Self {
        let records = load_index(&dir);
        Self {
            inner: Arc::new(Mutex::new(SnapshotStoreInner { dir, records })),
        }
    }

    pub fn record_text_change(
        &self,
        cfg: &SnapshotsConfig,
        tool: &str,
        path: &Path,
        before: Option<&[u8]>,
        after: &[u8],
        restored_from: Option<String>,
    ) -> Option<SnapshotRecord> {
        self.record_text_change_with_turn(cfg, tool, path, before, after, restored_from, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_text_change_with_turn(
        &self,
        cfg: &SnapshotsConfig,
        tool: &str,
        path: &Path,
        before: Option<&[u8]>,
        after: &[u8],
        restored_from: Option<String>,
        turn: Option<&SnapshotTurn>,
    ) -> Option<SnapshotRecord> {
        if !cfg.enabled {
            return None;
        }

        let path_str = path.to_string_lossy().to_string();
        let existed = before.is_some();
        let bytes_before = before.map(|b| b.len()).unwrap_or(0);
        let bytes_after = after.len();

        let skip_reason = if bytes_before > cfg.max_file_bytes || bytes_after > cfg.max_file_bytes {
            Some(format!(
                "file exceeds max_file_bytes ({} bytes)",
                cfg.max_file_bytes
            ))
        } else if before.is_some_and(is_binary_bytes) || is_binary_bytes(after) {
            Some("binary file skipped".to_string())
        } else {
            None
        };

        let (added_lines, removed_lines) = if skip_reason.is_none() {
            let b_str = before
                .and_then(|b| std::str::from_utf8(b).ok())
                .unwrap_or("");
            let a_str = std::str::from_utf8(after).unwrap_or("");
            count_line_changes(b_str, a_str)
        } else {
            (0, 0)
        };

        let id = generate_snapshot_id();
        let mut stored_bytes = 0usize;
        let mut restorable = skip_reason.is_none();
        let mut final_skip = skip_reason;

        let mut guard = self.inner.lock().unwrap();
        if restorable {
            if let Err(err) = fs::create_dir_all(guard.blobs_dir()) {
                tracing::warn!("failed to create snapshot blobs dir: {err}");
                restorable = false;
                final_skip = Some(format!("snapshot storage error: {err}"));
            } else {
                let mut write_err = None;
                if let Some(b) = before {
                    if let Err(err) = atomic_write(&guard.before_blob_path(&id), b) {
                        write_err = Some(err);
                    } else {
                        stored_bytes += b.len();
                    }
                }
                if write_err.is_none() {
                    if let Err(err) = atomic_write(&guard.after_blob_path(&id), after) {
                        write_err = Some(err);
                    } else {
                        stored_bytes += after.len();
                    }
                }
                if let Some(err) = write_err {
                    guard.remove_blobs(&id);
                    tracing::warn!("failed to write snapshot blobs: {err}");
                    restorable = false;
                    stored_bytes = 0;
                    final_skip = Some(format!("snapshot write error: {err}"));
                }
            }
        }

        let record = SnapshotRecord {
            id,
            timestamp_ms: now_millis(),
            tool: tool.to_string(),
            path: path_str,
            from_path: None,
            existed,
            dest_existed: false,
            added_lines,
            removed_lines,
            bytes_before,
            bytes_after,
            restorable,
            skipped_reason: final_skip,
            restored_from,
            stored_bytes,
            turn_id: turn.map(|t| t.turn_id.clone()),
            turn_round: turn.and_then(|t| t.turn_round),
            turn_summary: None,
        };

        if let Err(err) = guard.insert_record(record.clone(), cfg) {
            tracing::warn!("failed to persist snapshot index: {err}");
            return None;
        }
        Some(record)
    }

    pub fn record_delete_file(
        &self,
        cfg: &SnapshotsConfig,
        path: &Path,
        before: &[u8],
    ) -> Option<SnapshotRecord> {
        self.record_delete_file_with_turn(cfg, path, before, None)
    }

    pub fn record_delete_file_with_turn(
        &self,
        cfg: &SnapshotsConfig,
        path: &Path,
        before: &[u8],
        turn: Option<&SnapshotTurn>,
    ) -> Option<SnapshotRecord> {
        if !cfg.enabled {
            return None;
        }

        let path_str = path.to_string_lossy().to_string();
        let bytes_before = before.len();
        let skip_reason = if bytes_before > cfg.max_file_bytes {
            Some(format!(
                "file exceeds max_file_bytes ({} bytes)",
                cfg.max_file_bytes
            ))
        } else if is_binary_bytes(before) {
            Some("binary file skipped".to_string())
        } else {
            None
        };

        let removed_lines = if skip_reason.is_none() {
            std::str::from_utf8(before)
                .map(|s| s.lines().count())
                .unwrap_or(0)
        } else {
            0
        };

        let id = generate_snapshot_id();
        let mut stored_bytes = 0usize;
        let mut restorable = skip_reason.is_none();
        let mut final_skip = skip_reason;

        let mut guard = self.inner.lock().unwrap();
        if restorable {
            if let Err(err) = fs::create_dir_all(guard.blobs_dir())
                .and_then(|_| atomic_write(&guard.before_blob_path(&id), before))
            {
                guard.remove_blobs(&id);
                tracing::warn!("failed to write delete snapshot: {err}");
                restorable = false;
                final_skip = Some(format!("snapshot write error: {err}"));
            } else {
                stored_bytes = before.len();
            }
        }

        let record = SnapshotRecord {
            id,
            timestamp_ms: now_millis(),
            tool: "delete_file".to_string(),
            path: path_str,
            from_path: None,
            existed: true,
            dest_existed: false,
            added_lines: 0,
            removed_lines,
            bytes_before,
            bytes_after: 0,
            restorable,
            skipped_reason: final_skip,
            restored_from: None,
            stored_bytes,
            turn_id: turn.map(|t| t.turn_id.clone()),
            turn_round: turn.and_then(|t| t.turn_round),
            turn_summary: None,
        };

        if let Err(err) = guard.insert_record(record.clone(), cfg) {
            tracing::warn!("failed to persist delete snapshot index: {err}");
            return None;
        }
        Some(record)
    }

    pub fn record_move_file(
        &self,
        cfg: &SnapshotsConfig,
        from_path: &Path,
        to_path: &Path,
        source_bytes: &[u8],
        dest_before: Option<&[u8]>,
    ) -> Option<SnapshotRecord> {
        self.record_move_file_with_turn(cfg, from_path, to_path, source_bytes, dest_before, None)
    }

    pub fn record_move_file_with_turn(
        &self,
        cfg: &SnapshotsConfig,
        from_path: &Path,
        to_path: &Path,
        source_bytes: &[u8],
        dest_before: Option<&[u8]>,
        turn: Option<&SnapshotTurn>,
    ) -> Option<SnapshotRecord> {
        if !cfg.enabled {
            return None;
        }

        let bytes_before = source_bytes.len();
        let dest_len = dest_before.map(|b| b.len()).unwrap_or(0);
        let skip_reason = if bytes_before > cfg.max_file_bytes || dest_len > cfg.max_file_bytes {
            Some(format!(
                "file exceeds max_file_bytes ({} bytes)",
                cfg.max_file_bytes
            ))
        } else if is_binary_bytes(source_bytes) || dest_before.is_some_and(is_binary_bytes) {
            Some("binary file skipped".to_string())
        } else {
            None
        };

        let id = generate_snapshot_id();
        let mut stored_bytes = 0usize;
        let mut restorable = skip_reason.is_none();
        let mut final_skip = skip_reason;

        let mut guard = self.inner.lock().unwrap();
        if restorable {
            let res = fs::create_dir_all(guard.blobs_dir()).and_then(|_| {
                atomic_write(&guard.before_blob_path(&id), source_bytes)?;
                stored_bytes += source_bytes.len();
                if let Some(db) = dest_before {
                    atomic_write(&guard.dest_before_blob_path(&id), db)?;
                    stored_bytes += db.len();
                }
                Ok(())
            });
            if let Err(err) = res {
                guard.remove_blobs(&id);
                tracing::warn!("failed to write move snapshot: {err}");
                restorable = false;
                stored_bytes = 0;
                final_skip = Some(format!("snapshot write error: {err}"));
            }
        }

        let record = SnapshotRecord {
            id,
            timestamp_ms: now_millis(),
            tool: "move_file".to_string(),
            path: to_path.to_string_lossy().to_string(),
            from_path: Some(from_path.to_string_lossy().to_string()),
            existed: true,
            dest_existed: dest_before.is_some(),
            added_lines: 0,
            removed_lines: 0,
            bytes_before,
            bytes_after: bytes_before,
            restorable,
            skipped_reason: final_skip,
            restored_from: None,
            stored_bytes,
            turn_id: turn.map(|t| t.turn_id.clone()),
            turn_round: turn.and_then(|t| t.turn_round),
            turn_summary: None,
        };

        if let Err(err) = guard.insert_record(record.clone(), cfg) {
            tracing::warn!("failed to persist move snapshot index: {err}");
            return None;
        }
        Some(record)
    }

    pub fn list(&self, limit: usize, path_filter: Option<&str>) -> Vec<SnapshotRecord> {
        let guard = self.inner.lock().unwrap();
        let filter_lower = path_filter
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());

        guard
            .records
            .iter()
            .filter(|r| match &filter_lower {
                Some(q) => {
                    r.path.to_ascii_lowercase().contains(q)
                        || r.from_path
                            .as_deref()
                            .is_some_and(|p| p.to_ascii_lowercase().contains(q))
                }
                None => true,
            })
            .take(limit.clamp(1, 5000))
            .cloned()
            .collect()
    }

    pub fn total_count(&self) -> usize {
        self.inner.lock().unwrap().records.len()
    }

    pub fn diff<F>(
        &self,
        id: &str,
        mode: SnapshotDiffMode,
        max_chars: usize,
        resolve_path: F,
    ) -> Result<SnapshotDiffResult>
    where
        F: Fn(&str) -> Result<PathBuf>,
    {
        if !is_valid_snapshot_id(id) {
            bail!("invalid snapshot id: {id}");
        }

        let (record, before_bytes, after_bytes, dest_before_bytes) = {
            let guard = self.inner.lock().unwrap();
            let rec = guard
                .records
                .iter()
                .find(|r| r.id == id)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("snapshot not found: {id}"))?;
            let before = fs::read(guard.before_blob_path(id)).ok();
            let after = fs::read(guard.after_blob_path(id)).ok();
            let dest_before = fs::read(guard.dest_before_blob_path(id)).ok();
            (rec, before, after, dest_before)
        };

        if !record.restorable {
            return Ok(SnapshotDiffResult {
                mode: mode.as_str().to_string(),
                diff: String::new(),
                truncated: false,
                available: false,
                note: record.skipped_reason.clone(),
                record,
            });
        }

        // Validate path is still inside the sandbox before reading current disk state
        let resolved = resolve_path(&record.path)?;

        if record.tool == "move_file" {
            let from = record.from_path.as_deref().unwrap_or("");
            if mode == SnapshotDiffMode::Change {
                let mut note = format!("Moved file: {from} -> {}", record.path);
                if record.dest_existed {
                    note.push_str(" (overwrote existing destination)");
                }
                let (diff_text, truncated) = if let (Some(db), Some(sb)) =
                    (dest_before_bytes.as_deref(), before_bytes.as_deref())
                {
                    let d_str = String::from_utf8_lossy(db);
                    let s_str = String::from_utf8_lossy(sb);
                    compute_unified_diff(&d_str, &s_str, &record.path, max_chars)
                } else {
                    (
                        format!("--- a/{from}\n+++ b/{}\n(renamed/moved)", record.path),
                        false,
                    )
                };
                return Ok(SnapshotDiffResult {
                    record,
                    mode: mode.as_str().to_string(),
                    diff: diff_text,
                    truncated,
                    available: true,
                    note: Some(note),
                });
            } else {
                let mut note = format!("Restoring will move {} back to {from}", record.path);
                if record.dest_existed {
                    note.push_str(" and restore overwritten destination");
                }
                let current_dst = fs::read(&resolved).ok();
                let before_src = before_bytes
                    .as_deref()
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .unwrap_or_default();
                let current_text = current_dst
                    .as_deref()
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .unwrap_or_default();
                let (content_diff, truncated) =
                    compute_unified_diff(&current_text, &before_src, from, max_chars);
                let diff_text = if content_diff.is_empty() {
                    format!(
                        "--- a/{}\n+++ b/{from}\n(move back, content identical)",
                        record.path
                    )
                } else {
                    content_diff
                };
                return Ok(SnapshotDiffResult {
                    record,
                    mode: mode.as_str().to_string(),
                    diff: diff_text,
                    truncated,
                    available: true,
                    note: Some(note),
                });
            }
        }

        let before_text = before_bytes
            .as_deref()
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default();

        let (lhs, rhs, note) = match mode {
            SnapshotDiffMode::Change => {
                let after_text = after_bytes
                    .as_deref()
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .unwrap_or_default();
                let n = if !record.existed {
                    Some("New file created".to_string())
                } else if record.tool == "delete_file" {
                    Some("File deleted".to_string())
                } else {
                    None
                };
                (before_text, after_text, n)
            }
            SnapshotDiffMode::Current => {
                let current_text = match fs::read(&resolved) {
                    Ok(bytes) => {
                        if is_binary_bytes(&bytes) {
                            return Ok(SnapshotDiffResult {
                                record,
                                mode: mode.as_str().to_string(),
                                diff: String::new(),
                                truncated: false,
                                available: false,
                                note: Some("Current file on disk is binary".to_string()),
                            });
                        }
                        String::from_utf8_lossy(&bytes).into_owned()
                    }
                    Err(_) => String::new(),
                };
                let n = if !record.existed {
                    Some("Restoring will remove this newly created file (to OS trash)".to_string())
                } else {
                    Some("Previewing changes if restored (current -> snapshot before)".to_string())
                };
                (current_text, before_text, n)
            }
        };

        let (diff, truncated) = compute_unified_diff(&lhs, &rhs, &record.path, max_chars);
        Ok(SnapshotDiffResult {
            record,
            mode: mode.as_str().to_string(),
            diff,
            truncated,
            available: true,
            note,
        })
    }

    pub fn restore<F>(
        &self,
        id: &str,
        cfg: &SnapshotsConfig,
        resolve_write: F,
    ) -> Result<SnapshotRestoreResult>
    where
        F: Fn(&str) -> Result<PathBuf>,
    {
        if !is_valid_snapshot_id(id) {
            bail!("invalid snapshot id: {id}");
        }

        let (record, before_bytes, dest_before_bytes) = {
            let guard = self.inner.lock().unwrap();
            let rec = guard
                .records
                .iter()
                .find(|r| r.id == id)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("snapshot not found: {id}"))?;
            if !rec.restorable {
                bail!(
                    "snapshot {id} cannot be restored: {}",
                    rec.skipped_reason
                        .as_deref()
                        .unwrap_or("no content captured")
                );
            }
            let before = if rec.existed {
                Some(
                    fs::read(guard.before_blob_path(id))
                        .with_context(|| format!("missing snapshot blob for {id}"))?,
                )
            } else {
                None
            };
            let dest_before = if rec.dest_existed {
                Some(
                    fs::read(guard.dest_before_blob_path(id))
                        .with_context(|| format!("missing destination snapshot blob for {id}"))?,
                )
            } else {
                None
            };
            (rec, before, dest_before)
        };

        if record.tool == "move_file" {
            let from_raw = record
                .from_path
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("move snapshot {id} missing from_path"))?;
            let src = resolve_write(from_raw)?;
            let dst = resolve_write(&record.path)?;
            let src_bytes = before_bytes
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("missing source content for move snapshot {id}"))?;

            // Capture safety backup of current destination (and any existing source) before restoring
            let current_dst = fs::read(&dst).ok();
            let current_src = fs::read(&src).ok();
            if let Some(cur_s) = current_src.as_deref() {
                let _ = self.record_text_change(
                    cfg,
                    "restore_snapshot",
                    &src,
                    Some(cur_s),
                    src_bytes,
                    Some(id.to_string()),
                );
            }
            let backup_id = if let Some(cur) = current_dst.as_deref() {
                self.record_text_change(
                    cfg,
                    "restore_snapshot",
                    &dst,
                    Some(cur),
                    dest_before_bytes.as_deref().unwrap_or(&[]),
                    Some(id.to_string()),
                )
                .map(|r| r.id)
            } else {
                None
            };

            atomic_write(&src, src_bytes)
                .with_context(|| format!("failed to restore source {}", src.display()))?;
            if let Some(db) = dest_before_bytes.as_deref() {
                atomic_write(&dst, db)
                    .with_context(|| format!("failed to restore destination {}", dst.display()))?;
            } else if dst.exists() {
                remove_file_prefer_trash(&dst)?;
            }

            return Ok(SnapshotRestoreResult {
                restored_id: id.to_string(),
                backup_snapshot_id: backup_id,
                path: dst.to_string_lossy().to_string(),
                from_path: Some(src.to_string_lossy().to_string()),
                message: format!(
                    "Restored move snapshot {id}: {} restored to {}",
                    dst.display(),
                    src.display()
                ),
            });
        }

        let target = resolve_write(&record.path)?;
        let current_bytes = fs::read(&target).ok();

        if record.existed {
            let before = before_bytes
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("missing snapshot content for {id}"))?;
            let backup_id = self
                .record_text_change(
                    cfg,
                    "restore_snapshot",
                    &target,
                    current_bytes.as_deref(),
                    before,
                    Some(id.to_string()),
                )
                .map(|r| r.id);

            atomic_write(&target, before)
                .with_context(|| format!("failed to restore {}", target.display()))?;

            Ok(SnapshotRestoreResult {
                restored_id: id.to_string(),
                backup_snapshot_id: backup_id,
                path: target.to_string_lossy().to_string(),
                from_path: None,
                message: format!(
                    "Restored {} to state before snapshot {id} ({} bytes)",
                    target.display(),
                    before.len()
                ),
            })
        } else {
            let backup_id = if let Some(cur) = current_bytes.as_deref() {
                self.record_text_change(
                    cfg,
                    "restore_snapshot",
                    &target,
                    Some(cur),
                    &[],
                    Some(id.to_string()),
                )
                .map(|r| r.id)
            } else {
                None
            };

            remove_file_prefer_trash(&target)?;

            Ok(SnapshotRestoreResult {
                restored_id: id.to_string(),
                backup_snapshot_id: backup_id,
                path: target.to_string_lossy().to_string(),
                from_path: None,
                message: format!(
                    "Reverted newly created file {} (snapshot {id})",
                    target.display()
                ),
            })
        }
    }

    pub fn set_turn_summary(&self, turn_id: &str, summary: &str) -> Result<usize> {
        if !is_valid_turn_id(turn_id) {
            bail!("invalid turn id: {turn_id}");
        }
        let clean: String = summary.trim().chars().take(240).collect();
        if clean.is_empty() {
            return Ok(0);
        }
        let mut guard = self.inner.lock().unwrap();
        let mut updated = 0usize;
        for rec in &mut guard.records {
            if rec.turn_id.as_deref() == Some(turn_id) {
                rec.turn_summary = Some(clean.clone());
                updated += 1;
            }
        }
        if updated > 0 {
            guard.persist_index()?;
        }
        Ok(updated)
    }

    pub fn restore_turn<F>(
        &self,
        turn_id: &str,
        cfg: &SnapshotsConfig,
        resolve_path: F,
    ) -> Result<SnapshotTurnRestoreResult>
    where
        F: Fn(&str) -> Result<PathBuf>,
    {
        if !is_valid_turn_id(turn_id) {
            bail!("invalid turn id: {turn_id}");
        }

        let matching: Vec<SnapshotRecord> = {
            let guard = self.inner.lock().unwrap();
            guard
                .records
                .iter()
                .filter(|r| r.turn_id.as_deref() == Some(turn_id))
                .cloned()
                .collect()
        };

        if matching.is_empty() {
            bail!("no snapshots found for turn: {turn_id}");
        }

        let skipped_count = matching.iter().filter(|r| !r.restorable).count();
        let restorable: Vec<SnapshotRecord> =
            matching.into_iter().filter(|r| r.restorable).collect();

        if restorable.is_empty() {
            bail!("turn {turn_id} has no restorable snapshots");
        }

        let has_move = restorable.iter().any(|r| r.tool == "move_file");
        let target_ids: Vec<String> = if has_move {
            restorable.into_iter().map(|r| r.id).collect()
        } else {
            let mut seen = std::collections::HashSet::new();
            let mut ids = Vec::new();
            for rec in restorable.into_iter().rev() {
                if seen.insert(rec.path.clone()) {
                    ids.push(rec.id);
                }
            }
            ids
        };

        let mut restored = Vec::new();
        let mut errors = Vec::new();
        for id in target_ids {
            match self.restore(&id, cfg, &resolve_path) {
                Ok(res) => restored.push(res),
                Err(err) => errors.push(format!("{id}: {err}")),
            }
        }

        let restored_count = restored.len();
        let message = if errors.is_empty() {
            format!("Restored {restored_count} file(s) from turn {turn_id}")
        } else {
            format!(
                "Restored {restored_count} file(s) from turn {turn_id} ({} failed)",
                errors.len()
            )
        };

        Ok(SnapshotTurnRestoreResult {
            turn_id: turn_id.to_string(),
            restored_count,
            skipped_count,
            restored,
            errors,
            message,
        })
    }

    pub fn clear(&self) -> Result<usize> {
        let mut guard = self.inner.lock().unwrap();
        let count = guard.records.len();
        let ids: Vec<String> = guard.records.iter().map(|r| r.id.clone()).collect();
        for id in ids {
            guard.remove_blobs(&id);
        }
        guard.records.clear();
        guard.persist_index()?;
        Ok(count)
    }
}

fn load_index(dir: &Path) -> Vec<SnapshotRecord> {
    let idx_path = dir.join("index.json");
    let Ok(raw) = fs::read_to_string(&idx_path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<SnapshotRecord>>(&raw).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn record_diff_and_restore_cycle_with_undo_backup() {
        let home = tempdir().unwrap();
        let work = tempdir().unwrap();
        let store = SnapshotStore::new(home.path().join("snapshots"));
        let cfg = SnapshotsConfig::default();

        let file = work.path().join("hello.rs");
        fs::write(&file, "fn main() {\n    println!(\"v1\");\n}\n").unwrap();

        let before = fs::read(&file).unwrap();
        let updated = b"fn main() {\n    println!(\"v2\");\n}\n";
        fs::write(&file, updated).unwrap();

        let rec = store
            .record_text_change(&cfg, "edit_file", &file, Some(&before), updated, None)
            .unwrap();
        assert!(rec.restorable);
        assert_eq!(rec.added_lines, 1);
        assert_eq!(rec.removed_lines, 1);

        let diff_res = store
            .diff(
                &rec.id,
                SnapshotDiffMode::Change,
                DEFAULT_DIFF_MAX_CHARS,
                |p| Ok(PathBuf::from(p)),
            )
            .unwrap();
        assert!(diff_res.available);
        assert!(diff_res.diff.contains("-    println!(\"v1\");"));
        assert!(diff_res.diff.contains("+    println!(\"v2\");"));

        let restored = store
            .restore(&rec.id, &cfg, |p| Ok(PathBuf::from(p)))
            .unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "fn main() {\n    println!(\"v1\");\n}\n"
        );
        let backup_id = restored.backup_snapshot_id.unwrap();

        // Undo the restore itself using the auto-captured backup snapshot
        store
            .restore(&backup_id, &cfg, |p| Ok(PathBuf::from(p)))
            .unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "fn main() {\n    println!(\"v2\");\n}\n"
        );
    }

    #[test]
    fn restore_newly_created_file_removes_it() {
        let home = tempdir().unwrap();
        let work = tempdir().unwrap();
        let store = SnapshotStore::new(home.path().join("snapshots"));
        let cfg = SnapshotsConfig::default();

        let file = work.path().join("new.txt");
        let content = b"fresh content\n";
        fs::write(&file, content).unwrap();

        let rec = store
            .record_text_change(&cfg, "write_file", &file, None, content, None)
            .unwrap();
        assert!(!rec.existed);
        assert!(rec.restorable);

        store
            .restore(&rec.id, &cfg, |p| Ok(PathBuf::from(p)))
            .unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn restore_move_file_reverts_source_and_overwritten_dest() {
        let home = tempdir().unwrap();
        let work = tempdir().unwrap();
        let store = SnapshotStore::new(home.path().join("snapshots"));
        let cfg = SnapshotsConfig::default();

        let src = work.path().join("a.txt");
        let dst = work.path().join("b.txt");
        fs::write(&src, "from A").unwrap();
        fs::write(&dst, "old B").unwrap();

        let src_bytes = fs::read(&src).unwrap();
        let dst_bytes = fs::read(&dst).unwrap();
        fs::rename(&src, &dst).unwrap();

        let rec = store
            .record_move_file(&cfg, &src, &dst, &src_bytes, Some(&dst_bytes))
            .unwrap();
        assert!(rec.restorable);
        assert!(rec.dest_existed);

        store
            .restore(&rec.id, &cfg, |p| Ok(PathBuf::from(p)))
            .unwrap();
        assert_eq!(fs::read_to_string(&src).unwrap(), "from A");
        assert_eq!(fs::read_to_string(&dst).unwrap(), "old B");
    }

    #[test]
    fn prunes_old_entries_and_skips_oversized_or_binary() {
        let home = tempdir().unwrap();
        let work = tempdir().unwrap();
        let store = SnapshotStore::new(home.path().join("snapshots"));
        let cfg = SnapshotsConfig {
            enabled: true,
            max_entries: 2,
            max_total_bytes: 1024 * 1024,
            max_file_bytes: 16,
            ..SnapshotsConfig::default()
        };

        let file = work.path().join("small.txt");
        let r1 = store
            .record_text_change(&cfg, "write_file", &file, None, b"1", None)
            .unwrap();
        let r2 = store
            .record_text_change(&cfg, "write_file", &file, Some(b"1"), b"2", None)
            .unwrap();
        let r3 = store
            .record_text_change(&cfg, "write_file", &file, Some(b"2"), b"3", None)
            .unwrap();

        let list = store.list(10, None);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, r3.id);
        assert_eq!(list[1].id, r2.id);
        assert!(!home
            .path()
            .join("snapshots/blobs")
            .join(format!("{}.after", r1.id))
            .exists());

        let big = store
            .record_text_change(
                &cfg,
                "write_file",
                &file,
                None,
                b"01234567890123456789",
                None,
            )
            .unwrap();
        assert!(!big.restorable);
        assert!(big.skipped_reason.is_some());

        let bin = store
            .record_text_change(&cfg, "write_file", &file, None, b"abc\0def", None)
            .unwrap();
        assert!(!bin.restorable);
    }

    #[test]
    fn rejects_invalid_snapshot_id_and_sandbox_escape() {
        let home = tempdir().unwrap();
        let store = SnapshotStore::new(home.path().join("snapshots"));
        let cfg = SnapshotsConfig::default();

        assert!(store
            .diff("../etc/passwd", SnapshotDiffMode::Change, 1024, |p| {
                Ok(PathBuf::from(p))
            })
            .is_err());

        let file = home.path().join("x.txt");
        let rec = store
            .record_text_change(&cfg, "write_file", &file, None, b"hi", None)
            .unwrap();
        let denied = store.restore(&rec.id, &cfg, |_| bail!("outside allowed_roots"));
        assert!(denied.is_err());
    }

    #[test]
    fn restore_turn_reverts_multiple_edits_to_pre_turn_state() {
        let dir = tempdir().unwrap();
        let store = SnapshotStore::new(dir.path().join("snaps"));
        let cfg = SnapshotsConfig::default();
        let turn = SnapshotTurn {
            turn_id: "t_round_1".to_string(),
            turn_round: Some(1),
        };

        let f1 = dir.path().join("a.txt");
        let f2 = dir.path().join("b.txt");
        fs::write(&f1, b"v2").unwrap();
        fs::write(&f2, b"created").unwrap();

        store
            .record_text_change_with_turn(
                &cfg,
                "edit_file",
                &f1,
                Some(b"v0"),
                b"v1",
                None,
                Some(&turn),
            )
            .unwrap();
        store
            .record_text_change_with_turn(
                &cfg,
                "edit_file",
                &f1,
                Some(b"v1"),
                b"v2",
                None,
                Some(&turn),
            )
            .unwrap();
        store
            .record_text_change_with_turn(
                &cfg,
                "write_file",
                &f2,
                None,
                b"created",
                None,
                Some(&turn),
            )
            .unwrap();

        let res = store
            .restore_turn("t_round_1", &cfg, |p| Ok(PathBuf::from(p)))
            .unwrap();
        assert_eq!(res.restored_count, 2);
        assert!(res.errors.is_empty());
        assert_eq!(fs::read(&f1).unwrap(), b"v0");
        assert!(!f2.exists());

        let updated = store
            .set_turn_summary("t_round_1", "已重构登录模块并补齐单元测试")
            .unwrap();
        assert_eq!(updated, 3);
        let listed = store.list(10, None);
        let tagged = listed
            .iter()
            .find(|r| r.turn_id.as_deref() == Some("t_round_1"))
            .unwrap();
        assert_eq!(
            tagged.turn_summary.as_deref(),
            Some("已重构登录模块并补齐单元测试")
        );
    }

    #[test]
    fn diff_and_counts_ignore_crlf_only_changes() {
        let before = "a\r\nb\r\nc\r\n";
        let after = "a\nb\nc\n";
        assert_eq!(count_line_changes(before, after), (0, 0));
        let (diff, truncated) = compute_unified_diff(before, after, "test.txt", 4096);
        assert!(!truncated);
        assert!(diff.is_empty());

        let after_real = "a\nb_mod\nc\n";
        assert_eq!(count_line_changes(before, after_real), (1, 1));
    }
}
