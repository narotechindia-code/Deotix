use crate::state::{validate_upstream_url, AppState, APP_VERSION};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const COLAB_SCRIPT: &str = r#"# Run in your own Google Colab notebook cell:
!apt-get -qq update && apt-get -qq install -y zstd
!curl -fsSL https://ollama.com/install.sh | sh
!nohup ollama serve > /tmp/ollama.log 2>&1 &
!sleep 3 && ollama pull qwen2.5:3b
!wget -q https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64 -O /usr/local/bin/cloudflared && chmod +x /usr/local/bin/cloudflared
!nohup cloudflared tunnel --url http://127.0.0.1:11434 > /tmp/cf.log 2>&1 &
!sleep 5 && grep -o 'https://[a-zA-Z0-9.-]*\.trycloudflare\.com' /tmp/cf.log | head -n 1
# Pass the printed https://*.trycloudflare.com URL to Deotix MCP tool `deotix_set_upstream`."#;

pub async fn handle_rpc(state: &AppState, req: Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");

    // Notifications (no id) do not receive a JSON-RPC response
    let id = match id {
        Some(v) => v,
        None => return None,
    };

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "deotix-mcp", "version": APP_VERSION }
        })),
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "deotix_get_status",
                    "description": "Get Deotix local server status, connected Colab upstream URL, active model, and context settings.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "deotix_set_upstream",
                    "description": "Connect Deotix to the user's own Google Colab tunnel URL and optional API key.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "url": { "type": "string", "description": "HTTPS tunnel URL from the user's Google Colab notebook" },
                            "api_key": { "type": "string", "description": "Optional upstream bearer token" }
                        },
                        "required": ["url"]
                    }
                },
                {
                    "name": "deotix_list_models",
                    "description": "List models available on the user's connected Colab Ollama server.",
                    "inputSchema": { "type": "object", "properties": {} }
                },
                {
                    "name": "deotix_switch_model",
                    "description": "Set the active model on Deotix and unload other models on the Colab upstream.",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "model": { "type": "string" } },
                        "required": ["model"]
                    }
                },
                {
                    "name": "deotix_set_context",
                    "description": "Adjust real-time context window (num_ctx) and max_tokens on Deotix.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "num_ctx": { "type": "integer", "minimum": 512, "maximum": 131072 },
                            "max_tokens": { "type": "integer", "minimum": 0, "maximum": 32768 }
                        },
                        "required": ["num_ctx"]
                    }
                },
                {
                    "name": "deotix_get_colab_script",
                    "description": "Return the starter Colab shell commands for Ollama + quick tunnel so the user can launch their own upstream.",
                    "inputSchema": { "type": "object", "properties": {} }
                }
            ]
        })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(json!({}));
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            call_tool(state, name, args).await
        }
        _ => Err((-32601, format!("Method not found: {method}"))),
    };

    Some(match result {
        Ok(res) => json!({ "jsonrpc": "2.0", "id": id, "result": res }),
        Err((code, msg)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } }),
    })
}

async fn call_tool(state: &AppState, name: &str, args: Value) -> Result<Value, (i64, String)> {
    state.reload_from_disk().await;
    match name {
        "deotix_get_status" => {
            let st = state.inner.read().await;
            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": serde_json::to_string_pretty(&json!({
                        "version": APP_VERSION,
                        "local_endpoint": "http://127.0.0.1:8787/v1",
                        "upstream_url": st.upstream_url,
                        "active_model": st.active_model,
                        "keep_alive": st.keep_alive,
                        "config": st.config,
                        "device_count": st.devices.len()
                    })).unwrap_or_default()
                }]
            }))
        }
        "deotix_set_upstream" => {
            let raw = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let clean = validate_upstream_url(raw).map_err(|e| (-32602, e.to_string()))?;
            let key = args.get("api_key").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            {
                let mut st = state.inner.write().await;
                st.upstream_url = clean.clone();
                if !key.is_empty() || clean.is_empty() {
                    st.upstream_key = key;
                }
            }
            state.save().await;
            Ok(json!({
                "content": [{
                    "type": "text",
                    "text": if clean.is_empty() { "Upstream disconnected.".to_string() } else { format!("Upstream connected: {clean}") }
                }]
            }))
        }
        "deotix_list_models" => {
            let url = state.inner.read().await.upstream_url.clone();
            if url.is_empty() {
                return Ok(json!({ "content": [{ "type": "text", "text": "No upstream Colab URL configured. Call deotix_set_upstream first." }] }));
            }
            let r = state.http.get(format!("{url}/api/tags")).send().await.map_err(|_| (-32000, "Failed to reach upstream /api/tags".to_string()))?;
            let body: Value = r.json().await.map_err(|_| (-32000, "Invalid upstream response".to_string()))?;
            Ok(json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&body).unwrap_or_default() }] }))
        }
        "deotix_switch_model" => {
            let model = args.get("model").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if model.is_empty() {
                return Err((-32602, "model is required".to_string()));
            }
            {
                let mut st = state.inner.write().await;
                st.active_model = model.clone();
            }
            state.save().await;
            Ok(json!({ "content": [{ "type": "text", "text": format!("Active model set to {model}") }] }))
        }
        "deotix_set_context" => {
            let num_ctx = args.get("num_ctx").and_then(|v| v.as_u64()).unwrap_or(4096).clamp(512, 131072) as u32;
            let max_tokens = args.get("max_tokens").and_then(|v| v.as_u64()).unwrap_or(0).clamp(0, 32768) as u32;
            {
                let mut st = state.inner.write().await;
                st.config.num_ctx = num_ctx;
                st.config.max_tokens = max_tokens;
            }
            state.save().await;
            Ok(json!({ "content": [{ "type": "text", "text": format!("Updated num_ctx={num_ctx}, max_tokens={max_tokens}") }] }))
        }
        "deotix_get_colab_script" => Ok(json!({ "content": [{ "type": "text", "text": COLAB_SCRIPT }] })),
        _ => Err((-32602, format!("Unknown tool: {name}"))),
    }
}

pub async fn run_stdio(state: AppState) {
    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut reader = BufReader::new(stdin).lines();
    while let Ok(Some(line)) = reader.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(resp) = handle_rpc(&state, req).await {
            let mut out = serde_json::to_string(&resp).unwrap_or_default();
            out.push('\n');
            let _ = stdout.write_all(out.as_bytes()).await;
            let _ = stdout.flush().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::handle_rpc;
    use crate::state::AppState;
    use serde_json::json;

    #[tokio::test]
    async fn mcp_initialize_and_list_tools() {
        let st = AppState::load();
        let init = handle_rpc(&st, json!({"jsonrpc":"2.0","id":1,"method":"initialize"})).await.unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "deotix-mcp");
        let list = handle_rpc(&st, json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).await.unwrap();
        let tools = list["result"]["tools"].as_array().unwrap();
        assert!(tools.iter().any(|t| t["name"] == "deotix_set_upstream"));
    }
}
