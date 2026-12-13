use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path as AxumPath, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use qrcode::render::svg;
use qrcode::QrCode;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::oneshot;

use crate::core::module::{Module, ModuleCtx, ModuleHandle};

const MAX_PIN_ATTEMPTS: u32 = 5;
const MAX_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
const SESSION_TTL_SECS: u64 = 600;

#[derive(Debug, Clone, Serialize)]
pub struct TransferInfo {
    pub active: bool,
    pub url: String,
    pub qr_svg: String,
    pub receive_dir: String,
    pub pin_required: bool,
    pub warning: String,
}

struct SharedFile {
    name: String,
    path: PathBuf,
}

#[derive(Clone)]
struct ServerState {
    token: String,
    pin: Option<String>,
    wrong_attempts: Arc<AtomicU32>,
    locked: Arc<AtomicBool>,
    receive_dir: PathBuf,
    shared_files: Arc<Vec<SharedFile>>,
}

struct ActiveSession {
    info: TransferInfo,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

#[derive(Clone, Default)]
pub struct TransferEngine {
    session: Arc<Mutex<Option<ActiveSession>>>,
}

impl TransferEngine {
    pub fn stop(&self) {
        let mut guard = match self.session.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if let Some(mut sess) = guard.take() {
            if let Some(tx) = sess.shutdown_tx.take() {
                let _ = tx.send(());
            }
        }
    }

    pub fn info(&self) -> Option<TransferInfo> {
        let guard = match self.session.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.as_ref().map(|s| s.info.clone())
    }

    pub async fn start_session(
        &self,
        pin: Option<String>,
        share_paths: Vec<String>,
        receive_dir: PathBuf,
    ) -> anyhow::Result<TransferInfo> {
        self.stop();
        std::fs::create_dir_all(&receive_dir)?;

        let clean_pin = pin.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
        let token = generate_token();
        let mut shared_files = Vec::new();
        for p in share_paths {
            let pb = PathBuf::from(&p);
            if pb.is_file() {
                let name = pb
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "file".to_string());
                shared_files.push(SharedFile { name, path: pb });
            }
        }

        let state = ServerState {
            token: token.clone(),
            pin: clean_pin.clone(),
            wrong_attempts: Arc::new(AtomicU32::new(0)),
            locked: Arc::new(AtomicBool::new(false)),
            receive_dir: receive_dir.clone(),
            shared_files: Arc::new(shared_files),
        };

        let listener = tokio::net::TcpListener::bind("0.0.0.0:0").await?;
        let port = listener.local_addr()?.port();
        let lan_ip = detect_lan_ip();
        let url = format!("http://{lan_ip}:{port}/t/{token}/");
        let qr_svg = render_qr_svg(&url)?;

        let app = build_router(state);
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

        tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = shutdown_rx.await;
                })
                .await;
        });

        // Auto-stop after 10 minutes (architecture.md section 10).
        let engine_timeout = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(SESSION_TTL_SECS)).await;
            engine_timeout.stop();
        });

        let info = TransferInfo {
            active: true,
            url,
            qr_svg,
            receive_dir: receive_dir.to_string_lossy().to_string(),
            pin_required: clean_pin.is_some(),
            warning:
                "Plain HTTP transfer: use on trusted Wi-Fi only. Stops automatically in 10 minutes."
                    .to_string(),
        };

        let mut guard = match self.session.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        *guard = Some(ActiveSession {
            info: info.clone(),
            shutdown_tx: Some(shutdown_tx),
        });

        Ok(info)
    }
}

fn build_router(state: ServerState) -> Router {
    Router::new()
        .route("/t/{token}/", get(handle_index))
        .route("/t/{token}/upload", post(handle_upload))
        .route("/t/{token}/download/{index}", get(handle_download))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES))
        .with_state(state)
}

#[derive(Deserialize)]
struct AuthQuery {
    pin: Option<String>,
    name: Option<String>,
}

fn check_auth(
    state: &ServerState,
    token: &str,
    headers: &HeaderMap,
    query: &AuthQuery,
) -> Result<(), Response> {
    if token != state.token {
        return Err((StatusCode::NOT_FOUND, "Invalid transfer link").into_response());
    }
    if state.locked.load(Ordering::SeqCst) {
        return Err((
            StatusCode::FORBIDDEN,
            "Locked after too many wrong PIN attempts",
        )
            .into_response());
    }
    if let Some(ref expected_pin) = state.pin {
        let supplied = headers
            .get("x-gexi-pin")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .or_else(|| query.pin.clone())
            .unwrap_or_default();

        if &supplied != expected_pin {
            let attempts = state.wrong_attempts.fetch_add(1, Ordering::SeqCst) + 1;
            if attempts >= MAX_PIN_ATTEMPTS {
                state.locked.store(true, Ordering::SeqCst);
                return Err((StatusCode::FORBIDDEN, "Too many wrong PIN attempts").into_response());
            }
            return Err((StatusCode::UNAUTHORIZED, "Invalid PIN").into_response());
        }
    }
    Ok(())
}

/// Validates and sanitises an uploaded filename, rejecting path traversal (`..`, `/`, `\`, NUL).
pub fn sanitize_filename(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains("..")
    {
        anyhow::bail!("Unsafe filename rejected");
    }
    let clean: String = trimmed
        .chars()
        .map(|c| if c.is_control() { '_' } else { c })
        .collect();
    if clean.is_empty() || clean == "." || clean == ".." {
        anyhow::bail!("Unsafe filename rejected");
    }
    Ok(clean)
}

async fn handle_index(
    State(state): State<ServerState>,
    AxumPath(token): AxumPath<String>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response {
    if token != state.token {
        return (StatusCode::NOT_FOUND, "Invalid transfer link").into_response();
    }
    // If PIN is required and not yet supplied in query, serve a simple PIN prompt + upload/download page.
    let links: String = state
        .shared_files
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let pin_qs = query
                .pin
                .as_deref()
                .map(|p| format!("?pin={p}"))
                .unwrap_or_default();
            format!(
                "<li><a href=\"/t/{}/download/{}{}\">{}</a></li>",
                state.token, i, pin_qs, f.name
            )
        })
        .collect();

    if state.pin.is_some() && query.pin.is_none() && !headers.contains_key("x-gexi-pin") {
        let html = "<!doctype html><html><body style='font-family:sans-serif;padding:24px;background:#0b0b0d;color:#f4f4f5'>\
            <h2>Gexi Transfer</h2>\
            <form method='get'><input name='pin' type='password' placeholder='Enter PIN' /> <button>Unlock</button></form>\
            </body></html>"
            .to_string();
        return Html(html).into_response();
    }

    if let Err(resp) = check_auth(&state, &token, &headers, &query) {
        return resp;
    }

    let pin_val = query.pin.unwrap_or_default();
    let html = format!(
        "<!doctype html><html><body style='font-family:sans-serif;padding:24px;background:#0b0b0d;color:#f4f4f5'>\
        <h2>Gexi Transfer</h2>\
        <p>Send a file to this PC:</p>\
        <input id='f' type='file' />\
        <button onclick='send()'>Send</button>\
        <p id='msg'></p>\
        <h3>Files from PC</h3><ul>{links}</ul>\
        <script>\
        async function send(){{\
          const f=document.getElementById('f').files[0]; if(!f)return;\
          const r=await fetch('/t/{}/upload?name='+encodeURIComponent(f.name)+'&pin='+encodeURIComponent('{pin_val}'),{{method:'POST',body:f}});\
          document.getElementById('msg').textContent=await r.text();\
        }}\
        </script></body></html>",
        state.token
    );
    Html(html).into_response()
}

async fn handle_upload(
    State(state): State<ServerState>,
    AxumPath(token): AxumPath<String>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
    body: Bytes,
) -> Response {
    if let Err(resp) = check_auth(&state, &token, &headers, &query) {
        return resp;
    }
    if body.len() > MAX_UPLOAD_BYTES {
        return (StatusCode::PAYLOAD_TOO_LARGE, "File exceeds 50 MB limit").into_response();
    }
    let raw_name = query.name.as_deref().unwrap_or("");
    let Ok(safe_name) = sanitize_filename(raw_name) else {
        return (StatusCode::BAD_REQUEST, "Invalid filename").into_response();
    };
    let dest = state.receive_dir.join(&safe_name);
    if !dest.starts_with(&state.receive_dir) {
        return (StatusCode::BAD_REQUEST, "Invalid path").into_response();
    }
    if let Err(err) = std::fs::write(&dest, &body) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to save file: {err}"),
        )
            .into_response();
    }
    (StatusCode::OK, format!("Saved {safe_name}")).into_response()
}

async fn handle_download(
    State(state): State<ServerState>,
    AxumPath((token, index)): AxumPath<(String, usize)>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response {
    if let Err(resp) = check_auth(&state, &token, &headers, &query) {
        return resp;
    }
    let Some(file) = state.shared_files.get(index) else {
        return (StatusCode::NOT_FOUND, "File not found").into_response();
    };
    match std::fs::read(&file.path) {
        Ok(bytes) => {
            let mut resp_headers = HeaderMap::new();
            if let Ok(val) = format!("attachment; filename=\"{}\"", file.name).parse() {
                resp_headers.insert(axum::http::header::CONTENT_DISPOSITION, val);
            }
            (StatusCode::OK, resp_headers, bytes).into_response()
        }
        Err(_) => (StatusCode::NOT_FOUND, "File unavailable").into_response(),
    }
}

fn generate_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = u128::from(std::process::id());
    let mixed = nanos ^ (pid << 64) ^ 0x9E37_79B9_7F4A_7C15_u128;
    format!("{:016x}", (mixed as u64))
}

fn detect_lan_ip() -> IpAddr {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("192.0.2.1:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip();
            }
        }
    }
    IpAddr::from([127, 0, 0, 1])
}

fn render_qr_svg(url: &str) -> anyhow::Result<String> {
    let code = QrCode::new(url.as_bytes())?;
    let svg_str = code
        .render::<svg::Color>()
        .min_dimensions(160, 160)
        .dark_color(svg::Color("#f4f4f5"))
        .light_color(svg::Color("#17171b"))
        .build();
    Ok(svg_str)
}

pub fn default_receive_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Gexi")
        .join("Received")
}

pub struct TransferModule {
    pub engine: TransferEngine,
}

impl Module for TransferModule {
    fn id(&self) -> &'static str {
        "transfer"
    }

    fn name(&self) -> &'static str {
        "Transfer"
    }

    fn description(&self) -> &'static str {
        "Local Wi-Fi QR file transfer with optional PIN"
    }

    fn start(&self, _ctx: ModuleCtx) -> anyhow::Result<ModuleHandle> {
        let mut handle = ModuleHandle::new();
        let engine = self.engine.clone();
        struct StopOnDrop(TransferEngine);
        impl Drop for StopOnDrop {
            fn drop(&mut self) {
                self.0.stop();
            }
        }
        handle.push_resource(StopOnDrop(engine));
        Ok(handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_traversal_is_rejected() {
        assert!(sanitize_filename("../secret.txt").is_err());
        assert!(sanitize_filename("..\\secret.txt").is_err());
        assert!(sanitize_filename("sub/file.txt").is_err());
        assert!(sanitize_filename("sub\\file.txt").is_err());
        assert!(sanitize_filename("..").is_err());
        assert!(sanitize_filename(".").is_err());
        assert!(sanitize_filename("bad\0name.txt").is_err());
        assert!(sanitize_filename("").is_err());

        assert_eq!(
            sanitize_filename("photo_01.png").expect("valid name"),
            "photo_01.png"
        );
    }

    #[tokio::test]
    async fn wrong_pin_locks_after_limit_and_port_closes_on_stop() {
        let dir = std::env::temp_dir().join(format!("gexi_transfer_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        let engine = TransferEngine::default();
        let info = engine
            .start_session(Some("4242".to_string()), vec![], dir.clone())
            .await
            .expect("start_session");
        assert!(info.active);

        // Extract port and token from info.url (http://<ip>:<port>/t/<token>/)
        let parsed = reqwest::Url::parse(&info.url).expect("valid url");
        let port = parsed.port().expect("port");
        let base = format!(
            "http://127.0.0.1:{port}{}",
            parsed.path().trim_end_matches('/')
        );

        let client = reqwest::Client::new();

        // Path traversal with valid PIN -> 400 Bad Request
        let trav = client
            .post(format!("{base}/upload?name=../evil.txt&pin=4242"))
            .body("bad")
            .send()
            .await
            .expect("trav resp");
        assert_eq!(trav.status(), reqwest::StatusCode::BAD_REQUEST);

        // 4 wrong attempts -> 401; 5th -> 403 (locked)
        for attempt in 1..=5 {
            let resp = client
                .post(format!("{base}/upload?name=test.txt&pin=0000"))
                .body("hello")
                .send()
                .await
                .expect("pin resp");
            if attempt < 5 {
                assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
            } else {
                assert_eq!(resp.status(), reqwest::StatusCode::FORBIDDEN);
            }
        }

        // Even the correct PIN is rejected once locked.
        let locked_resp = client
            .post(format!("{base}/upload?name=test.txt&pin=4242"))
            .body("hello")
            .send()
            .await
            .expect("locked resp");
        assert_eq!(locked_resp.status(), reqwest::StatusCode::FORBIDDEN);

        // Stopping closes the listening port.
        engine.stop();
        assert!(engine.info().is_none());
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let closed_res = client.get(format!("{base}/")).send().await;
        assert!(closed_res.is_err(), "port must be closed after stop");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
