use crate::mcp;
use crate::state::{now_epoch, now_hhmm, now_iso, validate_upstream_url, AppState, ChatLog, ChartPoint, DeviceRecord, APP_VERSION};
use crate::updater;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path as AxumPath, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use include_dir::{include_dir, Dir};
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::time::Instant;
use tower_http::cors::{Any, CorsLayer};

static WEBSITE_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../website");

async fn security_headers(req: axum::http::Request<axum::body::Body>, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert("X-Content-Type-Options", HeaderValue::from_static("nosniff"));
    h.insert("X-Frame-Options", HeaderValue::from_static("DENY"));
    h.insert("Referrer-Policy", HeaderValue::from_static("strict-origin-when-cross-origin"));
    h.insert("Permissions-Policy", HeaderValue::from_static("camera=(), microphone=(), geolocation=()"));
    h.insert(
        "Content-Security-Policy",
        HeaderValue::from_static("default-src 'self'; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src https://fonts.gstatic.com; img-src 'self' data:; connect-src 'self' https://api.github.com; frame-ancestors 'none'"),
    );
    res
}

fn content_type_for(path: &str) -> &'static str {
    if path.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if path.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".svg") {
        "image/svg+xml"
    } else {
        "application/octet-stream"
    }
}

async fn serve_static(path_opt: Option<AxumPath<String>>) -> Response {
    let raw = path_opt.map(|p| p.0).unwrap_or_default();
    let clean = raw.trim_start_matches('/');
    let target = if clean.is_empty() { "index.html" } else { clean };

    if let Some(file) = WEBSITE_DIR.get_file(target) {
        return (
            StatusCode::OK,
            [(header::CONTENT_TYPE, content_type_for(target))],
            file.contents(),
        )
            .into_response();
    }
    if let Some(not_found) = WEBSITE_DIR.get_file("404.html") {
        return (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            not_found.contents(),
        )
            .into_response();
    }
    (StatusCode::NOT_FOUND, "Not found").into_response()
}

async fn get_status(State(state): State<AppState>) -> Json<Value> {
    state.reload_from_disk().await;
    let snap = state.inner.read().await.clone();

    let mut upstream_online = false;
    let mut models_out: Vec<Value> = Vec::new();
    let mut loaded_names: Vec<String> = Vec::new();

    if !snap.upstream_url.is_empty() {
        if let Ok(r) = state.http.get(format!("{}/api/tags", snap.upstream_url)).send().await {
            if r.status().is_success() {
                upstream_online = true;
                if let Ok(j) = r.json::<Value>().await {
                    if let Some(arr) = j["models"].as_array() {
                        for m in arr {
                            let id = m["name"].as_str().unwrap_or("").to_string();
                            if !id.is_empty() {
                                models_out.push(json!({ "id": id, "name": id, "loaded": false }));
                            }
                        }
                    }
                }
            }
        }
        if upstream_online {
            if let Ok(r) = state.http.get(format!("{}/api/ps", snap.upstream_url)).send().await {
                if let Ok(j) = r.json::<Value>().await {
                    if let Some(arr) = j["models"].as_array() {
                        for m in arr {
                            if let Some(n) = m["name"].as_str() {
                                loaded_names.push(n.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    for m in &mut models_out {
        let id = m["id"].as_str().unwrap_or("");
        m["loaded"] = json!(loaded_names.iter().any(|x| x == id));
    }

    let up_sec = now_epoch().saturating_sub(state.start_epoch);
    let uptime = format!("{:02}:{:02}:{:02}", up_sec / 3600, (up_sec % 3600) / 60, up_sec % 60);
    let users = snap.devices.values().map(|d| d.ip_address.as_str()).collect::<std::collections::HashSet<_>>().len().max(1);

    Json(json!({
        "ok": true,
        "version": APP_VERSION,
        "mcp_online": true,
        "mcp_tools": 6,
        "upstream_url": snap.upstream_url,
        "upstream_online": upstream_online,
        "active": snap.active_model,
        "keep_alive": snap.keep_alive,
        "config": snap.config,
        "models": models_out,
        "kpis": {
            "users": users,
            "devices": snap.devices.len(),
            "tokens": snap.total_tokens,
            "models": models_out.len(),
            "uptime": uptime
        },
        "chart": snap.chart
    }))
}

#[derive(Deserialize)]
struct UpstreamReq {
    url: String,
    #[serde(default)]
    api_key: String,
}

async fn set_upstream(State(state): State<AppState>, Json(body): Json<UpstreamReq>) -> Response {
    let clean = match validate_upstream_url(&body.url) {
        Ok(u) => u,
        Err(e) => return (StatusCode::BAD_REQUEST, Json(json!({"ok": false, "error": e}))).into_response(),
    };
    {
        let mut st = state.inner.write().await;
        st.upstream_url = clean.clone();
        if !body.api_key.trim().is_empty() || clean.is_empty() {
            st.upstream_key = body.api_key.trim().to_string();
        }
    }
    state.save().await;
    Json(json!({ "ok": true, "upstream_url": clean })).into_response()
}

#[derive(Deserialize)]
struct SwitchReq {
    model: String,
}

async fn switch_model(State(state): State<AppState>, Json(body): Json<SwitchReq>) -> Response {
    let model = body.model.trim().to_string();
    if model.is_empty() {
        return (StatusCode::BAD_REQUEST, Json(json!({"ok": false, "error": "Model required."}))).into_response();
    }
    let upstream = {
        let mut st = state.inner.write().await;
        st.active_model = model.clone();
        st.upstream_url.clone()
    };
    state.save().await;

    if !upstream.is_empty() {
        let http = state.http.clone();
        let active_clone = model.clone();
        tokio::spawn(async move {
            if let Ok(r) = http.get(format!("{upstream}/api/ps")).send().await {
                if let Ok(j) = r.json::<Value>().await {
                    if let Some(arr) = j["models"].as_array() {
                        for m in arr {
                            if let Some(n) = m["name"].as_str() {
                                if n != active_clone {
                                    let _ = http.post(format!("{upstream}/api/generate")).json(&json!({"model": n, "prompt": "", "keep_alive": 0})).send().await;
                                }
                            }
                        }
                    }
                }
            }
            let _ = http.post(format!("{upstream}/api/generate")).json(&json!({"model": active_clone, "prompt": "", "keep_alive": "30m"})).send().await;
        });
    }
    Json(json!({ "ok": true, "active": model })).into_response()
}

#[derive(Deserialize)]
struct KeepAliveReq {
    enabled: bool,
}

async fn set_keepalive(State(state): State<AppState>, Json(body): Json<KeepAliveReq>) -> Json<Value> {
    {
        let mut st = state.inner.write().await;
        st.keep_alive = body.enabled;
    }
    state.save().await;
    Json(json!({ "ok": true, "keep_alive": body.enabled }))
}

#[derive(Deserialize)]
struct ConfigReq {
    num_ctx: u32,
    #[serde(default)]
    max_tokens: u32,
}

async fn set_config(State(state): State<AppState>, Json(body): Json<ConfigReq>) -> Json<Value> {
    let ctx = body.num_ctx.clamp(512, 131072);
    let max_tok = body.max_tokens.clamp(0, 32768);
    {
        let mut st = state.inner.write().await;
        st.config.num_ctx = ctx;
        st.config.max_tokens = max_tok;
    }
    state.save().await;
    Json(json!({ "ok": true, "config": { "num_ctx": ctx, "max_tokens": max_tok } }))
}

async fn list_devices(State(state): State<AppState>) -> Json<Value> {
    let st = state.inner.read().await;
    let mut items: Vec<_> = st.devices.values().cloned().collect();
    items.sort_by(|a, b| b.last_active.cmp(&a.last_active));
    Json(json!({ "ok": true, "devices": items }))
}

#[derive(Deserialize)]
struct DevicePatchReq {
    device_id: String,
    custom_name: Option<String>,
    blocked: Option<bool>,
    token_limit: Option<u64>,
}

async fn update_device(State(state): State<AppState>, Json(body): Json<DevicePatchReq>) -> Response {
    let mut found = false;
    {
        let mut st = state.inner.write().await;
        if let Some(d) = st.devices.get_mut(&body.device_id) {
            found = true;
            if let Some(name) = body.custom_name {
                d.custom_name = name.trim().chars().take(60).collect();
            }
            if let Some(blk) = body.blocked {
                d.blocked = blk;
            }
            if let Some(lim) = body.token_limit {
                d.token_limit = lim;
            }
        }
    }
    if !found {
        return (StatusCode::NOT_FOUND, Json(json!({"ok": false, "error": "Device not found."}))).into_response();
    }
    state.save().await;
    Json(json!({ "ok": true })).into_response()
}

async fn updater_check(State(state): State<AppState>) -> Response {
    match updater::check_latest_release(&state.http).await {
        Ok(res) => Json(res).into_response(),
        Err(e) => (StatusCode::OK, Json(json!({"ok": false, "error": e}))).into_response(),
    }
}

async fn updater_install(State(state): State<AppState>) -> Response {
    match updater::check_latest_release(&state.http).await {
        Ok(res) if res.update_available => match updater::download_and_launch(&state.http, &res.download_url, &res.asset_name).await {
            Ok(()) => Json(json!({ "ok": true, "message": "Installer launched." })).into_response(),
            Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({"ok": false, "error": e}))).into_response(),
        },
        Ok(_) => Json(json!({ "ok": false, "error": "Already up to date." })).into_response(),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({"ok": false, "error": e}))).into_response(),
    }
}

async fn mcp_info() -> Json<Value> {
    Json(json!({
        "ok": true,
        "name": "deotix-mcp",
        "version": APP_VERSION,
        "protocol": "2024-11-05",
        "transport": ["stdio (--mcp)", "http-jsonrpc (POST /mcp)"],
        "tools_count": 6
    }))
}

async fn mcp_http(State(state): State<AppState>, Json(body): Json<Value>) -> Response {
    match mcp::handle_rpc(&state, body).await {
        Some(res) => Json(res).into_response(),
        None => StatusCode::NO_CONTENT.into_response(),
    }
}

async fn openai_proxy(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    AxumPath(path): AxumPath<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let ip = addr.ip().to_string();
    let ua = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("Unknown").to_string();
    let dev_id = headers
        .get("x-device-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{ip}::{}", ua.chars().take(28).collect::<String>()));

    let (upstream, upstream_key, active_model, cfg) = {
        let st = state.inner.read().await;
        if let Some(d) = st.devices.get(&dev_id) {
            if d.blocked {
                return (StatusCode::FORBIDDEN, Json(json!({"error": {"message": "Device blocked by administrator."}}))).into_response();
            }
            if d.token_limit > 0 && d.total_tokens >= d.token_limit {
                return (StatusCode::TOO_MANY_REQUESTS, Json(json!({"error": {"message": "Device token limit reached."}}))).into_response();
            }
        }
        (st.upstream_url.clone(), st.upstream_key.clone(), st.active_model.clone(), st.config.clone())
    };

    if upstream.is_empty() {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"error": {"message": "No Colab upstream connected. Configure one in Labs or via MCP."}}))).into_response();
    }

    let t0 = Instant::now();
    let mut model_used = active_model.clone();
    let mut prompt_txt = String::new();
    let mut forward_body = body.to_vec();

    if method == Method::POST && !body.is_empty() {
        if let Ok(mut payload) = serde_json::from_slice::<Value>(&body) {
            let req_m = payload["model"].as_str().unwrap_or("").trim();
            if req_m.is_empty() || matches!(req_m, "deotix" | "auto" | "default") {
                if !active_model.is_empty() {
                    payload["model"] = json!(active_model);
                }
            } else {
                model_used = req_m.to_string();
            }
            if !payload["options"].is_object() {
                payload["options"] = json!({});
            }
            payload["options"]["num_ctx"] = json!(cfg.num_ctx);
            if cfg.max_tokens > 0 && payload.get("max_tokens").is_none() {
                payload["max_tokens"] = json!(cfg.max_tokens);
            }
            if let Some(msgs) = payload["messages"].as_array() {
                if let Some(last) = msgs.last() {
                    prompt_txt = last["content"].as_str().unwrap_or("").chars().take(300).collect();
                }
            }
            if let Ok(v) = serde_json::to_vec(&payload) {
                forward_body = v;
            }
        }
    }

    let target = format!("{upstream}/v1/{path}");
    let mut req_builder = state.http.request(reqwest::Method::from_bytes(method.as_str().as_bytes()).unwrap_or(reqwest::Method::POST), &target);
    if !upstream_key.is_empty() {
        req_builder = req_builder.bearer_auth(upstream_key);
    }
    if !forward_body.is_empty() {
        req_builder = req_builder.header("Content-Type", "application/json").body(forward_body);
    }

    match req_builder.send().await {
        Ok(resp) => {
            let status = StatusCode::from_u16(resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
            let txt = resp.text().await.unwrap_or_default();
            let ms = t0.elapsed().as_millis() as u64;

            let (mut tok_in, mut tok_out, mut out_txt) = (0u64, 0u64, String::new());
            if let Ok(j) = serde_json::from_str::<Value>(&txt) {
                tok_in = j["usage"]["prompt_tokens"].as_u64().unwrap_or(0);
                tok_out = j["usage"]["completion_tokens"].as_u64().unwrap_or(0);
                out_txt = j["choices"][0]["message"]["content"].as_str().unwrap_or("").chars().take(500).collect();
            }

            {
                let mut st = state.inner.write().await;
                let added = tok_in + tok_out;
                st.total_tokens += added;
                let bucket = now_hhmm();
                if st.chart.last().map(|c| c.t == bucket).unwrap_or(false) {
                    if let Some(last) = st.chart.last_mut() {
                        last.tokens += added;
                        last.requests += 1;
                    }
                } else {
                    st.chart.push(ChartPoint { t: bucket, tokens: added, requests: 1 });
                    if st.chart.len() > 24 {
                        st.chart.remove(0);
                    }
                }

                let now = now_iso();
                let entry = st.devices.entry(dev_id.clone()).or_insert_with(|| DeviceRecord {
                    device_id: dev_id,
                    custom_name: String::new(),
                    device_name: "Local / Client".to_string(),
                    blocked: false,
                    token_limit: 0,
                    ip_address: ip,
                    first_connected: now.clone(),
                    last_active: now.clone(),
                    total_requests: 0,
                    last_model_used: model_used.clone(),
                    total_input_tokens: 0,
                    total_output_tokens: 0,
                    total_tokens: 0,
                    user_agent: ua,
                    chat_logs: Vec::new(),
                });
                entry.last_active = now.clone();
                entry.total_requests += 1;
                entry.total_input_tokens += tok_in;
                entry.total_output_tokens += tok_out;
                entry.total_tokens += added;
                entry.last_model_used = model_used.clone();
                if !prompt_txt.is_empty() || !out_txt.is_empty() {
                    entry.chat_logs.insert(0, ChatLog {
                        timestamp: now,
                        model: model_used,
                        input_tokens: tok_in,
                        output_tokens: tok_out,
                        latency_ms: ms,
                        prompt: prompt_txt,
                        output: out_txt,
                    });
                    entry.chat_logs.truncate(30);
                }
            }
            state.save().await;

            (status, [(header::CONTENT_TYPE, "application/json")], txt).into_response()
        }
        Err(_) => (StatusCode::BAD_GATEWAY, Json(json!({"error": {"message": "Upstream Colab server is unreachable."}}))).into_response(),
    }
}

pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any);
    Router::new()
        .route("/", get(|| async { serve_static(None).await }))
        .route("/api/status", get(get_status))
        .route("/api/upstream", post(set_upstream))
        .route("/api/switch", post(switch_model))
        .route("/api/keepalive", post(set_keepalive))
        .route("/api/config", post(set_config))
        .route("/api/devices", get(list_devices))
        .route("/api/devices/update", post(update_device))
        .route("/api/updater/check", get(updater_check))
        .route("/api/updater/install", post(updater_install))
        .route("/mcp", get(mcp_info).post(mcp_http))
        .route("/v1/*path", any(openai_proxy))
        .route("/*path", get(serve_static))
        .layer(cors)
        .layer(middleware::from_fn(security_headers))
        .with_state(state)
}

pub async fn start_server(state: AppState) {
    let port: u16 = std::env::var("DEOTIX_PORT").ok().and_then(|s| s.parse().ok()).unwrap_or(8787);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(_) => return,
    };

    // Background keep-alive loop
    let bg = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(240)).await;
            let (enabled, upstream, model) = {
                let st = bg.inner.read().await;
                (st.keep_alive, st.upstream_url.clone(), st.active_model.clone())
            };
            if enabled && !upstream.is_empty() && !model.is_empty() {
                let _ = bg.http.post(format!("{upstream}/api/generate")).json(&json!({"model": model, "prompt": "", "keep_alive": "30m"})).send().await;
            }
        }
    });

    let _ = axum::serve(listener, build_router(state).into_make_service_with_connect_info::<SocketAddr>()).await;
}
