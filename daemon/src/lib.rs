pub mod audit;
pub mod config;
pub mod git_snapshot;
pub mod grants;
pub mod mcp;
pub mod process;
pub mod registry;
pub mod sandbox;
pub mod service;
pub mod snapshots;
pub mod tools;
pub mod upstream;
pub mod util;

use anyhow::Result;
use std::path::Path;
use std::sync::{Arc, RwLock};
use tokio::task::JoinHandle;

use audit::AuditLogger;
use config::{logs_dir_path, snapshots_dir_path, tools_dir_path, AnimaConfig};
use grants::GrantManager;
use mcp::{build_router, GatewayState, McpDispatcher};
use registry::{spawn_tools_watcher, ToolRegistry};
use sandbox::{CommandGuard, PathSandbox};
use snapshots::SnapshotStore;
use tools::{builtin_definitions_for, ToolContext};
use upstream::UpstreamManager;

pub struct DaemonRuntime {
    pub config: Arc<RwLock<AnimaConfig>>,
    pub registry: ToolRegistry,
    pub state: GatewayState,
    pub router: axum::Router,
    pub watcher_handle: JoinHandle<()>,
    pub upstream_manager: Arc<UpstreamManager>,
    pub ctx: ToolContext,
}

pub fn build_runtime(home: &Path, config: AnimaConfig, watch_tools: bool) -> Result<DaemonRuntime> {
    let tools_dir = tools_dir_path(home);
    let logs_dir = logs_dir_path(home);
    let snapshots_dir = snapshots_dir_path(home);
    std::fs::create_dir_all(&tools_dir)?;
    std::fs::create_dir_all(&logs_dir)?;
    std::fs::create_dir_all(&snapshots_dir)?;

    let sandbox = Arc::new(RwLock::new(PathSandbox::with_read_only_roots(
        &config.security.allowed_roots,
        &config.security.read_only_roots,
    )?));
    let command_guard = Arc::new(CommandGuard::new(
        &config.security.blocked_command_patterns,
    )?);
    let registry = ToolRegistry::new(builtin_definitions_for(&config.exec));
    let upstream_manager = Arc::new(UpstreamManager::new());
    let grants = GrantManager::new();
    let audit = AuditLogger::new(&logs_dir);
    let snapshots = SnapshotStore::new(snapshots_dir);

    let summary = registry.reload_from_dir(&tools_dir, &config.forge.allowed_runtimes);
    if !summary.errors.is_empty() {
        for err in &summary.errors {
            tracing::warn!("tool load warning: {err}");
        }
    }

    let watcher_handle = if watch_tools {
        spawn_tools_watcher(
            tools_dir.clone(),
            config.forge.allowed_runtimes.clone(),
            registry.clone(),
        )?
    } else {
        tokio::spawn(async {})
    };

    let config_arc = Arc::new(RwLock::new(config));

    let ctx = ToolContext {
        home_dir: home.to_path_buf(),
        config: config_arc.clone(),
        sandbox,
        command_guard,
        registry: registry.clone(),
        tools_dir,
        upstream_manager: upstream_manager.clone(),
        grants,
        audit,
        snapshots,
        current_turn: None,
    };

    let dispatcher = McpDispatcher::new(ctx.clone());
    let state = GatewayState::new(
        config_arc.clone(),
        dispatcher,
        registry.clone(),
        ctx.clone(),
    );
    let router = build_router(state.clone());

    Ok(DaemonRuntime {
        config: config_arc,
        registry,
        state,
        router,
        watcher_handle,
        upstream_manager,
        ctx,
    })
}
