pub mod capability;
pub mod discovery;
pub mod exec;
pub mod forge;
pub mod fs;
pub mod search;
pub mod session;
pub mod snapshots;

use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Instant;

use crate::audit::AuditLogger;
use crate::config::{AnimaConfig, ExecConfig};
use crate::grants::GrantManager;
use crate::registry::{ToolDefinition, ToolLookup, ToolRegistry};
use crate::sandbox::{CommandGuard, PathSandbox};
use crate::snapshots::{SnapshotStore, SnapshotTurn};
use crate::upstream::UpstreamManager;

#[derive(Debug, Clone)]
pub struct ToolOutput {
    pub text: String,
    pub is_error: bool,
}

impl ToolOutput {
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
        }
    }

    pub fn err(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
        }
    }
}

#[derive(Clone)]
pub struct ToolContext {
    pub home_dir: PathBuf,
    pub config: Arc<RwLock<AnimaConfig>>,
    pub sandbox: Arc<RwLock<PathSandbox>>,
    pub command_guard: Arc<CommandGuard>,
    pub registry: ToolRegistry,
    pub tools_dir: PathBuf,
    pub upstream_manager: Arc<UpstreamManager>,
    pub grants: GrantManager,
    pub audit: AuditLogger,
    pub snapshots: SnapshotStore,
    pub current_turn: Option<SnapshotTurn>,
}

impl ToolContext {
    pub fn resolve_for_read(&self, raw: &str) -> anyhow::Result<PathBuf> {
        let guard = self.sandbox.read().unwrap();
        guard.resolve_for_read(raw)
    }

    pub fn resolve_existing(&self, raw: &str) -> anyhow::Result<PathBuf> {
        let guard = self.sandbox.read().unwrap();
        guard.resolve_existing(raw)
    }

    pub fn resolve_for_write(&self, raw: &str) -> anyhow::Result<PathBuf> {
        let guard = self.sandbox.read().unwrap();
        guard.resolve_for_write(raw)
    }

    pub fn primary_root(&self) -> anyhow::Result<PathBuf> {
        let guard = self.sandbox.read().unwrap();
        Ok(guard.primary_root()?.to_path_buf())
    }

    pub fn is_root_dir(&self, canonical: &std::path::Path) -> bool {
        let guard = self.sandbox.read().unwrap();
        guard.is_root_dir(canonical)
    }

    pub fn is_within_roots(&self, canonical: &std::path::Path) -> bool {
        let guard = self.sandbox.read().unwrap();
        guard.roots().iter().any(|r| canonical.starts_with(r))
    }

    pub fn is_within_readable_roots(&self, canonical: &std::path::Path) -> bool {
        let guard = self.sandbox.read().unwrap();
        guard.roots().iter().any(|r| canonical.starts_with(r))
            || guard
                .read_only_roots()
                .iter()
                .any(|r| canonical.starts_with(r))
    }

    pub fn roots_snapshot(&self) -> Vec<PathBuf> {
        let guard = self.sandbox.read().unwrap();
        guard.roots().to_vec()
    }

    pub fn readable_roots_snapshot(&self) -> Vec<PathBuf> {
        let guard = self.sandbox.read().unwrap();
        let mut out = guard.roots().to_vec();
        out.extend_from_slice(guard.read_only_roots());
        out
    }

    pub fn config_snapshot(&self) -> AnimaConfig {
        self.config.read().unwrap().clone()
    }

    pub fn with_turn(&self, turn: Option<SnapshotTurn>) -> Self {
        let mut cloned = self.clone();
        cloned.current_turn = turn;
        cloned
    }
}

pub fn builtin_definitions() -> Vec<ToolDefinition> {
    builtin_definitions_for(&ExecConfig::default())
}

pub fn builtin_definitions_for(exec_cfg: &ExecConfig) -> Vec<ToolDefinition> {
    let mut defs = Vec::new();
    defs.extend(fs::definitions());
    defs.extend(search::definitions());
    defs.extend(exec::definitions_for(exec_cfg));
    defs.extend(forge::definitions());
    defs.extend(capability::definitions());
    defs.extend(snapshots::definitions());
    defs.extend(discovery::definitions());
    defs.extend(session::definitions());
    defs
}

pub async fn dispatch_tool_call(
    ctx: &ToolContext,
    name: &str,
    arguments: Value,
) -> anyhow::Result<ToolOutput> {
    let started = Instant::now();
    let lookup = ctx
        .registry
        .lookup(name)
        .ok_or_else(|| anyhow::anyhow!("unknown tool: {name}"))?;

    let origin = match &lookup {
        ToolLookup::Builtin(_) => "builtin",
        ToolLookup::Dynamic(_) => "forged",
        ToolLookup::Upstream(_) => "upstream",
    }
    .to_string();

    let res = match lookup {
        ToolLookup::Builtin(_) => match name {
            "read_file" => fs::read_file(ctx, arguments).await,
            "read_files" => fs::read_files(ctx, arguments).await,
            "write_file" => fs::write_file(ctx, arguments).await,
            "edit_file" => fs::edit_file(ctx, arguments).await,
            "batch_edit" => fs::batch_edit(ctx, arguments).await,
            "list_dir" => fs::list_dir(ctx, arguments).await,
            "move_file" => fs::move_file(ctx, arguments).await,
            "delete_file" => fs::delete_file(ctx, arguments).await,
            "search_code" => search::search_code(ctx, arguments).await,
            "find_files" => search::find_files(ctx, arguments).await,
            "exec_command" => exec::exec_command(ctx, arguments).await,
            "forge_tool" => forge::forge_tool(ctx, arguments).await,
            "unforge_tool" => forge::unforge_tool(ctx, arguments).await,
            "list_forged_tools" => forge::list_forged_tools(ctx, arguments).await,
            "propose_capability" => capability::propose_capability(ctx, arguments).await,
            "list_snapshots" => snapshots::list_snapshots(ctx, arguments).await,
            "diff_snapshot" => snapshots::diff_snapshot(ctx, arguments).await,
            "restore_snapshot" => snapshots::restore_snapshot(ctx, arguments).await,
            "search_tools" => discovery::search_tools(ctx, arguments).await,
            "save_session" => session::save_session(ctx, arguments).await,
            "load_session" => session::load_session(ctx, arguments).await,
            _ => anyhow::bail!("unhandled built-in tool: {name}"),
        },
        ToolLookup::Dynamic(tool) => forge::execute_dynamic_tool(ctx, &tool, arguments).await,
        ToolLookup::Upstream(u) => {
            ctx.upstream_manager
                .call_tool(&u.upstream_name, &u.original_name, arguments)
                .await
        }
    };

    let duration_ms = started.elapsed().as_millis() as u64;
    match &res {
        Ok(out) => ctx.audit.record(
            "tool_call",
            name,
            Some(origin),
            Some(duration_ms),
            Some(out.is_error),
            if out.is_error {
                Some(out.text.chars().take(180).collect())
            } else {
                None
            },
        ),
        Err(err) => ctx.audit.record(
            "tool_call",
            name,
            Some(origin),
            Some(duration_ms),
            Some(true),
            Some(err.to_string().chars().take(180).collect()),
        ),
    }

    res
}
