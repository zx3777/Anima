use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::registry::ToolDefinition;
use crate::snapshots::{SnapshotDiffMode, DEFAULT_DIFF_MAX_CHARS};
use crate::tools::{ToolContext, ToolOutput};

pub fn definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "list_snapshots".to_string(),
            description: "List recent automatic file snapshots captured before write_file, edit_file, move_file, delete_file, or restore_snapshot.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Optional case-insensitive path substring filter." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "description": "Maximum snapshots to return (default 20)." }
                },
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "diff_snapshot".to_string(),
            description: "Show a unified diff for a snapshot: 'change' (before -> after of that operation, default) or 'current' (current file on disk -> before snapshot).".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Snapshot ID from list_snapshots or a file edit result." },
                    "mode": { "type": "string", "enum": ["change", "current"], "description": "Diff perspective (default 'change')." }
                },
                "required": ["id"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "restore_snapshot".to_string(),
            description: "Restore a file back to its state before the given snapshot. Automatically captures a safety backup snapshot of the current file before restoring.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Snapshot ID to restore." }
                },
                "required": ["id"],
                "additionalProperties": false
            }),
        },
    ]
}

#[derive(Deserialize)]
struct ListSnapshotsArgs {
    path: Option<String>,
    limit: Option<usize>,
}

pub async fn list_snapshots(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: ListSnapshotsArgs =
        serde_json::from_value(args).context("invalid list_snapshots arguments")?;
    let limit = params.limit.unwrap_or(20).clamp(1, 200);
    let items = ctx.snapshots.list(limit, params.path.as_deref());

    if items.is_empty() {
        return Ok(ToolOutput::ok("No snapshots recorded yet."));
    }

    let mut out = format!("[snapshots: {} shown]\n", items.len());
    for item in items {
        let status = if !item.restorable {
            format!(
                "skipped: {}",
                item.skipped_reason.as_deref().unwrap_or("unavailable")
            )
        } else if !item.existed {
            format!("created +{}", item.added_lines)
        } else if item.tool == "move_file" {
            format!("from {}", item.from_path.as_deref().unwrap_or("?"))
        } else {
            format!("+{} -{}", item.added_lines, item.removed_lines)
        };
        out.push_str(&format!(
            "  {}  {:<16}  {}  ({})\n",
            item.id, item.tool, item.path, status
        ));
    }
    Ok(ToolOutput::ok(out))
}

#[derive(Deserialize)]
struct DiffSnapshotArgs {
    id: String,
    mode: Option<String>,
}

pub async fn diff_snapshot(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: DiffSnapshotArgs =
        serde_json::from_value(args).context("invalid diff_snapshot arguments")?;
    let mode = SnapshotDiffMode::parse(params.mode.as_deref());
    let max_chars = ctx
        .config_snapshot()
        .exec
        .max_output_bytes
        .min(DEFAULT_DIFF_MAX_CHARS);

    let res = match ctx
        .snapshots
        .diff(&params.id, mode, max_chars, |p| ctx.resolve_for_write(p))
    {
        Ok(r) => r,
        Err(err) => return Ok(ToolOutput::err(err.to_string())),
    };

    if !res.available {
        return Ok(ToolOutput::ok(format!(
            "[snapshot {} | diff unavailable: {}]",
            res.record.id,
            res.note.as_deref().unwrap_or("no content captured")
        )));
    }

    let body = if res.diff.is_empty() {
        "(no differences)".to_string()
    } else {
        res.diff
    };
    let note_part = res.note.map(|n| format!(" | {n}")).unwrap_or_default();

    Ok(ToolOutput::ok(format!(
        "[snapshot {} | {} | mode: {}{}]\n{}",
        res.record.id, res.record.path, res.mode, note_part, body
    )))
}

#[derive(Deserialize)]
struct RestoreSnapshotArgs {
    id: String,
}

pub async fn restore_snapshot(ctx: &ToolContext, args: Value) -> Result<ToolOutput> {
    let params: RestoreSnapshotArgs =
        serde_json::from_value(args).context("invalid restore_snapshot arguments")?;
    let cfg = ctx.config_snapshot().snapshots;

    match ctx
        .snapshots
        .restore(&params.id, &cfg, |p| ctx.resolve_for_write(p))
    {
        Ok(res) => {
            let backup_note = res
                .backup_snapshot_id
                .map(|bid| format!(" (undo backup snapshot: {bid})"))
                .unwrap_or_default();
            Ok(ToolOutput::ok(format!("{}{}", res.message, backup_note)))
        }
        Err(err) => Ok(ToolOutput::err(err.to_string())),
    }
}
