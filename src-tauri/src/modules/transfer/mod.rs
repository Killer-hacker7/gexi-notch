use axum::body::Body;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use qrcode::render::svg;
use qrcode::QrCode;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use sysinfo::Networks;
use tokio::sync::oneshot;

use crate::core::module::{Module, ModuleCtx, ModuleHandle};

const MAX_PIN_ATTEMPTS_PER_IP: u32 = 5;
const MAX_LOCKED_IPS_FOR_SESSION: usize = 3;
const MAX_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
const SESSION_TTL_SECS: u64 = 600;
const PORT_RANGE_START: u16 = 38420;
const PORT_RANGE_END: u16 = 38440;
const AUTH_COOKIE_NAME: &str = "gexi_transfer_auth";

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, Serialize)]
pub struct TransferInfo {
    pub active: bool,
    pub url: String,
    pub alternate_urls: Vec<String>,
    pub qr_svg: String,
    pub receive_dir: String,
    pub pin_required: bool,
    pub locked: bool,
    pub share_count: usize,
    pub received_files: Vec<String>,
    pub warning: String,
}

struct SharedFile {
    name: String,
    path: PathBuf,
}

pub type OnReceivedFn = Arc<dyn Fn(String) + Send + Sync>;
pub type OnLockedFn = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
struct ServerState {
    token: String,
    pin: Option<String>,
    cookie_secret: String,
    attempts_by_ip: Arc<Mutex<HashMap<IpAddr, u32>>>,
    locked_ips: Arc<Mutex<HashSet<IpAddr>>>,
    session_locked: Arc<AtomicBool>,
    receive_dir: PathBuf,
    shared_files: Arc<Vec<SharedFile>>,
    received_files: Arc<Mutex<Vec<String>>>,
    on_received: Option<OnReceivedFn>,
    on_locked: Option<OnLockedFn>,
}

struct ActiveSession {
    info: TransferInfo,
    received_files: Arc<Mutex<Vec<String>>>,
    session_locked: Arc<AtomicBool>,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

#[derive(Clone, Default)]
pub struct TransferEngine {
    session: Arc<Mutex<Option<ActiveSession>>>,
    on_received: Arc<Mutex<Option<OnReceivedFn>>>,
    on_locked: Arc<Mutex<Option<OnLockedFn>>>,
}

impl TransferEngine {
    pub fn set_on_received(&self, cb: OnReceivedFn) {
        let mut guard = match self.on_received.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        *guard = Some(cb);
    }

    pub fn set_on_locked(&self, cb: OnLockedFn) {
        let mut guard = match self.on_locked.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        *guard = Some(cb);
    }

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
        guard.as_ref().map(|s| {
            let mut info = s.info.clone();
            info.locked = s.session_locked.load(Ordering::SeqCst);
            if let Ok(rec) = s.received_files.lock() {
                info.received_files = rec.clone();
            }
            info
        })
    }

    pub fn select_url(&self, next_url: &str) -> anyhow::Result<TransferInfo> {
        let mut guard = match self.session.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        let Some(sess) = guard.as_mut() else {
            anyhow::bail!("No active transfer session");
        };
        if !sess.info.alternate_urls.iter().any(|u| u == next_url) && sess.info.url != next_url {
            anyhow::bail!("Unknown transfer URL");
        }
        sess.info.qr_svg = render_qr_svg(next_url)?;
        sess.info.url = next_url.to_string();
        let mut info = sess.info.clone();
        info.locked = sess.session_locked.load(Ordering::SeqCst);
        if let Ok(rec) = sess.received_files.lock() {
            info.received_files = rec.clone();
        }
        Ok(info)
    }

    pub async fn start_session(
        &self,
        pin: Option<String>,
        share_paths: Vec<String>,
        receive_dir: PathBuf,
    ) -> anyhow::Result<TransferInfo> {
        self.stop();
        tokio::fs::create_dir_all(&receive_dir).await?;

        let clean_pin = pin.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
        let token = generate_token()?;
        let cookie_secret = generate_token()?;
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
        let share_count = shared_files.len();
        let received_files = Arc::new(Mutex::new(Vec::new()));
        let session_locked = Arc::new(AtomicBool::new(false));
        let on_received = self.on_received.lock().ok().and_then(|g| g.clone());
        let on_locked = self.on_locked.lock().ok().and_then(|g| g.clone());

        let state = ServerState {
            token: token.clone(),
            pin: clean_pin.clone(),
            cookie_secret,
            attempts_by_ip: Arc::new(Mutex::new(HashMap::new())),
            locked_ips: Arc::new(Mutex::new(HashSet::new())),
            session_locked: Arc::clone(&session_locked),
            receive_dir: receive_dir.clone(),
            shared_files: Arc::new(shared_files),
            received_files: Arc::clone(&received_files),
            on_received,
            on_locked,
        };

        let listener = bind_transfer_listener().await?;
        let port = listener.local_addr()?.port();
        let ips = detect_lan_ips();
        let urls: Vec<String> = ips
            .into_iter()
            .map(|ip| format!("http://{ip}:{port}/t/{token}/"))
            .collect();
        let url = urls
            .first()
            .cloned()
            .unwrap_or_else(|| format!("http://127.0.0.1:{port}/t/{token}/"));
        let qr_svg = render_qr_svg(&url)?;

        let app = build_router(state);
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

        tokio::spawn(async move {
            let _ = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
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
            alternate_urls: urls,
            qr_svg,
            receive_dir: receive_dir.to_string_lossy().to_string(),
            pin_required: clean_pin.is_some(),
            locked: false,
            share_count,
            received_files: Vec::new(),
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
            received_files,
            session_locked,
            shutdown_tx: Some(shutdown_tx),
        });

        Ok(info)
    }
}

async fn bind_transfer_listener() -> anyhow::Result<tokio::net::TcpListener> {
    for port in PORT_RANGE_START..=PORT_RANGE_END {
        if let Ok(listener) = tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
            return Ok(listener);
        }
    }
    Ok(tokio::net::TcpListener::bind("0.0.0.0:0").await?)
}

fn build_router(state: ServerState) -> Router {
    Router::new()
        .route("/t/{token}/", get(handle_index))
        .route("/t/{token}/ping", get(handle_ping))
        .route("/t/{token}/unlock", post(handle_unlock))
        .route("/t/{token}/upload", post(handle_upload))
        .route("/t/{token}/download/{index}", get(handle_download))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES))
        .with_state(state)
}

#[derive(Deserialize)]
struct UploadQuery {
    name: Option<String>,
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let max_len = ab.len().max(bb.len());
    let mut diff: u8 = if ab.len() == bb.len() { 0 } else { 1 };
    for i in 0..max_len {
        let x = ab.get(i).copied().unwrap_or(0);
        let y = bb.get(i).copied().unwrap_or(0);
        diff |= x ^ y;
    }
    diff == 0
}

fn extract_auth_cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let cookie_hdr = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie_hdr.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                return Some(v.trim());
            }
        }
    }
    None
}

fn record_failed_attempt(state: &ServerState, client_ip: IpAddr) -> bool {
    let mut attempts_guard = match state.attempts_by_ip.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let count = attempts_guard.entry(client_ip).or_insert(0);
    *count += 1;
    let ip_locked = *count >= MAX_PIN_ATTEMPTS_PER_IP;
    drop(attempts_guard);

    if ip_locked {
        let mut locked_guard = match state.locked_ips.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        locked_guard.insert(client_ip);
        if locked_guard.len() >= MAX_LOCKED_IPS_FOR_SESSION
            && !state.session_locked.swap(true, Ordering::SeqCst)
        {
            if let Some(ref cb) = state.on_locked {
                cb();
            }
        }
    }
    ip_locked
}

fn is_ip_or_session_locked(state: &ServerState, client_ip: IpAddr) -> bool {
    if state.session_locked.load(Ordering::SeqCst) {
        return true;
    }
    let guard = match state.locked_ips.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    guard.contains(&client_ip)
}

fn check_auth(
    state: &ServerState,
    token: &str,
    headers: &HeaderMap,
    client_ip: IpAddr,
) -> Result<(), Response> {
    if !constant_time_eq(token, &state.token) {
        return Err((StatusCode::NOT_FOUND, "Invalid transfer link").into_response());
    }
    if is_ip_or_session_locked(state, client_ip) {
        return Err((
            StatusCode::FORBIDDEN,
            "Locked after too many wrong PIN attempts",
        )
            .into_response());
    }
    if let Some(ref expected_pin) = state.pin {
        if let Some(cookie_val) = extract_auth_cookie(headers, AUTH_COOKIE_NAME) {
            if constant_time_eq(cookie_val, &state.cookie_secret) {
                return Ok(());
            }
        }
        let supplied = headers
            .get("x-gexi-pin")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if supplied.is_empty() || !constant_time_eq(supplied, expected_pin) {
            let ip_locked = record_failed_attempt(state, client_ip);
            if ip_locked {
                return Err((StatusCode::FORBIDDEN, "Too many wrong PIN attempts").into_response());
            }
            return Err((StatusCode::UNAUTHORIZED, "Invalid PIN").into_response());
        }
    }
    Ok(())
}

fn html_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn sanitize_content_disposition_filename(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '"' | '\\' => '_',
            _ => c,
        })
        .collect()
}

/// Validates and sanitises an uploaded filename:
/// - Rejects `/`, `\`, NUL, empty names, `.` / `..` components, and Windows reserved names (`CON`, `NUL`, `COM1`, ...).
/// - Allows legitimate multi-dot names like `trip..jpg`.
/// - Strips Windows-invalid characters (`< > : " | ? *`) and control characters.
pub fn sanitize_filename(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed == "."
        || trimmed == ".."
    {
        anyhow::bail!("Unsafe filename rejected");
    }

    let clean: String = trimmed
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .map(|c| if c.is_control() { '_' } else { c })
        .collect();
    let clean = clean.trim().trim_end_matches('.').to_string();
    if clean.is_empty() || clean == "." || clean == ".." {
        anyhow::bail!("Unsafe filename rejected");
    }

    let stem = Path::new(&clean)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&clean)
        .to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.iter().any(|&res| res == stem) {
        anyhow::bail!("Reserved filename rejected");
    }

    Ok(clean)
}

async fn handle_ping(
    State(state): State<ServerState>,
    AxumPath(token): AxumPath<String>,
) -> Response {
    if !constant_time_eq(&token, &state.token) {
        return (StatusCode::NOT_FOUND, "Invalid transfer link").into_response();
    }
    (StatusCode::OK, "ok").into_response()
}

async fn handle_unlock(
    State(state): State<ServerState>,
    AxumPath(token): AxumPath<String>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !constant_time_eq(&token, &state.token) {
        return (StatusCode::NOT_FOUND, "Invalid transfer link").into_response();
    }
    let client_ip = addr.ip();
    if is_ip_or_session_locked(&state, client_ip) {
        return (
            StatusCode::FORBIDDEN,
            "Locked after too many wrong PIN attempts",
        )
            .into_response();
    }
    if let Some(ref expected_pin) = state.pin {
        let supplied = headers
            .get("x-gexi-pin")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if supplied.is_empty() || !constant_time_eq(supplied, expected_pin) {
            let ip_locked = record_failed_attempt(&state, client_ip);
            if ip_locked {
                return (StatusCode::FORBIDDEN, "Too many wrong PIN attempts").into_response();
            }
            return (StatusCode::UNAUTHORIZED, "Invalid PIN").into_response();
        }
    }
    let mut resp_headers = HeaderMap::new();
    let cookie = format!(
        "{AUTH_COOKIE_NAME}={}; HttpOnly; SameSite=Strict; Path=/t/{}/; Max-Age={SESSION_TTL_SECS}",
        state.cookie_secret, state.token
    );
    if let Ok(val) = cookie.parse() {
        resp_headers.insert(header::SET_COOKIE, val);
    }
    (StatusCode::OK, resp_headers, "Unlocked").into_response()
}

async fn handle_index(
    State(state): State<ServerState>,
    AxumPath(token): AxumPath<String>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !constant_time_eq(&token, &state.token) {
        return (StatusCode::NOT_FOUND, "Invalid transfer link").into_response();
    }
    let client_ip = addr.ip();
    if is_ip_or_session_locked(&state, client_ip) {
        return (
            StatusCode::FORBIDDEN,
            "Locked after too many wrong PIN attempts",
        )
            .into_response();
    }

    let authed = match state.pin {
        None => true,
        Some(ref expected_pin) => {
            let cookie_ok = extract_auth_cookie(&headers, AUTH_COOKIE_NAME)
                .is_some_and(|v| constant_time_eq(v, &state.cookie_secret));
            let hdr_ok = headers
                .get("x-gexi-pin")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| constant_time_eq(v, expected_pin));
            cookie_ok || hdr_ok
        }
    };

    if !authed {
        let safe_token = html_escape(&state.token);
        let html = format!(
            "<!doctype html><html><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'>\
            <title>Gexi Transfer</title></head>\
            <body style='font-family:-apple-system,Segoe UI,sans-serif;padding:24px;max-width:420px;margin:0 auto;background:#0e0e12;color:#f5f5f7'>\
            <h2 style='margin:0 0 12px'>Gexi Transfer</h2>\
            <p style='color:#a8a8b3;font-size:14px'>Enter the PIN shown on your PC:</p>\
            <form id='f' style='display:flex;gap:8px;margin-top:12px'>\
            <input id='p' type='password' placeholder='PIN' autocomplete='off' style='flex:1;padding:10px;border-radius:8px;border:1px solid #3f3f46;background:#18181b;color:#f5f5f7' />\
            <button type='submit' style='padding:10px 16px;border:0;border-radius:8px;background:#ff6b4a;color:#140806;font-weight:600'>Unlock</button>\
            </form><p id='err' style='color:#ff6b6b;font-size:13px'></p>\
            <script>\
            document.getElementById('f').addEventListener('submit',async(e)=>{{e.preventDefault();\
            const pin=document.getElementById('p').value;\
            const r=await fetch('/t/{safe_token}/unlock',{{method:'POST',headers:{{'x-gexi-pin':pin}}}});\
            if(r.ok){{location.reload();}}else{{document.getElementById('err').textContent=await r.text();}}\
            }});\
            </script></body></html>"
        );
        return Html(html).into_response();
    }

    let safe_token = html_escape(&state.token);
    let links: String = state
        .shared_files
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let safe_name = html_escape(&f.name);
            format!(
                "<li><a style='color:#ff6b4a' href=\"/t/{safe_token}/download/{i}\">{safe_name}</a></li>"
            )
        })
        .collect();

    let html = format!(
        "<!doctype html><html><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'>\
        <title>Gexi Transfer</title></head>\
        <body style='font-family:-apple-system,Segoe UI,sans-serif;padding:20px;max-width:480px;margin:0 auto;background:#0e0e12;color:#f5f5f7'>\
        <h2 style='margin:0 0 12px'>Gexi Transfer</h2>\
        <p style='color:#a8a8b3;font-size:14px'>Send files to this PC (max 50 MB each):</p>\
        <input id='f' type='file' multiple style='display:block;width:100%;margin:12px 0;padding:12px;border:1px dashed #3f3f46;border-radius:10px;background:#18181b;color:#f5f5f7' />\
        <button id='btn' onclick='send()' style='width:100%;padding:12px;border:0;border-radius:10px;background:#ff6b4a;color:#140806;font-weight:600;font-size:15px'>Send to PC</button>\
        <p id='msg' style='font-size:13px;line-height:1.5;white-space:pre-line'></p>\
        <h3 style='margin-top:24px'>Files from PC</h3><ul>{links}</ul>\
        <script>\
        function uploadOne(file,idx,total,msg){{\
          return new Promise((resolve)=>{{\
            const xhr=new XMLHttpRequest();\
            xhr.open('POST','/t/{safe_token}/upload?name='+encodeURIComponent(file.name));\
            xhr.upload.onprogress=(e)=>{{if(e.lengthComputable){{const pct=Math.round((e.loaded/e.total)*100);msg.textContent='Uploading '+(idx+1)+'/'+total+': '+file.name+' ('+pct+'%)';}}}};\
            xhr.onload=()=>resolve((xhr.status>=200&&xhr.status<300?'✓ ':'✗ ')+(xhr.responseText||xhr.statusText));\
            xhr.onerror=()=>resolve('✗ '+file.name+': Network error');\
            xhr.send(file);\
          }});\
        }}\
        async function send(){{\
          const files=Array.from(document.getElementById('f').files||[]);\
          const msg=document.getElementById('msg');\
          const btn=document.getElementById('btn');\
          if(!files.length){{msg.textContent='Select at least one file first.';return;}}\
          btn.disabled=true; const lines=[];\
          for(let i=0;i<files.length;i++){{\
            lines.push(await uploadOne(files[i],i,files.length,msg));\
          }}\
          msg.textContent=lines.join('\\n');\
          btn.disabled=false;\
        }}\
        </script></body></html>"
    );
    Html(html).into_response()
}

fn unique_dest_path(dir: &Path, filename: &str) -> PathBuf {
    let candidate = dir.join(filename);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filename);
    let ext = path.extension().and_then(|e| e.to_str());
    for idx in 1..1000 {
        let next_name = match ext {
            Some(e) => format!("{stem} ({idx}).{e}"),
            None => format!("{stem} ({idx})"),
        };
        let next = dir.join(next_name);
        if !next.exists() {
            return next;
        }
    }
    candidate
}

async fn handle_upload(
    State(state): State<ServerState>,
    AxumPath(token): AxumPath<String>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<UploadQuery>,
    body: Body,
) -> Response {
    if let Err(resp) = check_auth(&state, &token, &headers, addr.ip()) {
        return resp;
    }
    if let Some(len) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<usize>().ok())
    {
        if len > MAX_UPLOAD_BYTES {
            return (StatusCode::PAYLOAD_TOO_LARGE, "File exceeds 50 MB limit").into_response();
        }
    }
    let raw_name = query.name.as_deref().unwrap_or("");
    let Ok(safe_name) = sanitize_filename(raw_name) else {
        return (StatusCode::BAD_REQUEST, "Invalid filename").into_response();
    };
    let bytes = match axum::body::to_bytes(body, MAX_UPLOAD_BYTES).await {
        Ok(b) => b,
        Err(_) => {
            return (StatusCode::PAYLOAD_TOO_LARGE, "File exceeds 50 MB limit").into_response();
        }
    };
    let dest = unique_dest_path(&state.receive_dir, &safe_name);
    if !dest.starts_with(&state.receive_dir) {
        return (StatusCode::BAD_REQUEST, "Invalid path").into_response();
    }
    if let Err(err) = tokio::fs::write(&dest, &bytes).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to save file: {err}"),
        )
            .into_response();
    }
    let saved_name = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or(safe_name);
    if let Ok(mut rec) = state.received_files.lock() {
        rec.push(saved_name.clone());
    }
    if let Some(ref cb) = state.on_received {
        cb(saved_name.clone());
    }
    (StatusCode::OK, format!("Saved {saved_name}")).into_response()
}

async fn handle_download(
    State(state): State<ServerState>,
    AxumPath((token, index)): AxumPath<(String, usize)>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = check_auth(&state, &token, &headers, addr.ip()) {
        return resp;
    }
    let Some(file) = state.shared_files.get(index) else {
        return (StatusCode::NOT_FOUND, "File not found").into_response();
    };
    match tokio::fs::read(&file.path).await {
        Ok(bytes) => {
            let mut resp_headers = HeaderMap::new();
            let safe_disp = sanitize_content_disposition_filename(&file.name);
            if let Ok(val) = format!("attachment; filename=\"{safe_disp}\"").parse() {
                resp_headers.insert(header::CONTENT_DISPOSITION, val);
            }
            (StatusCode::OK, resp_headers, bytes).into_response()
        }
        Err(_) => (StatusCode::NOT_FOUND, "File unavailable").into_response(),
    }
}

fn generate_token() -> anyhow::Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("OS random error: {e}"))?;
    let mut out = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    Ok(out)
}

fn is_virtual_adapter(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("vethernet")
        || lower.contains("wsl")
        || lower.contains("hyper-v")
        || lower.contains("docker")
        || lower.contains("vmware")
        || lower.contains("virtualbox")
        || lower.contains("tailscale")
        || lower.contains("zerotier")
        || lower.contains("vpn")
        || lower.contains("loopback")
        || lower.contains("tun")
        || lower.contains("tap")
}

fn is_rfc1918_private(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168)
}

fn adapter_priority(name: &str, ip: Ipv4Addr, default_route_ip: Option<IpAddr>) -> u8 {
    if is_virtual_adapter(name) {
        return 5;
    }
    let is_private = is_rfc1918_private(ip);
    if is_private && default_route_ip == Some(IpAddr::V4(ip)) {
        return 0;
    }
    let lower = name.to_ascii_lowercase();
    if is_private && (lower.contains("wi-fi") || lower.contains("wifi") || lower.contains("wlan")) {
        return 1;
    }
    if is_private && lower.contains("ethernet") {
        return 2;
    }
    if is_private {
        return 3;
    }
    4
}

fn detect_default_route_ip() -> Option<IpAddr> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:80").ok()?;
    Some(sock.local_addr().ok()?.ip())
}

fn detect_lan_ips() -> Vec<IpAddr> {
    let default_ip = detect_default_route_ip();
    let mut ranked: Vec<(u8, Ipv4Addr)> = Vec::new();
    let networks = Networks::new_with_refreshed_list();
    for (name, data) in &networks {
        for net in data.ip_networks() {
            if let IpAddr::V4(v4) = net.addr {
                if v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() {
                    continue;
                }
                ranked.push((adapter_priority(name, v4, default_ip), v4));
            }
        }
    }
    ranked.sort_by_key(|(prio, _)| *prio);

    let mut out: Vec<IpAddr> = Vec::new();
    for (_, v4) in ranked {
        let addr = IpAddr::V4(v4);
        if !out.contains(&addr) {
            out.push(addr);
        }
    }

    if let Some(ip) = default_ip {
        if !ip.is_loopback() && !out.contains(&ip) {
            out.push(ip);
        }
    }

    if out.is_empty() {
        out.push(IpAddr::from([127, 0, 0, 1]));
    }
    out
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
    fn sanitize_filename_cases() {
        assert!(sanitize_filename("../secret.txt").is_err());
        assert!(sanitize_filename("..\\secret.txt").is_err());
        assert!(sanitize_filename("sub/file.txt").is_err());
        assert!(sanitize_filename("sub\\file.txt").is_err());
        assert!(sanitize_filename("..").is_err());
        assert!(sanitize_filename(".").is_err());
        assert!(sanitize_filename("bad\0name.txt").is_err());
        assert!(sanitize_filename("").is_err());
        assert!(sanitize_filename("CON").is_err());
        assert!(sanitize_filename("nul.txt").is_err());
        assert!(sanitize_filename("COM1.log").is_err());

        // Multi-dot filenames must be allowed.
        assert_eq!(
            sanitize_filename("trip..jpg").expect("trip..jpg"),
            "trip..jpg"
        );
        // Windows-invalid characters stripped.
        assert_eq!(
            sanitize_filename("a<b>c:d\"e|f?g*h.png").expect("stripped"),
            "abcdefgh.png"
        );
        assert_eq!(
            sanitize_filename("photo_01.png").expect("valid name"),
            "photo_01.png"
        );
    }

    #[test]
    fn token_is_128_bit_and_unique() {
        let t1 = generate_token().expect("t1");
        let t2 = generate_token().expect("t2");
        assert_eq!(t1.len(), 32);
        assert_eq!(t2.len(), 32);
        assert!(t1.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(t1, t2);
    }

    #[tokio::test]
    async fn html_escaping_and_pin_with_quotes_work() {
        let dir = std::env::temp_dir().join(format!("gexi_transfer_sec_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        assert_eq!(
            html_escape("<script>'\"&</script>"),
            "&lt;script&gt;&#39;&quot;&amp;&lt;/script&gt;"
        );

        let evil_file = dir.join("evil_'&test.txt");
        std::fs::write(&evil_file, "hi").expect("write evil");

        let engine = TransferEngine::default();
        let pin_with_quote = "42'\"42".to_string();
        let info = engine
            .start_session(
                Some(pin_with_quote.clone()),
                vec![evil_file.to_string_lossy().to_string()],
                dir.clone(),
            )
            .await
            .expect("start");
        let parsed = reqwest::Url::parse(&info.url).expect("url");
        let port = parsed.port().expect("port");
        let base = format!(
            "http://127.0.0.1:{port}{}",
            parsed.path().trim_end_matches('/')
        );
        let client = reqwest::Client::new();

        // Unlock via POST with quote PIN in header
        let unlock = client
            .post(format!("{base}/unlock"))
            .header("x-gexi-pin", &pin_with_quote)
            .send()
            .await
            .expect("unlock");
        assert_eq!(unlock.status(), reqwest::StatusCode::OK);
        let set_cookie = unlock
            .headers()
            .get(header::SET_COOKIE)
            .expect("cookie")
            .to_str()
            .expect("cookie str")
            .to_string();
        assert!(set_cookie.contains("HttpOnly"));

        // Index HTML escapes <script> in shared file name and does not embed raw PIN
        let page = client
            .get(format!("{base}/"))
            .header("x-gexi-pin", &pin_with_quote)
            .send()
            .await
            .expect("index")
            .text()
            .await
            .expect("body");
        assert!(!page.contains("evil_'&test.txt"));
        assert!(page.contains("evil_&#39;&amp;test.txt"));
        assert!(!page.contains(&pin_with_quote));

        // Upload with quote PIN in header succeeds
        let up = client
            .post(format!("{base}/upload?name=trip..jpg"))
            .header("x-gexi-pin", &pin_with_quote)
            .body("pic")
            .send()
            .await
            .expect("upload");
        assert_eq!(up.status(), reqwest::StatusCode::OK);

        engine.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn wrong_pin_locks_per_ip_and_port_closes_on_stop() {
        let dir = std::env::temp_dir().join(format!("gexi_transfer_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        let engine = TransferEngine::default();
        let info = engine
            .start_session(Some("4242".to_string()), vec![], dir.clone())
            .await
            .expect("start_session");
        assert!(info.active);

        let parsed = reqwest::Url::parse(&info.url).expect("valid url");
        let port = parsed.port().expect("port");
        let base = format!(
            "http://127.0.0.1:{port}{}",
            parsed.path().trim_end_matches('/')
        );

        let client = reqwest::Client::new();

        // Path traversal with valid PIN -> 400 Bad Request
        let trav = client
            .post(format!("{base}/upload?name=../evil.txt"))
            .header("x-gexi-pin", "4242")
            .body("bad")
            .send()
            .await
            .expect("trav resp");
        assert_eq!(trav.status(), reqwest::StatusCode::BAD_REQUEST);

        // 4 wrong attempts from 127.0.0.1 -> 401; 5th -> 403 (IP locked)
        for attempt in 1..=5 {
            let resp = client
                .post(format!("{base}/upload?name=test.txt"))
                .header("x-gexi-pin", "0000")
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

        // Even the correct PIN from that locked IP is rejected.
        let locked_resp = client
            .post(format!("{base}/upload?name=test.txt"))
            .header("x-gexi-pin", "4242")
            .body("hello")
            .send()
            .await
            .expect("locked resp");
        assert_eq!(locked_resp.status(), reqwest::StatusCode::FORBIDDEN);

        // Per-IP lockout: a different client IP ([::1] or another IP) is not locked out.
        let base_v6 = format!("http://[::1]:{port}{}", parsed.path().trim_end_matches('/'));
        if let Ok(other_resp) = client
            .post(format!("{base_v6}/upload?name=from_v6.txt"))
            .header("x-gexi-pin", "4242")
            .body("ok")
            .send()
            .await
        {
            // If IPv6 dual-stack isn't enabled on 0.0.0.0, connection may fail; if connected, must succeed.
            assert_eq!(other_resp.status(), reqwest::StatusCode::OK);
        }

        // Stopping closes the listening port.
        engine.stop();
        assert!(engine.info().is_none());
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let closed_res = client.get(format!("{base}/")).send().await;
        assert!(closed_res.is_err(), "port must be closed after stop");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn duplicate_upload_preserves_both_files_and_records_received() {
        let dir = std::env::temp_dir().join(format!("gexi_transfer_dup_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        let engine = TransferEngine::default();
        let info = engine
            .start_session(None, vec![], dir.clone())
            .await
            .expect("start_session");
        let parsed = reqwest::Url::parse(&info.url).expect("valid url");
        let port = parsed.port().expect("port");
        let base = format!(
            "http://127.0.0.1:{port}{}",
            parsed.path().trim_end_matches('/')
        );

        let client = reqwest::Client::new();
        let r1 = client
            .post(format!("{base}/upload?name=image.jpg"))
            .body("one")
            .send()
            .await
            .expect("r1");
        assert_eq!(r1.status(), reqwest::StatusCode::OK);

        let r2 = client
            .post(format!("{base}/upload?name=image.jpg"))
            .body("two")
            .send()
            .await
            .expect("r2");
        assert_eq!(r2.status(), reqwest::StatusCode::OK);

        let current = engine.info().expect("info");
        assert_eq!(
            current.received_files,
            vec!["image.jpg".to_string(), "image (1).jpg".to_string()]
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("image.jpg")).expect("read 1"),
            "one"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("image (1).jpg")).expect("read 2"),
            "two"
        );

        engine.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
