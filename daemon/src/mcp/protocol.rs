use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::grants::PendingGrant;
use crate::tools::{dispatch_tool_call, ToolContext};

pub const PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: Option<String>,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Option<Value>,
}

#[derive(Debug, Serialize)]
struct JsonRpcErrorBody {
    code: i64,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Value>,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcErrorBody>,
}

impl JsonRpcResponse {
    fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }

    fn err(id: Value, code: i64, message: impl Into<String>, data: Option<Value>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcErrorBody {
                code,
                message: message.into(),
                data,
            }),
        }
    }
}

pub fn tools_list_changed_notification() -> String {
    json!({
        "jsonrpc": "2.0",
        "method": "notifications/tools/list_changed"
    })
    .to_string()
}

pub fn grant_notification(method: &str, grant: &PendingGrant) -> String {
    json!({
        "jsonrpc": "2.0",
        "method": method,
        "params": grant
    })
    .to_string()
}

#[derive(Clone)]
pub struct McpDispatcher {
    ctx: ToolContext,
}

impl McpDispatcher {
    pub fn new(ctx: ToolContext) -> Self {
        Self { ctx }
    }

    pub async fn handle_json(&self, raw: &str) -> Option<String> {
        let req: JsonRpcRequest = match serde_json::from_str(raw) {
            Ok(r) => r,
            Err(err) => {
                let resp =
                    JsonRpcResponse::err(Value::Null, -32700, format!("Parse error: {err}"), None);
                return serde_json::to_string(&resp).ok();
            }
        };

        if req.jsonrpc.as_deref() != Some("2.0") {
            if let Some(id) = req.id {
                let resp = JsonRpcResponse::err(
                    id,
                    -32600,
                    "Invalid Request: jsonrpc must be '2.0'",
                    None,
                );
                return serde_json::to_string(&resp).ok();
            }
            return None;
        }

        // Notifications (no `id` or `notifications/*`) receive no JSON-RPC response.
        if req.id.is_none() || req.method.starts_with("notifications/") {
            tracing::debug!("received MCP notification: {}", req.method);
            return None;
        }

        let id = req.id.unwrap_or(Value::Null);
        let resp = self.dispatch_method(id, &req.method, req.params).await;
        serde_json::to_string(&resp).ok()
    }

    async fn dispatch_method(
        &self,
        id: Value,
        method: &str,
        params: Option<Value>,
    ) -> JsonRpcResponse {
        match method {
            "initialize" => {
                let client_proto = params
                    .as_ref()
                    .and_then(|p| p.get("protocolVersion"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(PROTOCOL_VERSION);

                JsonRpcResponse::ok(
                    id,
                    json!({
                        "protocolVersion": client_proto,
                        "capabilities": {
                            "tools": {
                                "listChanged": true
                            }
                        },
                        "serverInfo": {
                            "name": "anima",
                            "version": env!("CARGO_PKG_VERSION")
                        }
                    }),
                )
            }
            "ping" => JsonRpcResponse::ok(id, json!({})),
            "tools/list" => {
                let tools = self.ctx.registry.list_definitions();
                JsonRpcResponse::ok(id, json!({ "tools": tools }))
            }
            "tools/call" => {
                let Some(params_val) = params else {
                    return JsonRpcResponse::err(id, -32602, "Missing params for tools/call", None);
                };
                let Some(tool_name) = params_val.get("name").and_then(|v| v.as_str()) else {
                    return JsonRpcResponse::err(
                        id,
                        -32602,
                        "Missing 'name' in tools/call params",
                        None,
                    );
                };
                if self.ctx.registry.lookup(tool_name).is_none() {
                    return JsonRpcResponse::err(
                        id,
                        -32602,
                        format!("Unknown tool: {tool_name}"),
                        None,
                    );
                }

                let arguments = params_val
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                if !arguments.is_object() {
                    return JsonRpcResponse::err(
                        id,
                        -32602,
                        "tools/call 'arguments' must be a JSON object",
                        None,
                    );
                }

                let turn = params_val.get("_meta").and_then(|meta| {
                    let tid = meta.get("turn_id").and_then(|v| v.as_str())?.trim();
                    if !crate::snapshots::is_valid_turn_id(tid) {
                        return None;
                    }
                    let round = meta
                        .get("turn_round")
                        .and_then(|v| v.as_u64())
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|&n| n > 0);
                    Some(crate::snapshots::SnapshotTurn {
                        turn_id: tid.to_string(),
                        turn_round: round,
                    })
                });
                let call_ctx = if turn.is_some() {
                    self.ctx.with_turn(turn)
                } else {
                    self.ctx.clone()
                };

                match dispatch_tool_call(&call_ctx, tool_name, arguments).await {
                    Ok(output) => JsonRpcResponse::ok(
                        id,
                        json!({
                            "content": [
                                {
                                    "type": "text",
                                    "text": output.text
                                }
                            ],
                            "isError": output.is_error
                        }),
                    ),
                    Err(err) => {
                        let msg = err.to_string();
                        if msg.contains("invalid")
                            || msg.contains("missing")
                            || msg.contains("escapes")
                        {
                            JsonRpcResponse::err(id, -32602, msg, None)
                        } else {
                            JsonRpcResponse::ok(
                                id,
                                json!({
                                    "content": [
                                        {
                                            "type": "text",
                                            "text": format!("Error: {msg}")
                                        }
                                    ],
                                    "isError": true
                                }),
                            )
                        }
                    }
                }
            }
            "resources/list" => JsonRpcResponse::ok(id, json!({ "resources": [] })),
            "prompts/list" => JsonRpcResponse::ok(id, json!({ "prompts": [] })),
            other => JsonRpcResponse::err(id, -32601, format!("Method not found: {other}"), None),
        }
    }
}
