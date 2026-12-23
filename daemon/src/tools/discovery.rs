use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

use crate::registry::{route_tools, DetailedToolInfo, ToolDefinition, ToolRegistry};
use crate::tools::{ToolContext, ToolOutput};

const MAX_NAMES_PER_CALL: usize = 8;
const DEFAULT_QUERY_LIMIT: usize = 6;
const MAX_QUERY_LIMIT: usize = 12;
const MAX_OUTPUT_CHARS: usize = 16_000;

pub fn definitions() -> Vec<ToolDefinition> {
    vec![ToolDefinition {
        name: "search_tools".to_string(),
        description: "Search or expand full JSON parameter schemas for registered tools \
            (especially deferred upstream MCP servers like rea). Pass 'names' for exact or \
            unprefixed lookup (up to 8) or 'query' for BM25 keyword search (optional 'upstream')."
            .to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "names": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Exact registered tool names (e.g. 'rea.open_binary') or unprefixed original names (e.g. 'open_binary'). Up to 8 per call."
                },
                "query": {
                    "type": "string",
                    "description": "Keyword search query (English keywords work best for English MCP tools)."
                },
                "upstream": {
                    "type": "string",
                    "description": "Optional upstream MCP server name filter (e.g. 'rea')."
                },
                "limit": {
                    "type": "integer",
                    "description": "Max results for query search (default 6, max 12)."
                }
            }
        }),
    }]
}

pub async fn search_tools(ctx: &ToolContext, arguments: Value) -> anyhow::Result<ToolOutput> {
    Ok(search_tools_from_registry(&ctx.registry, &arguments))
}

fn tool_matches_requested_name(tool: &DetailedToolInfo, requested: &str) -> bool {
    if tool.definition.name.eq_ignore_ascii_case(requested) {
        return true;
    }
    tool.origin == "upstream"
        && tool
            .definition
            .name
            .split_once('.')
            .is_some_and(|(_, orig)| orig.eq_ignore_ascii_case(requested))
}

fn format_tool_entry(tool: &DetailedToolInfo) -> String {
    let tag = match tool.origin.as_str() {
        "upstream" => tool.upstream_name.as_deref().unwrap_or("upstream"),
        other => other,
    };
    let schema = serde_json::to_string(&tool.definition.input_schema)
        .unwrap_or_else(|_| "{}".to_string());
    format!(
        "### {} [{}]\nDescription: {}\nSchema: {}\n",
        tool.definition.name, tag, tool.definition.description, schema
    )
}

fn summarize_upstreams(all: &[DetailedToolInfo]) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for tool in all {
        if tool.origin == "upstream" {
            let name = tool.upstream_name.as_deref().unwrap_or("upstream");
            *counts.entry(name).or_insert(0) += 1;
        }
    }
    if counts.is_empty() {
        return "none".to_string();
    }
    counts
        .into_iter()
        .map(|(k, v)| format!("{k} ({v} tools)"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn search_tools_from_registry(registry: &ToolRegistry, arguments: &Value) -> ToolOutput {
    let upstream_filter = arguments
        .get("upstream")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    let mut req_names: Vec<String> = Vec::new();
    let mut seen_req: HashSet<String> = HashSet::new();
    if let Some(arr) = arguments.get("names").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(raw) = item.as_str() {
                let trimmed = raw.trim();
                if !trimmed.is_empty() && seen_req.insert(trimmed.to_ascii_lowercase()) {
                    req_names.push(trimmed.to_string());
                    if req_names.len() >= MAX_NAMES_PER_CALL {
                        break;
                    }
                }
            }
        }
    }

    let query = arguments
        .get("query")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    let limit = arguments
        .get("limit")
        .and_then(|v| v.as_u64())
        .map(|n| (n as usize).clamp(1, MAX_QUERY_LIMIT))
        .unwrap_or(DEFAULT_QUERY_LIMIT);

    let all = registry.list_detailed(false);
    let candidates: Vec<DetailedToolInfo> = match upstream_filter.as_deref() {
        Some(up) => all
            .iter()
            .filter(|t| {
                t.upstream_name
                    .as_deref()
                    .is_some_and(|u| u.eq_ignore_ascii_case(up))
            })
            .cloned()
            .collect(),
        None => all.clone(),
    };

    let mut matched: Vec<DetailedToolInfo> = Vec::new();
    let mut seen_matched: HashSet<String> = HashSet::new();
    let mut missing: Vec<String> = Vec::new();

    if !req_names.is_empty() {
        for req in &req_names {
            let mut found_any = false;
            for tool in &candidates {
                if tool_matches_requested_name(tool, req) {
                    found_any = true;
                    if seen_matched.insert(tool.definition.name.clone()) {
                        matched.push(tool.clone());
                    }
                }
            }
            if !found_any {
                missing.push(req.clone());
            }
        }
    }

    if let Some(q) = query.as_deref() {
        let routed = route_tools(&candidates, q, limit, &[]);
        for item in routed {
            if item.score > 0.0 && seen_matched.insert(item.tool.definition.name.clone()) {
                matched.push(item.tool);
            }
        }
    } else if req_names.is_empty() {
        for tool in candidates.into_iter().take(limit) {
            if seen_matched.insert(tool.definition.name.clone()) {
                matched.push(tool);
            }
        }
    }

    if matched.is_empty() {
        let upstreams = summarize_upstreams(&all);
        let mut msg = format!("No matching tools found. Connected upstreams: {upstreams}.");
        if !missing.is_empty() {
            msg.push_str(&format!("\nNot found: {}", missing.join(", ")));
        }
        return ToolOutput::ok(msg);
    }

    let mut out = format!(
        "Found {} tool(s) (use the exact heading name in <anima_call name=\"...\">):\n\n",
        matched.len()
    );
    let mut truncated = false;
    for (idx, tool) in matched.iter().enumerate() {
        let entry = format_tool_entry(tool);
        if idx > 0 && out.len() + entry.len() > MAX_OUTPUT_CHARS {
            truncated = true;
            break;
        }
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(&entry);
    }
    if truncated {
        out.push_str(
            "\n... (output truncated at 16 KB budget; request fewer names or a narrower query)\n",
        );
    }
    if !missing.is_empty() {
        out.push_str(&format!("\nNot found: {}\n", missing.join(", ")));
    }
    ToolOutput::ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::UpstreamTool;

    fn sample_registry() -> ToolRegistry {
        let reg = ToolRegistry::new(definitions());
        reg.set_upstream_tools(
            "rea",
            vec![
                UpstreamTool {
                    definition: ToolDefinition {
                        name: "rea.open_binary".to_string(),
                        description: "Open a local binary for static analysis".to_string(),
                        input_schema: json!({
                            "type": "object",
                            "properties": {
                                "path": { "type": "string" }
                            },
                            "required": ["path"]
                        }),
                    },
                    upstream_name: "rea".to_string(),
                    original_name: "open_binary".to_string(),
                },
                UpstreamTool {
                    definition: ToolDefinition {
                        name: "rea.inspect_pe_imports".to_string(),
                        description: "Inspect PE import and delay-load tables".to_string(),
                        input_schema: json!({
                            "type": "object",
                            "properties": {
                                "path": { "type": "string" }
                            },
                            "required": ["path"]
                        }),
                    },
                    upstream_name: "rea".to_string(),
                    original_name: "inspect_pe_imports".to_string(),
                },
            ],
        );
        reg
    }

    #[test]
    fn names_lookup_matches_exact_and_unprefixed() {
        let reg = sample_registry();
        let out = search_tools_from_registry(
            &reg,
            &json!({ "names": ["open_binary", "rea.inspect_pe_imports", "missing_tool"] }),
        );
        assert!(!out.is_error);
        assert!(out.text.contains("### rea.open_binary [rea]"));
        assert!(out.text.contains("### rea.inspect_pe_imports [rea]"));
        assert!(out.text.contains("Not found: missing_tool"));
    }

    #[test]
    fn query_lookup_filters_by_upstream_and_ranks() {
        let reg = sample_registry();
        let out = search_tools_from_registry(
            &reg,
            &json!({ "upstream": "rea", "query": "PE import tables", "limit": 1 }),
        );
        assert!(!out.is_error);
        assert!(out.text.contains("### rea.inspect_pe_imports [rea]"));
        assert!(!out.text.contains("### rea.open_binary [rea]"));

        let none = search_tools_from_registry(
            &reg,
            &json!({ "upstream": "rea", "query": "zzz_nonexistent_token" }),
        );
        assert!(!none.is_error);
        assert!(none.text.contains("No matching tools found"));
    }
}
