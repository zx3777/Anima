use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path as AxumPath, Query, State,
    },
    http::{header, HeaderMap, Method, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use futures::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, RwLock as StdRwLock,
};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, RwLock};
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

use crate::config::AnimaConfig;
use crate::grants::GrantEvent;
use crate::mcp::protocol::{grant_notification, tools_list_changed_notification, McpDispatcher};
use crate::registry::{route_tools, RegistryEvent, ToolRegistry};
use crate::snapshots::{SnapshotDiffMode, DEFAULT_DIFF_MAX_CHARS};
use crate::tools::ToolContext;

#[derive(Clone)]
pub struct GatewayState {
    pub config: Arc<StdRwLock<AnimaConfig>>,
    pub dispatcher: McpDispatcher,
    pub registry: ToolRegistry,
    pub ctx: ToolContext,
    pub sse_sessions: Arc<RwLock<HashMap<String, mpsc::Sender<String>>>>,
    pub ws_sessions: Arc<AtomicUsize>,
    pub started_at: Instant,
}

impl GatewayState {
    pub fn new(
        config: Arc<StdRwLock<AnimaConfig>>,
        dispatcher: McpDispatcher,
        registry: ToolRegistry,
        ctx: ToolContext,
    ) -> Self {
        Self {
            config,
            dispatcher,
            registry,
            ctx,
            sse_sessions: Arc::new(RwLock::new(HashMap::new())),
            ws_sessions: Arc::new(AtomicUsize::new(0)),
            started_at: Instant::now(),
        }
    }
}

#[derive(Debug, Deserialize, Default)]
struct AuthQuery {
    token: Option<String>,
    #[serde(rename = "sessionId")]
    session_id: Option<String>,
    include_code: Option<bool>,
    limit: Option<usize>,
    path: Option<String>,
    mode: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RouteToolsRequest {
    query: String,
    top_k: Option<usize>,
    #[serde(default)]
    always_include: Vec<String>,
}

fn is_origin_allowed(origin: &str, extra_allowed: &[String]) -> bool {
    if origin.starts_with("chrome-extension://") || origin.starts_with("moz-extension://") {
        return true;
    }
    let is_local_http = |prefix: &str| -> bool {
        if origin == prefix {
            return true;
        }
        if let Some(rest) = origin.strip_prefix(prefix) {
            return rest.starts_with(':')
                && rest[1..].chars().all(|c| c.is_ascii_digit())
                && !rest[1..].is_empty();
        }
        false
    };
    if is_local_http("http://localhost")
        || is_local_http("http://127.0.0.1")
        || is_local_http("https://localhost")
        || is_local_http("https://127.0.0.1")
    {
        return true;
    }
    extra_allowed.iter().any(|allowed| allowed == origin)
}

fn check_security(
    state: &GatewayState,
    headers: &HeaderMap,
    query_token: Option<&str>,
) -> Result<(), (StatusCode, &'static str)> {
    let (allowed_origins, expected_token) = {
        let cfg = state.config.read().unwrap();
        (
            cfg.server.allowed_origins.clone(),
            cfg.server.auth_token.trim().to_string(),
        )
    };

    if let Some(origin_val) = headers.get(header::ORIGIN) {
        let origin_str = origin_val
            .to_str()
            .map_err(|_| (StatusCode::FORBIDDEN, "Invalid Origin header"))?;
        if !is_origin_allowed(origin_str, &allowed_origins) {
            tracing::warn!("rejected request from disallowed origin: {origin_str}");
            return Err((StatusCode::FORBIDDEN, "Origin not allowed"));
        }
    }

    if !expected_token.is_empty() {
        let bearer_ok = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(|tok| tok.trim() == expected_token)
            .unwrap_or(false);
        let query_ok = query_token.map(|t| t == expected_token).unwrap_or(false);
        if !bearer_ok && !query_ok {
            return Err((StatusCode::UNAUTHORIZED, "Missing or invalid auth token"));
        }
    }

    Ok(())
}

pub fn build_router(state: GatewayState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::ACCEPT]);

    Router::new()
        .route("/health", get(health_handler))
        .route("/api/tools", get(api_tools_handler))
        .route("/api/route-tools", post(api_route_tools_handler))
        .route("/api/grants", get(api_grants_list_handler))
        .route("/api/grants/{id}/approve", post(api_grant_approve_handler))
        .route("/api/grants/{id}/deny", post(api_grant_deny_handler))
        .route("/api/audit", get(api_audit_handler))
        .route("/api/config", get(api_config_handler))
        .route(
            "/api/config/snapshots",
            post(api_config_snapshots_update_handler),
        )
        .route("/api/project-context", get(api_project_context_handler))
        .route("/api/snapshots", get(api_snapshots_list_handler))
        .route("/api/snapshots/clear", post(api_snapshots_clear_handler))
        .route("/api/snapshots/{id}/diff", get(api_snapshot_diff_handler))
        .route(
            "/api/snapshots/{id}/restore",
            post(api_snapshot_restore_handler),
        )
        .route(
            "/api/snapshots/turn/{turn_id}/restore",
            post(api_snapshot_turn_restore_handler),
        )
        .route(
            "/api/snapshots/turn/{turn_id}/summary",
            post(api_snapshot_turn_summary_handler),
        )
        .route("/ws", get(ws_handler))
        .route("/sse", get(sse_handler))
        .route("/message", get(ws_handler).post(message_post_handler))
        .layer(cors)
        .with_state(state)
}

async fn health_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }

    let (builtin_count, dynamic_count, upstream_count) = state.registry.counts_detailed();
    let sse_count = state.sse_sessions.read().await.len();
    let ws_count = state.ws_sessions.load(Ordering::Relaxed);

    Json(json!({
        "status": "ok",
        "name": "anima",
        "version": env!("CARGO_PKG_VERSION"),
        // Lets `anima status` / `stop` find the process actually holding the
        // port, even when the pid file is missing or was written by another build.
        "pid": std::process::id(),
        "tools_count": builtin_count + dynamic_count + upstream_count,
        "builtin_tools_count": builtin_count,
        "dynamic_tools_count": dynamic_count,
        "upstream_tools_count": upstream_count,
        "active_sessions": sse_count + ws_count,
        "sse_sessions": sse_count,
        "ws_sessions": ws_count,
        "uptime_secs": state.started_at.elapsed().as_secs()
    }))
    .into_response()
}

async fn api_tools_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }

    let include_code = query.include_code.unwrap_or(false);
    let tools = state.registry.list_detailed(include_code);
    let (builtin, forged, upstream) = state.registry.counts_detailed();

    Json(json!({
        "tools": tools,
        "counts": {
            "total": builtin + forged + upstream,
            "builtin": builtin,
            "forged": forged,
            "upstream": upstream
        }
    }))
    .into_response()
}

async fn api_route_tools_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    Json(body): Json<RouteToolsRequest>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }

    let all_tools = state.registry.list_detailed(false);
    let total = all_tools.len();
    let top_k = body.top_k.unwrap_or(15).clamp(1, 100);
    let routed = route_tools(&all_tools, &body.query, top_k, &body.always_include);

    Json(json!({
        "query": body.query,
        "total_tools": total,
        "tools": routed
    }))
    .into_response()
}

async fn api_grants_list_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    Json(json!({ "pending": state.ctx.grants.list_pending() })).into_response()
}

async fn api_grant_approve_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    match state.ctx.grants.approve(&id, &state.ctx).await {
        Ok(res) => Json(json!({
            "ok": true,
            "grant": res.grant,
            "added_root": res.added_root,
            "activated_tools": res.activated_tools,
            "message": res.message
        }))
        .into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn api_grant_deny_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    match state.ctx.grants.deny(&id, &state.ctx) {
        Ok(grant) => Json(json!({ "ok": true, "grant": grant })).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn api_snapshots_list_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    let max_entries = state.ctx.config_snapshot().snapshots.max_entries.max(1);
    let ceiling = max_entries.clamp(200, 5000);
    let limit = query.limit.unwrap_or(max_entries).clamp(1, ceiling);
    let snapshots = state.ctx.snapshots.list(limit, query.path.as_deref());
    let total = state.ctx.snapshots.total_count();
    Json(json!({
        "ok": true,
        "snapshots": snapshots,
        "total": total,
        "max_entries": max_entries
    }))
    .into_response()
}

async fn api_snapshot_diff_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    let mode = SnapshotDiffMode::parse(query.mode.as_deref());
    match state
        .ctx
        .snapshots
        .diff(&id, mode, DEFAULT_DIFF_MAX_CHARS, |p| {
            state.ctx.resolve_for_write(p)
        }) {
        Ok(result) => Json(json!({
            "ok": true,
            "record": result.record,
            "mode": result.mode,
            "diff": result.diff,
            "truncated": result.truncated,
            "available": result.available,
            "note": result.note
        }))
        .into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn api_snapshot_restore_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    let cfg = state.ctx.config_snapshot().snapshots;
    match state
        .ctx
        .snapshots
        .restore(&id, &cfg, |p| state.ctx.resolve_for_write(p))
    {
        Ok(result) => Json(json!({
            "ok": true,
            "restored_id": result.restored_id,
            "backup_snapshot_id": result.backup_snapshot_id,
            "path": result.path,
            "from_path": result.from_path,
            "message": result.message
        }))
        .into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn api_snapshot_turn_restore_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    AxumPath(turn_id): AxumPath<String>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    let cfg = state.ctx.config_snapshot().snapshots;
    match state
        .ctx
        .snapshots
        .restore_turn(&turn_id, &cfg, |p| state.ctx.resolve_for_write(p))
    {
        Ok(result) => Json(json!({
            "ok": true,
            "turn_id": result.turn_id,
            "restored_count": result.restored_count,
            "skipped_count": result.skipped_count,
            "restored": result.restored,
            "errors": result.errors,
            "message": result.message
        }))
        .into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": err.to_string() })),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct TurnSummaryBody {
    summary: String,
}

async fn api_snapshot_turn_summary_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    AxumPath(turn_id): AxumPath<String>,
    Json(body): Json<TurnSummaryBody>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    match state
        .ctx
        .snapshots
        .set_turn_summary(&turn_id, &body.summary)
    {
        Ok(updated) => Json(json!({ "ok": true, "updated": updated })).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn api_snapshots_clear_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    match state.ctx.snapshots.clear() {
        Ok(cleared) => Json(json!({ "ok": true, "cleared": cleared })).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn api_audit_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    let limit = query.limit.unwrap_or(50);
    Json(json!({ "entries": state.ctx.audit.recent(limit) })).into_response()
}

async fn api_config_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    let cfg = state.config.read().unwrap().clone();
    let upstreams: Vec<_> = cfg
        .upstreams
        .iter()
        .map(|u| {
            json!({
                "name": u.name,
                "command": u.command,
                "args": u.args,
                "enabled": u.enabled,
                "timeout_ms": u.timeout_ms,
                "env_keys": u.env.keys().collect::<Vec<_>>()
            })
        })
        .collect();
    Json(json!({
        "server": { "host": cfg.server.host, "port": cfg.server.port, "auth_enabled": !cfg.server.auth_token.is_empty() },
        "security": {
            "allowed_roots": cfg.security.allowed_roots,
            "read_only_roots": cfg.security.read_only_roots,
            "allow_permanent_delete": cfg.security.allow_permanent_delete
        },
        "snapshots": {
            "enabled": cfg.snapshots.enabled,
            "snapshot_exec_command": cfg.snapshots.snapshot_exec_command
        },
        "upstreams": upstreams
    }))
    .into_response()
}

#[derive(Debug, Deserialize)]
struct ProjectContextQuery {
    token: Option<String>,
    files: Option<String>,
    session_id: Option<String>,
}

async fn api_project_context_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<ProjectContextQuery>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    let requested: Vec<String> = query
        .files
        .as_deref()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    let payload = crate::tools::session::collect_project_context(
        &state.ctx,
        &requested,
        query.session_id.as_deref(),
    );
    Json(json!({
        "ok": true,
        "root": payload.root,
        "rules": payload.rules,
        "session": payload.session
    }))
    .into_response()
}

#[derive(Debug, Deserialize)]
struct UpdateSnapshotsConfigBody {
    enabled: Option<bool>,
    snapshot_exec_command: Option<bool>,
}

async fn api_config_snapshots_update_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    Json(body): Json<UpdateSnapshotsConfigBody>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }
    let cfg_path = crate::config::config_file_path(&state.ctx.home_dir);
    let mut disk_cfg = crate::config::load_from_file(&cfg_path)
        .unwrap_or_else(|_| state.config.read().unwrap().clone());
    if let Some(v) = body.enabled {
        disk_cfg.snapshots.enabled = v;
    }
    if let Some(v) = body.snapshot_exec_command {
        disk_cfg.snapshots.snapshot_exec_command = v;
    }
    if let Err(err) = crate::config::save_config(&state.ctx.home_dir, &disk_cfg) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": err.to_string() })),
        )
            .into_response();
    }
    let enabled = disk_cfg.snapshots.enabled;
    let snapshot_exec_command = disk_cfg.snapshots.snapshot_exec_command;
    {
        let mut live = state.config.write().unwrap();
        live.snapshots.enabled = enabled;
        live.snapshots.snapshot_exec_command = snapshot_exec_command;
    }
    Json(json!({
        "ok": true,
        "snapshots": {
            "enabled": enabled,
            "snapshot_exec_command": snapshot_exec_command
        }
    }))
    .into_response()
}

async fn ws_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }

    // Chrome's WebSocketTransport sends Sec-WebSocket-Protocol: mcp-v1; negotiate it cleanly
    // while still accepting clients without a subprotocol.
    ws.protocols(["mcp-v1"])
        .on_upgrade(move |socket| handle_ws_connection(socket, state))
}

struct WsSessionGuard {
    counter: Arc<AtomicUsize>,
}

impl Drop for WsSessionGuard {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn handle_ws_connection(socket: WebSocket, state: GatewayState) {
    state.ws_sessions.fetch_add(1, Ordering::Relaxed);
    let _guard = WsSessionGuard {
        counter: state.ws_sessions.clone(),
    };

    let (mut ws_sender, mut ws_receiver) = socket.split();
    let (out_tx, mut out_rx) = mpsc::channel::<Message>(128);
    let mut reg_rx = state.registry.subscribe();
    let mut grant_rx = state.ctx.grants.subscribe();

    // Writer task: forwards RPC responses, tools/list_changed & grant pushes, and Ping frames.
    let writer_handle = tokio::spawn(async move {
        let mut ping_interval = tokio::time::interval(Duration::from_secs(20));
        ping_interval.tick().await;
        loop {
            tokio::select! {
                maybe_msg = out_rx.recv() => {
                    match maybe_msg {
                        Some(msg) => {
                            if ws_sender.send(msg).await.is_err() {
                                break;
                            }
                        }
                        None => break,
                    }
                }
                reg_evt = reg_rx.recv() => {
                    match reg_evt {
                        Ok(RegistryEvent::ToolsChanged) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                            let notif = tools_list_changed_notification();
                            if ws_sender.send(Message::Text(notif.into())).await.is_err() {
                                break;
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
                grant_evt = grant_rx.recv() => {
                    match grant_evt {
                        Ok(GrantEvent::Requested(g)) => {
                            let notif = grant_notification("notifications/anima/grant_requested", &g);
                            if ws_sender.send(Message::Text(notif.into())).await.is_err() {
                                break;
                            }
                        }
                        Ok(GrantEvent::Resolved(g)) => {
                            let notif = grant_notification("notifications/anima/grant_resolved", &g);
                            if ws_sender.send(Message::Text(notif.into())).await.is_err() {
                                break;
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
                _ = ping_interval.tick() => {
                    if ws_sender.send(Message::Ping(Vec::new().into())).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    while let Some(frame_res) = ws_receiver.next().await {
        match frame_res {
            Ok(Message::Text(text)) => {
                let dispatcher = state.dispatcher.clone();
                let tx = out_tx.clone();
                tokio::spawn(async move {
                    if let Some(reply) = dispatcher.handle_json(text.as_str()).await {
                        let _ = tx.send(Message::Text(reply.into())).await;
                    }
                });
            }
            Ok(Message::Binary(bin)) => {
                if let Ok(text) = String::from_utf8(bin.to_vec()) {
                    let dispatcher = state.dispatcher.clone();
                    let tx = out_tx.clone();
                    tokio::spawn(async move {
                        if let Some(reply) = dispatcher.handle_json(&text).await {
                            let _ = tx.send(Message::Text(reply.into())).await;
                        }
                    });
                }
            }
            Ok(Message::Ping(payload)) => {
                let _ = out_tx.send(Message::Pong(payload)).await;
            }
            Ok(Message::Pong(_)) => {}
            Ok(Message::Close(_)) | Err(_) => break,
        }
    }

    drop(out_tx);
    writer_handle.abort();
}

struct SseSessionGuard {
    session_id: String,
    sessions: Arc<RwLock<HashMap<String, mpsc::Sender<String>>>>,
}

impl Drop for SseSessionGuard {
    fn drop(&mut self) {
        let sessions = self.sessions.clone();
        let id = self.session_id.clone();
        tokio::spawn(async move {
            sessions.write().await.remove(&id);
        });
    }
}

async fn sse_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }

    let session_id = Uuid::new_v4().to_string();
    let (tx, rx) = mpsc::channel::<String>(128);
    state
        .sse_sessions
        .write()
        .await
        .insert(session_id.clone(), tx);

    let reg_rx = state.registry.subscribe();
    let grant_rx = state.ctx.grants.subscribe();
    let endpoint_uri = match query.token.as_deref().filter(|t| !t.is_empty()) {
        Some(tok) => format!("/message?sessionId={session_id}&token={tok}"),
        None => format!("/message?sessionId={session_id}"),
    };

    let guard = SseSessionGuard {
        session_id,
        sessions: state.sse_sessions.clone(),
    };

    struct StreamState {
        sent_endpoint: bool,
        endpoint_uri: String,
        rx: mpsc::Receiver<String>,
        reg_rx: tokio::sync::broadcast::Receiver<RegistryEvent>,
        grant_rx: tokio::sync::broadcast::Receiver<GrantEvent>,
        _guard: SseSessionGuard,
    }

    let initial = StreamState {
        sent_endpoint: false,
        endpoint_uri,
        rx,
        reg_rx,
        grant_rx,
        _guard: guard,
    };

    let stream = futures::stream::unfold(initial, |mut st| async move {
        if !st.sent_endpoint {
            st.sent_endpoint = true;
            let evt = Event::default()
                .event("endpoint")
                .data(st.endpoint_uri.clone());
            return Some((Ok::<Event, Infallible>(evt), st));
        }

        loop {
            tokio::select! {
                biased;
                maybe_msg = st.rx.recv() => {
                    match maybe_msg {
                        Some(payload) => {
                            let evt = Event::default().event("message").data(payload);
                            return Some((Ok::<Event, Infallible>(evt), st));
                        }
                        None => return None,
                    }
                }
                reg_evt = st.reg_rx.recv() => {
                    match reg_evt {
                        Ok(RegistryEvent::ToolsChanged) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                            let evt = Event::default().event("message").data(tools_list_changed_notification());
                            return Some((Ok::<Event, Infallible>(evt), st));
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
                    }
                }
                grant_evt = st.grant_rx.recv() => {
                    match grant_evt {
                        Ok(GrantEvent::Requested(g)) => {
                            let evt = Event::default().event("message").data(grant_notification("notifications/anima/grant_requested", &g));
                            return Some((Ok::<Event, Infallible>(evt), st));
                        }
                        Ok(GrantEvent::Resolved(g)) => {
                            let evt = Event::default().event("message").data(grant_notification("notifications/anima/grant_resolved", &g));
                            return Some((Ok::<Event, Infallible>(evt), st));
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
                    }
                }
            }
        }
    });

    Sse::new(stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("keepalive"),
        )
        .into_response()
}

async fn message_post_handler(
    State(state): State<GatewayState>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    body: String,
) -> Response {
    if let Err((code, msg)) = check_security(&state, &headers, query.token.as_deref()) {
        return (code, msg).into_response();
    }

    let Some(session_id) = query.session_id.filter(|s| !s.is_empty()) else {
        return (StatusCode::BAD_REQUEST, "Missing sessionId query parameter").into_response();
    };

    let sender = {
        let sessions = state.sse_sessions.read().await;
        sessions.get(&session_id).cloned()
    };

    let Some(tx) = sender else {
        return (StatusCode::NOT_FOUND, "Unknown or expired SSE sessionId").into_response();
    };

    let dispatcher = state.dispatcher.clone();
    tokio::spawn(async move {
        if let Some(reply) = dispatcher.handle_json(&body).await {
            let _ = tx.send(reply).await;
        }
    });

    (StatusCode::ACCEPTED, "Accepted").into_response()
}
