use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::future::IntoFuture;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use anima::audit::AuditLogger;
use anima::build_runtime;
use anima::config::{
    config_file_path, init_home, load_or_init, logs_dir_path, resolve_home, tools_dir_path,
};
use anima::process;
use anima::registry::ToolRegistry;
use anima::sandbox::PathSandbox;
use anima::service::{install_service, status_service, uninstall_service};
use anima::tools::builtin_definitions_for;

const LONG_ABOUT: &str = "\
Anima is a local-first Model Context Protocol (MCP) daemon. It opens your
workspace to web-based AI chats over a loopback gateway, aggregates external
stdio MCP servers behind that same gateway, and lets new tools be forged and
hot-loaded mid-conversation without a restart.

The daemon is one half of the system. The other half is the Anima Bridge
browser extension, which inserts the tool instructions into the chat page,
executes the calls the model emits, and feeds results back to it.

WHAT IT SERVES
  Built-in (18)  atomic filesystem edits with unified diffs, .gitignore-aware
                 code and file search, a bounded command runner, the tool
                 forge, and the chat-driven capability request
  Forged         your own scripts under <home>/tools/*.toml, reloaded about
                 150ms after they change on disk
  Upstream       any stdio MCP server listed under [[upstreams]], namespaced
                 as <name>.<tool> and merged into the same catalogue

HOW IT STAYS SAFE
  Binds 127.0.0.1 only, so nothing on the LAN can reach it. Requests must
  carry an allowed Origin, and an optional server.auth_token is enforced on
  every endpoint. All file and command work is confined to the canonicalised
  security.allowed_roots, with symlink escapes rejected. Deletes go to the OS
  trash unless permanent=true AND security.allow_permanent_delete are both
  set, and an allowed root itself can never be deleted. Capability requests
  raised from chat stay inert until a human approves them. Every tool call
  and grant transition is appended to <home>/logs/audit.jsonl.";

const AFTER_LONG_HELP: &str = "\
ENDPOINTS (default http://127.0.0.1:3006)
  GET  /health                     status, uptime, and tool counts
  GET  /ws                         WebSocket JSON-RPC 2.0, subprotocol mcp-v1
  GET  /sse  +  POST /message      SSE transport with async 202 dispatch
  GET  /api/tools                  full catalogue (?include_code=true)
  POST /api/route-tools            BM25 Top-K intent routing
  GET  /api/grants                 pending capability requests
  POST /api/grants/{id}/approve    approve one, activating it live
  POST /api/grants/{id}/deny       reject one
  GET  /api/audit                  recent audit entries (?limit=N)
  GET  /api/config                 effective configuration

FILES
  <home>/config.toml               configuration, written by `anima init`
  <home>/tools/                    forged manifests (.toml) and scripts
  <home>/logs/audit.jsonl          append-only audit log
  <home>/anima.pid                 pid and bind address of the running daemon

ENVIRONMENT
  ANIMA_HOME                       overrides the default ~/.anima
  RUST_LOG                         tracing filter, e.g. RUST_LOG=debug

FIRST RUN
  anima init --root ~/Projects/my-repo    create config and tools directory
  anima doctor                            verify roots, runtimes, upstreams
  anima start                             serve on 127.0.0.1:3006

RUNNING DAEMON
  anima status                            what is running, and what it serves
  anima restart                           stop it and start again
  anima stop                              stop it and free the port
  anima logs                              recent tool calls and grants

`status` exits 0 when a daemon is running and 1 when none is, so it can gate
a shell script. For a daemon that starts at login, see `anima service --help`.

Then load the Anima Bridge extension, open a supported chat, and press
Insert Tools. Run `anima <command> --help` for per-command detail.";

#[derive(Parser)]
#[command(
    name = "anima",
    version,
    about = "Anima — local-first Rust MCP daemon: local hands for web AI, upstream MCP multiplexing, BM25 routing, and hot-reloaded self-forging tools",
    long_about = LONG_ABOUT,
    after_long_help = AFTER_LONG_HELP
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Serve the HTTP, WebSocket, and SSE gateway in the foreground
    #[command(
        long_about = "\
Serve the gateway in the foreground until interrupted.

Binds 127.0.0.1 on the configured port and exposes the WebSocket, SSE, and
HTTP sidecar endpoints together. On start it loads every forged tool under
<home>/tools/, connects each enabled [[upstreams]] entry, and begins watching
the tools directory so edits land within about 150ms without a restart.

Overrides given here apply to this run only; config.toml is not rewritten.
Use `anima service install` instead to run it in the background at login.",
        after_help = "\
EXAMPLES
  anima start
  anima start --port 3007 --root ~/Projects/sandbox
  RUST_LOG=debug anima start"
    )]
    Start {
        /// Anima home directory, overriding $ANIMA_HOME and the ~/.anima default
        #[arg(long, value_name = "DIR")]
        home: Option<PathBuf>,
        /// Listening port, overriding server.port from config.toml (default 3006)
        #[arg(long, value_name = "PORT")]
        port: Option<u16>,
        /// Workspace root the tools may touch; repeat for several. Replaces
        /// security.allowed_roots for this run
        #[arg(long = "root", value_name = "DIR")]
        roots: Vec<PathBuf>,
    },

    /// Create the Anima home directory, config.toml, and tools directory
    #[command(
        long_about = "\
Create <home>/config.toml and <home>/tools/ with safe defaults.

The roots you pass become security.allowed_roots: the only directories the
filesystem tools may read or write, and the only working directories the
command runner will accept. With no --root the current directory is used,
so run this from the project you mean to expose, or name it explicitly.

Existing configuration is kept as-is unless --force is given.",
        after_help = "\
EXAMPLES
  anima init --root ~/Projects/app-a --root ~/Projects/app-b
  anima init --home /tmp/anima-test --root /tmp/scratch
  anima init --force --root ~/Projects/app-a"
    )]
    Init {
        /// Anima home directory to create (default: $ANIMA_HOME or ~/.anima)
        #[arg(long, value_name = "DIR")]
        home: Option<PathBuf>,
        /// Workspace root to allow; repeat for several (default: current directory)
        #[arg(long = "root", value_name = "DIR")]
        roots: Vec<PathBuf>,
        /// Overwrite an existing config.toml instead of leaving it untouched
        #[arg(long)]
        force: bool,
    },

    /// Diagnose configuration, roots, script runtimes, upstreams, and tools
    #[command(
        long_about = "\
Print what the daemon would actually use, without starting it.

Reports the resolved home and config path, the listen address, whether an
auth token is set, which allowed_roots survived canonicalisation (an entry
that does not exist is dropped with a warning), which forge runtimes are
genuinely present, how many upstreams are configured, and how many built-in
and forged tools are loaded.

Run this first whenever the extension cannot connect or a tool reports that
a path escapes the sandbox.",
        after_help = "\
EXAMPLES
  anima doctor
  anima doctor --home /tmp/anima-test"
    )]
    Doctor {
        /// Anima home directory to inspect (default: $ANIMA_HOME or ~/.anima)
        #[arg(long, value_name = "DIR")]
        home: Option<PathBuf>,
    },

    /// Inspect the tool catalogue
    Tools {
        #[command(subcommand)]
        action: ToolsCommands,
    },

    /// Install, inspect, or remove the background autostart service
    #[command(long_about = "\
Manage the OS service that starts the daemon at login.

Uses launchd on macOS, systemd --user on Linux, and Task Scheduler on
Windows. The service runs as your own user with the same allowed_roots you
pass here, so it is bounded exactly like a foreground `anima start`.")]
    Service {
        #[command(subcommand)]
        action: ServiceCommands,
    },

    /// Print recent entries from the JSONL audit log
    #[command(
        long_about = "\
Print the tail of <home>/logs/audit.jsonl.

Every tool invocation and every capability grant transition is appended
there as one JSON object per line, recording the tool name, its origin
(built-in, forged, or upstream), duration, and whether it failed. The same
data is available over HTTP at GET /api/audit.",
        after_help = "\
EXAMPLES
  anima logs
  anima logs --limit 100"
    )]
    Logs {
        /// Anima home directory to read from (default: $ANIMA_HOME or ~/.anima)
        #[arg(long, value_name = "DIR")]
        home: Option<PathBuf>,
        /// Number of most recent entries to print
        #[arg(long, value_name = "N", default_value_t = 30)]
        limit: usize,
    },

    /// Report whether a daemon is running, and what it is serving
    #[command(
        long_about = "\
Report the state of the daemon for this home directory.

Asks the running process directly over GET /health, which is authoritative:
it answers with the version actually running, its pid, how long it has been
up, how many tools it serves, and how many browser sessions are attached.
When nothing answers, the pid file is consulted so a wedged process is still
reported rather than silently missed, and a pid file left behind by a crash
is reported as stale instead of being believed.

Exit status is 0 when a daemon is running and 1 when none is, so it can gate
a shell script.",
        after_help = "\
EXAMPLES
  anima status
  anima status --json
  anima status --home /tmp/anima-test"
    )]
    Status {
        /// Anima home directory to inspect (default: $ANIMA_HOME or ~/.anima)
        #[arg(long, value_name = "DIR")]
        home: Option<PathBuf>,
        /// Print the raw health document instead of a summary
        #[arg(long)]
        json: bool,
    },

    /// Stop the running daemon
    #[command(
        long_about = "\
Ask the running daemon to shut down, and wait until it is gone.

Sends a graceful termination signal (SIGTERM, or taskkill on Windows) so the
daemon can close browser sessions, stop its upstream MCP children, and flush
the audit log before exiting. If it has not exited within --timeout, nothing
is escalated unless you pass --force.

A pid file left behind by a crashed daemon is cleaned up rather than treated
as a running process.",
        after_help = "\
NOTE
  A daemon started by `anima service install` is restarted automatically by
  launchd / systemd / Task Scheduler. Use `anima service uninstall` to stop
  it for good.

EXAMPLES
  anima stop
  anima stop --timeout 30
  anima stop --force"
    )]
    Stop {
        /// Anima home directory to inspect (default: $ANIMA_HOME or ~/.anima)
        #[arg(long, value_name = "DIR")]
        home: Option<PathBuf>,
        /// Seconds to wait for a graceful exit before giving up
        #[arg(long, value_name = "SECS", default_value_t = 10)]
        timeout: u64,
        /// Kill the process outright if it has not exited by then
        #[arg(long)]
        force: bool,
    },

    /// Stop the running daemon, then start a new one in the foreground
    #[command(
        long_about = "\
Stop whatever is running for this home directory, then start again.

Equivalent to `anima stop` followed by `anima start`, with the wait in
between, so the port is free before the new process tries to bind it. If no
daemon is running this just starts one.

Like `anima start`, the new daemon runs in the foreground until interrupted,
and any overrides apply to this run only without rewriting config.toml.",
        after_help = "\
EXAMPLES
  anima restart
  anima restart --port 3007
  anima restart --root ~/Projects/my-app"
    )]
    Restart {
        /// Anima home directory, overriding $ANIMA_HOME and the ~/.anima default
        #[arg(long, value_name = "DIR")]
        home: Option<PathBuf>,
        /// Listening port, overriding server.port from config.toml (default 3006)
        #[arg(long, value_name = "PORT")]
        port: Option<u16>,
        /// Workspace root the tools may touch; repeat for several. Replaces
        /// security.allowed_roots for this run
        #[arg(long = "root", value_name = "DIR")]
        roots: Vec<PathBuf>,
        /// Seconds to wait for the old daemon to exit before giving up
        #[arg(long, value_name = "SECS", default_value_t = 10)]
        timeout: u64,
        /// Kill the old daemon outright if it has not exited by then
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand)]
enum ToolsCommands {
    /// List built-in, forged, and currently registered tools
    #[command(long_about = "\
List the tools the daemon would serve, grouped by origin.

Reads the catalogue straight from disk rather than from a running daemon,
so it works whether or not one is listening. Upstream tools are not shown
here because they only exist once their child MCP process is connected; use
`GET /api/tools` against a running daemon to see those.")]
    List {
        /// Anima home directory to read from (default: $ANIMA_HOME or ~/.anima)
        #[arg(long, value_name = "DIR")]
        home: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum ServiceCommands {
    /// Register the service and start it immediately
    #[command(after_help = "\
EXAMPLES
  anima service install --dry-run --root ~/Projects/app-a
  anima service install --root ~/Projects/app-a
  anima service install --port 3007 --root ~/Projects/app-a")]
    Install {
        /// Anima home directory the service should use
        #[arg(long, value_name = "DIR")]
        home: Option<PathBuf>,
        /// Port the service should listen on (default 3006)
        #[arg(long, value_name = "PORT")]
        port: Option<u16>,
        /// Workspace root the service may touch; repeat for several
        #[arg(long = "root", value_name = "DIR")]
        roots: Vec<PathBuf>,
        /// Print the service definition that would be written, then exit
        #[arg(long)]
        dry_run: bool,
    },

    /// Stop the service and remove its definition
    Uninstall {
        /// Print what would be removed, then exit without touching anything
        #[arg(long)]
        dry_run: bool,
    },

    /// Show the installed service definition and whether it is running
    Status {
        /// Anima home directory to inspect (default: $ANIMA_HOME or ~/.anima)
        #[arg(long, value_name = "DIR")]
        home: Option<PathBuf>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let cli = Cli::parse();

    let command = match cli.command {
        Some(cmd) => cmd,
        None => {
            let cwd = std::env::current_dir().context("failed to determine current directory")?;
            ensure_safe_implicit_root(&cwd)?;
            tracing::info!(
                "No subcommand given; starting Anima with current directory as workspace: {}",
                cwd.display()
            );
            run_start(None, None, &[cwd]).await?;
            return Ok(());
        }
    };

    match command {
        Commands::Init { home, roots, force } => {
            let home_dir = resolve_home(home.as_deref())?;
            let cfg = init_home(&home_dir, &roots, force)?;
            println!("Initialized Anima home at: {}", home_dir.display());
            println!("  config.toml : {}", config_file_path(&home_dir).display());
            println!("  tools dir   : {}", tools_dir_path(&home_dir).display());
            println!("  allowed_roots: {:?}", cfg.security.allowed_roots);
            println!("  listen      : {}:{}", cfg.server.host, cfg.server.port);
        }
        Commands::Start { home, port, roots } => {
            run_start(home.as_deref(), port, &roots).await?;
        }
        Commands::Status { home, json } => {
            let running = run_status(home.as_deref(), json).await?;
            if !running {
                std::process::exit(1);
            }
        }
        Commands::Stop {
            home,
            timeout,
            force,
        } => {
            run_stop(home.as_deref(), timeout, force).await?;
        }
        Commands::Restart {
            home,
            port,
            roots,
            timeout,
            force,
        } => {
            run_stop(home.as_deref(), timeout, force).await?;
            run_start(home.as_deref(), port, &roots).await?;
        }
        Commands::Doctor { home } => {
            let home_dir = resolve_home(home.as_deref())?;
            println!("Anima Doctor");
            println!("  home       : {}", home_dir.display());
            let cfg_path = config_file_path(&home_dir);
            if !cfg_path.exists() {
                println!("  config     : MISSING (run `anima init`)");
                return Ok(());
            }
            let cfg = load_or_init(&home_dir, &[])?;
            println!("  config     : OK ({})", cfg_path.display());
            println!("  listen     : {}:{}", cfg.server.host, cfg.server.port);
            println!(
                "  auth_token : {}",
                if cfg.server.auth_token.is_empty() {
                    "disabled"
                } else {
                    "enabled"
                }
            );

            let sandbox = PathSandbox::with_read_only_roots(
                &cfg.security.allowed_roots,
                &cfg.security.read_only_roots,
            )?;
            println!("  allowed_roots ({} valid):", sandbox.roots().len());
            for r in sandbox.roots() {
                println!("    - {}", r.display());
            }
            let ro_roots = sandbox.read_only_roots();
            if !ro_roots.is_empty() {
                println!("  read_only_roots ({} valid):", ro_roots.len());
                for r in ro_roots {
                    println!("    - {}", r.display());
                }
            }

            println!("  runtimes:");
            for rt in &cfg.forge.allowed_runtimes {
                let ok = anima::tools::forge::probe_runtime(rt);
                println!(
                    "    - {:<10} {}",
                    rt,
                    if ok { "OK" } else { "NOT FOUND / FAILED" }
                );
            }

            println!("  upstreams  : {} configured", cfg.upstreams.len());
            for up in &cfg.upstreams {
                println!(
                    "    - {:<14} [{}] {}",
                    up.name,
                    if up.enabled { "enabled" } else { "disabled" },
                    up.command
                );
            }

            let reg = ToolRegistry::new(builtin_definitions_for(&cfg.exec));
            let summary =
                reg.reload_from_dir(&tools_dir_path(&home_dir), &cfg.forge.allowed_runtimes);
            let (b, d, _) = reg.counts_detailed();
            println!("  tools      : {b} built-in, {d} forged");
            for err in summary.errors {
                println!("  [WARN]     : {err}");
            }
        }
        Commands::Tools { action } => match action {
            ToolsCommands::List { home } => {
                let home_dir = resolve_home(home.as_deref())?;
                let cfg = load_or_init(&home_dir, &[])?;
                let reg = ToolRegistry::new(builtin_definitions_for(&cfg.exec));
                let summary =
                    reg.reload_from_dir(&tools_dir_path(&home_dir), &cfg.forge.allowed_runtimes);
                println!("Built-in tools:");
                for def in reg.list_definitions() {
                    if reg.is_builtin(&def.name) {
                        println!("  - {:<20} {}", def.name, def.description);
                    }
                }
                println!("\nForged dynamic tools ({}):", summary.loaded);
                for dyn_tool in reg.list_dynamic() {
                    println!(
                        "  - {:<20} [{}] {}",
                        dyn_tool.definition.name, dyn_tool.runtime, dyn_tool.definition.description
                    );
                }
                if !summary.errors.is_empty() {
                    println!("\nWarnings:");
                    for err in summary.errors {
                        println!("  ! {err}");
                    }
                }
            }
        },
        Commands::Service { action } => match action {
            ServiceCommands::Install {
                home,
                port,
                roots,
                dry_run,
            } => {
                let home_dir = resolve_home(home.as_deref())?;
                install_service(&home_dir, port, &roots, dry_run)?;
            }
            ServiceCommands::Uninstall { dry_run } => {
                uninstall_service(dry_run)?;
            }
            ServiceCommands::Status { home } => {
                let home_dir = resolve_home(home.as_deref())?;
                status_service(&home_dir)?;
            }
        },
        Commands::Logs { home, limit } => {
            let home_dir = resolve_home(home.as_deref())?;
            let audit = AuditLogger::new(&logs_dir_path(&home_dir));
            let entries = audit.recent(limit);
            if entries.is_empty() {
                println!(
                    "No audit log entries found in {}",
                    logs_dir_path(&home_dir).display()
                );
            } else {
                for e in entries {
                    println!(
                        "[{}] {:<16} target={:<22} origin={:<8} err={:<5} {}ms {}",
                        e.timestamp_ms,
                        e.event,
                        e.target,
                        e.origin.as_deref().unwrap_or("-"),
                        e.is_error
                            .map(|b| b.to_string())
                            .unwrap_or_else(|| "-".into()),
                        e.duration_ms
                            .map(|d| d.to_string())
                            .unwrap_or_else(|| "-".into()),
                        e.detail.as_deref().unwrap_or("")
                    );
                }
            }
        }
    }

    Ok(())
}

/// How long in-flight requests get to finish once shutdown starts, before the
/// long-lived browser streams are dropped so the process can exit.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(3);

/// Serve in the foreground until interrupted, recording the pid while we hold
/// the port so `status`, `stop`, and `restart` can find this process.
async fn run_start(home: Option<&Path>, port: Option<u16>, roots: &[PathBuf]) -> Result<()> {
    let home_dir = resolve_home(home)?;
    let mut cfg = load_or_init(&home_dir, roots)?;
    if let Some(p) = port {
        cfg.server.port = p;
    }

    let addr_str = format!("{}:{}", cfg.server.host, cfg.server.port);
    let addr: SocketAddr = addr_str
        .parse()
        .with_context(|| format!("invalid bind address: {addr_str}"))?;

    let runtime = build_runtime(&home_dir, cfg.clone(), true)?;

    if !cfg.upstreams.is_empty() {
        let mgr = runtime.upstream_manager.clone();
        let reg = runtime.registry.clone();
        let upstreams = cfg.upstreams.clone();
        tokio::spawn(async move {
            mgr.connect_all(&upstreams, &reg).await;
        });
    }

    let (builtin_cnt, dynamic_cnt, upstream_cnt) = runtime.registry.counts_detailed();

    let listener = match TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            // Almost always another Anima rather than a genuine port clash, so
            // name the occupant and the command that resolves it.
            let token = auth_token_of(&cfg);
            let found =
                process::discover(&home_dir, &cfg.server.host, cfg.server.port, token).await;
            let who = match (&found.health, found.pid) {
                (Some(h), Some(pid)) => format!(
                    "Anima v{} is already running on {addr} (pid {pid}).",
                    h.get("version").and_then(|v| v.as_str()).unwrap_or("?")
                ),
                (Some(h), None) => format!(
                    "Anima v{} is already running on {addr}.",
                    h.get("version").and_then(|v| v.as_str()).unwrap_or("?")
                ),
                (None, Some(pid)) => {
                    format!("Something is already listening on {addr} (pid {pid}).")
                }
                (None, None) => format!("Something is already listening on {addr}."),
            };
            anyhow::bail!(
                "{who}\n\n\
                 Try one of:\n  \
                 anima status           show what is running\n  \
                 anima restart          stop it and start again\n  \
                 anima stop             stop it and leave the port free\n  \
                 anima start --port {}  run this one beside it",
                cfg.server.port.saturating_add(1)
            );
        }
        Err(e) => return Err(anyhow::Error::new(e).context(format!("failed to bind {addr}"))),
    };
    let bound = listener.local_addr()?;

    process::write_pid_file(&home_dir, &cfg.server.host, bound.port())?;

    tracing::info!(
        "Anima daemon v{} listening on {}",
        env!("CARGO_PKG_VERSION"),
        bound
    );
    tracing::info!("  WebSocket : ws://{}/ws", bound);
    tracing::info!("  SSE       : http://{}/sse", bound);
    tracing::info!(
        "  API       : http://{}/api/tools  |  POST /api/route-tools",
        bound
    );
    tracing::info!("  Health    : http://{}/health", bound);
    tracing::info!("  Tools dir : {}", tools_dir_path(&home_dir).display());
    tracing::info!(
        "  Tools     : {} built-in + {} forged + {} upstream",
        builtin_cnt,
        dynamic_cnt,
        upstream_cnt
    );

    // A graceful shutdown waits for every in-flight connection to close, but
    // the SSE and WebSocket streams a browser holds never end on their own, so
    // waiting unconditionally means never exiting while a tab is attached.
    // Let short requests drain, then drop the streams and go.
    let (began_tx, began_rx) = tokio::sync::oneshot::channel();
    // Scoped so the server future — and with it every socket it still holds —
    // is dropped before the shutdown work below runs.
    let served = {
        let server = axum::serve(listener, runtime.router)
            .with_graceful_shutdown(async move {
                shutdown_signal().await;
                let _ = began_tx.send(());
            })
            .into_future();
        tokio::pin!(server);

        tokio::select! {
            res = &mut server => res,
            _ = async move {
                let _ = began_rx.await;
                tokio::time::sleep(SHUTDOWN_GRACE).await;
            } => {
                tracing::info!(
                    "closing streams still open after {}s",
                    SHUTDOWN_GRACE.as_secs()
                );
                Ok(())
            }
        }
    };

    runtime.watcher_handle.abort();
    runtime.upstream_manager.shutdown_all().await;
    process::remove_pid_file(&home_dir);
    served?;
    tracing::info!("Anima daemon stopped cleanly");
    Ok(())
}

/// Print what is running. Returns false when nothing is.
async fn run_status(home: Option<&Path>, as_json: bool) -> Result<bool> {
    let home_dir = resolve_home(home)?;
    let cfg = load_or_init(&home_dir, &[])?;
    let token = auth_token_of(&cfg);
    let found = process::discover(&home_dir, &cfg.server.host, cfg.server.port, token).await;

    if as_json {
        let doc = match &found.health {
            Some(h) => h.clone(),
            None => serde_json::json!({
                "status": if found.is_running() { "unresponsive" } else { "stopped" },
                "pid": found.pid,
                "host": found.host,
                "port": found.port,
                "stale_pid_file": found.stale_pid_file,
            }),
        };
        println!("{}", serde_json::to_string_pretty(&doc)?);
        return Ok(found.is_running());
    }

    println!("Anima Status");
    println!("  home       : {}", home_dir.display());

    match (&found.health, found.is_running()) {
        (Some(h), _) => {
            let s = |k: &str| h.get(k).and_then(|v| v.as_str()).unwrap_or("?").to_string();
            let n = |k: &str| h.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
            println!("  state      : running");
            println!("  version    : {}", s("version"));
            if let Some(pid) = found.pid {
                println!("  pid        : {pid}");
            }
            println!("  listen     : {}:{}", found.host, found.port);
            println!("  uptime     : {}", format_uptime(n("uptime_secs")));
            println!(
                "  tools      : {} ({} built-in, {} forged, {} upstream)",
                n("tools_count"),
                n("builtin_tools_count"),
                n("dynamic_tools_count"),
                n("upstream_tools_count")
            );
            println!(
                "  sessions   : {} ({} ws, {} sse)",
                n("active_sessions"),
                n("ws_sessions"),
                n("sse_sessions")
            );
            if env!("CARGO_PKG_VERSION") != s("version") {
                println!(
                    "  note       : this CLI is v{}; restart to pick it up (anima restart)",
                    env!("CARGO_PKG_VERSION")
                );
            }
        }
        (None, true) => {
            println!("  state      : running but not answering /health");
            if let Some(pid) = found.pid {
                println!("  pid        : {pid}");
            }
            println!("  listen     : {}:{}", found.host, found.port);
            println!("  note       : stop it with `anima stop` (add --force if it will not exit)");
        }
        (None, false) => {
            println!("  state      : not running");
            println!("  listen     : {}:{} (configured)", found.host, found.port);
            if found.stale_pid_file {
                println!("  note       : a stale pid file was left behind; `anima stop` clears it");
            } else {
                println!("  note       : start it with `anima start`");
            }
        }
    }

    Ok(found.is_running())
}

/// Stop the running daemon and wait for the port to be released.
async fn run_stop(home: Option<&Path>, timeout_secs: u64, force: bool) -> Result<()> {
    let home_dir = resolve_home(home)?;
    let cfg = load_or_init(&home_dir, &[])?;
    let token = auth_token_of(&cfg);
    let found = process::discover(&home_dir, &cfg.server.host, cfg.server.port, token).await;

    let Some(pid) = found.pid else {
        if found.stale_pid_file {
            process::remove_pid_file(&home_dir);
            println!("No daemon running; cleared a stale pid file.");
        } else {
            println!("No daemon running for {}.", home_dir.display());
        }
        return Ok(());
    };

    println!(
        "Stopping Anima (pid {pid}) on {}:{}...",
        found.host, found.port
    );
    process::signal_stop(pid, false)?;

    let timeout = Duration::from_secs(timeout_secs);
    if process::wait_for_exit(pid, timeout).await {
        process::remove_pid_file(&home_dir);
        println!("Stopped.");
        return Ok(());
    }

    if !force {
        anyhow::bail!(
            "pid {pid} did not exit within {timeout_secs}s.\n\
             Re-run with --force to kill it, or raise --timeout."
        );
    }

    println!("Still alive after {timeout_secs}s; forcing.");
    process::signal_stop(pid, true)?;
    if process::wait_for_exit(pid, Duration::from_secs(5)).await {
        process::remove_pid_file(&home_dir);
        println!("Killed.");
        Ok(())
    } else {
        anyhow::bail!("failed to kill pid {pid}")
    }
}

fn auth_token_of(cfg: &anima::config::AnimaConfig) -> Option<&str> {
    let t = cfg.server.auth_token.trim();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

fn format_uptime(secs: u64) -> String {
    let (d, h, m, s) = (
        secs / 86400,
        (secs % 86400) / 3600,
        (secs % 3600) / 60,
        secs % 60,
    );
    if d > 0 {
        format!("{d}d {h}h {m}m")
    } else if h > 0 {
        format!("{h}h {m}m {s}s")
    } else if m > 0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut sig) = signal(SignalKind::terminate()) {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

fn ensure_safe_implicit_root(cwd: &Path) -> Result<()> {
    let canon_cwd = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    if cwd.parent().is_none() || canon_cwd.parent().is_none() {
        anyhow::bail!(
            "Refusing to auto-start with filesystem root '{}' as workspace. \
             cd into a project directory and run `anima`, or pass `anima start --root <DIR>`.",
            cwd.display()
        );
    }

    if let Some(home) = dirs::home_dir() {
        let canon_home = std::fs::canonicalize(&home).unwrap_or(home);
        if canon_cwd == canon_home {
            anyhow::bail!(
                "Refusing to auto-start with user home directory '{}' as workspace. \
                 cd into a specific project directory and run `anima`, or pass `anima start --root <DIR>`.",
                cwd.display()
            );
        }
    }

    #[cfg(windows)]
    if let Ok(sys_root) = std::env::var("SystemRoot") {
        let sys_path = PathBuf::from(sys_root);
        let canon_sys = std::fs::canonicalize(&sys_path).unwrap_or(sys_path);
        let cwd_lower = canon_cwd.to_string_lossy().to_lowercase();
        let sys_lower = canon_sys.to_string_lossy().to_lowercase();
        if cwd_lower == sys_lower || cwd_lower.starts_with(&format!("{sys_lower}\\")) {
            anyhow::bail!(
                "Refusing to auto-start inside Windows system directory '{}'. \
                 cd into a project directory and run `anima`, or pass `anima start --root <DIR>`.",
                cwd.display()
            );
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn implicit_root_rejects_home_and_allows_project_subdir() {
        if let Some(home) = dirs::home_dir() {
            assert!(ensure_safe_implicit_root(&home).is_err());
        }
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("my-project");
        std::fs::create_dir_all(&project).unwrap();
        assert!(ensure_safe_implicit_root(&project).is_ok());
    }
}
