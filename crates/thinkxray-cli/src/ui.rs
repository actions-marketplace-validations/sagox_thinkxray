use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use thinkxray_core::json::{escape_json_str, parse_json};
use thinkxray_core::{
    analyze_str, diff_traces, inspect_session_detail_json, render_scan_svg, render_timeline_svg,
    scan_local_sessions, AgentFilter, ScanOptions,
};

const INDEX_HTML: &str = include_str!("../../../web/index.html");
const STYLE_CSS: &str = include_str!("../../../web/style.css");
const APP_JS: &str = include_str!("../../../web/app.js");

const CSP_HEADER: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; connect-src 'self'; object-src 'none'; base-uri 'none';";
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone)]
pub struct UiConfig {
    pub root_dir: Option<PathBuf>,
    pub agent: AgentFilter,
    pub limit: usize,
    pub port: u16,
    pub open_browser: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            root_dir: None,
            agent: AgentFilter::All,
            limit: 50,
            port: 7891,
            open_browser: true,
        }
    }
}

pub fn cmd_ui(args: &[String]) -> Result<ExitCode, String> {
    let mut cfg = UiConfig::default();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" | "-d" => {
                i += 1;
                let p = args.get(i).ok_or("--dir requires a directory path")?;
                cfg.root_dir = Some(PathBuf::from(p));
            }
            "--agent" | "-a" => {
                i += 1;
                let val = args.get(i).ok_or("--agent requires a value")?;
                cfg.agent = AgentFilter::parse(val)?;
            }
            "--limit" | "-n" => {
                i += 1;
                cfg.limit = args
                    .get(i)
                    .ok_or("--limit requires a number")?
                    .parse()
                    .map_err(|_| "invalid --limit")?;
            }
            "--port" | "-p" => {
                i += 1;
                cfg.port = args
                    .get(i)
                    .ok_or("--port requires a port number")?
                    .parse()
                    .map_err(|_| "invalid --port")?;
            }
            "--no-open" => cfg.open_browser = false,
            flag if flag.starts_with('-') => return Err(format!("unknown flag '{flag}'")),
            pos => {
                if cfg.root_dir.is_none() {
                    cfg.root_dir = Some(PathBuf::from(pos));
                } else {
                    return Err(format!("unexpected argument '{pos}'"));
                }
            }
        }
        i += 1;
    }

    if let Some(dir) = &cfg.root_dir {
        if !dir.is_dir() {
            return Err(format!("scan directory does not exist: {}", dir.display()));
        }
    }

    let listener = TcpListener::bind(("127.0.0.1", cfg.port))
        .map_err(|e| format!("failed to bind 127.0.0.1:{}: {e}", cfg.port))?;
    let local_addr = listener
        .local_addr()
        .map_err(|e| format!("failed to inspect local addr: {e}"))?;
    let url = format!("http://127.0.0.1:{}", local_addr.port());
    let token = generate_csrf_token();

    eprintln!(
        "thinkxray ui listening at {url} (127.0.0.1 loopback only · zero egress · Ctrl-C to stop)"
    );
    if cfg.open_browser {
        try_open_browser(&url);
    }

    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            continue;
        };
        let _ = handle_connection(stream, &cfg, &token);
    }

    Ok(ExitCode::SUCCESS)
}

fn generate_csrf_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(42);
    format!("txr_{:x}_{:x}", std::process::id(), nanos)
}

fn try_open_browser(url: &str) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some() {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
}

struct HttpRequest {
    method: String,
    target: String,
    headers: BTreeMap<String, String>,
    body: String,
}

struct HttpResponse {
    status: u16,
    reason: &'static str,
    content_type: &'static str,
    body: Vec<u8>,
}

impl HttpResponse {
    fn ok(content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            reason: "OK",
            content_type,
            body: body.into(),
        }
    }

    fn err(status: u16, reason: &'static str, msg: &str) -> Self {
        let json = format!("{{\"error\":{}}}", escape_json_str(msg));
        Self {
            status,
            reason,
            content_type: "application/json; charset=utf-8",
            body: json.into_bytes(),
        }
    }
}

fn handle_connection(
    mut stream: TcpStream,
    cfg: &UiConfig,
    csrf_token: &str,
) -> Result<(), String> {
    let req = match read_http_request(&mut stream) {
        Ok(Some(r)) => r,
        Ok(None) => return Ok(()),
        Err(msg) => {
            let resp = HttpResponse::err(400, "Bad Request", &msg);
            return write_http_response(&mut stream, &resp);
        }
    };
    let resp = dispatch_request(&req, cfg, csrf_token);
    write_http_response(&mut stream, &resp)
}

fn read_http_request(stream: &mut TcpStream) -> Result<Option<HttpRequest>, String> {
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut request_line = String::new();
    let n = reader
        .read_line(&mut request_line)
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(None);
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Err("malformed HTTP request line".to_string());
    }
    let method = parts[0].to_ascii_uppercase();
    let target = parts[1].to_string();

    let mut headers = BTreeMap::new();
    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        let hn = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if hn == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" {
                content_length = val
                    .parse::<usize>()
                    .map_err(|_| "invalid Content-Length".to_string())?;
                if content_length > MAX_BODY_BYTES {
                    return Err("request body exceeds 16 MB limit".to_string());
                }
            }
            headers.insert(key, val);
        }
    }

    let body = if content_length > 0 {
        let mut buf = vec![0u8; content_length];
        reader.read_exact(&mut buf).map_err(|e| e.to_string())?;
        String::from_utf8(buf).map_err(|_| "request body must be UTF-8".to_string())?
    } else {
        String::new()
    };

    Ok(Some(HttpRequest {
        method,
        target,
        headers,
        body,
    }))
}

fn write_http_response(stream: &mut TcpStream, resp: &HttpResponse) -> Result<(), String> {
    let header = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nContent-Security-Policy: {}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        resp.status,
        resp.reason,
        resp.content_type,
        resp.body.len(),
        CSP_HEADER
    );
    stream
        .write_all(header.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.write_all(&resp.body).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())
}

fn split_path_query(target: &str) -> (&str, BTreeMap<String, String>) {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut params = BTreeMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        params.insert(url_decode(k), url_decode(v));
    }
    (path, params)
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn verify_post_security(req: &HttpRequest, csrf_token: &str) -> Result<(), &'static str> {
    if let Some(sfs) = req.headers.get("sec-fetch-site") {
        if !matches!(sfs.as_str(), "same-origin" | "none") {
            return Err("blocked cross-site request (Sec-Fetch-Site)");
        }
    }
    if let Some(origin) = req.headers.get("origin") {
        if !origin.starts_with("http://127.0.0.1:") && !origin.starts_with("http://localhost:") {
            return Err("blocked non-loopback Origin header");
        }
    }
    let hdr_tok = req
        .headers
        .get("x-thinkxray-token")
        .map(|s| s.as_str())
        .unwrap_or("");
    if hdr_tok != csrf_token {
        return Err("missing or invalid X-Thinkxray-Token");
    }
    Ok(())
}

fn dispatch_request(req: &HttpRequest, cfg: &UiConfig, csrf_token: &str) -> HttpResponse {
    let (path, params) = split_path_query(&req.target);

    match (req.method.as_str(), path) {
        ("GET", "/") | ("GET", "/index.html") => {
            let html = INDEX_HTML.replacen(
                r#"<html lang="en" data-theme="dark">"#,
                r#"<html lang="en" data-theme="dark" data-mode="local">"#,
                1,
            );
            HttpResponse::ok("text/html; charset=utf-8", html.into_bytes())
        }
        ("GET", "/style.css") => HttpResponse::ok("text/css; charset=utf-8", STYLE_CSS.as_bytes()),
        ("GET", "/app.js") => {
            HttpResponse::ok("application/javascript; charset=utf-8", APP_JS.as_bytes())
        }
        ("GET", "/favicon.ico") => HttpResponse::ok(
            "image/svg+xml; charset=utf-8",
            b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><rect width='16' height='16' rx='3' fill='#0d1117'/><text x='3' y='12' fill='#c084fc' font-family='monospace' font-size='11' font-weight='700'>X</text></svg>".as_slice(),
        ),
        ("GET", "/api/meta") => {
            let dir_str = cfg
                .root_dir
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| {
                    "auto (~/.claude, ~/.codex, ~/.gemini, ~/.opencode, ~/.cursor)".to_string()
                });
            let body = format!(
                "{{\"mode\":\"local\",\"version\":{},\"token\":{},\"root\":{},\"agent\":{}}}",
                escape_json_str(env!("CARGO_PKG_VERSION")),
                escape_json_str(csrf_token),
                escape_json_str(&dir_str),
                escape_json_str(cfg.agent.as_str())
            );
            HttpResponse::ok("application/json; charset=utf-8", body.into_bytes())
        }
        ("GET", "/api/scan") => {
            let agent = match params.get("agent") {
                Some(a) => match AgentFilter::parse(a) {
                    Ok(f) => f,
                    Err(e) => return HttpResponse::err(400, "Bad Request", &e),
                },
                None => cfg.agent,
            };
            let limit = params
                .get("limit")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(cfg.limit);
            match scan_local_sessions(&ScanOptions {
                root_dir: cfg.root_dir.clone(),
                agent,
                limit,
            }) {
                Ok(rep) => HttpResponse::ok("application/json; charset=utf-8", rep.to_json()),
                Err(e) => HttpResponse::err(500, "Internal Server Error", &e),
            }
        }
        ("GET", "/api/scan.svg") => {
            let agent = match params.get("agent") {
                Some(a) => match AgentFilter::parse(a) {
                    Ok(f) => f,
                    Err(e) => return HttpResponse::err(400, "Bad Request", &e),
                },
                None => cfg.agent,
            };
            match scan_local_sessions(&ScanOptions {
                root_dir: cfg.root_dir.clone(),
                agent,
                limit: cfg.limit,
            }) {
                Ok(rep) => {
                    let svg = render_scan_svg(&rep, 1140);
                    HttpResponse::ok("image/svg+xml; charset=utf-8", svg.into_bytes())
                }
                Err(e) => HttpResponse::err(500, "Internal Server Error", &e),
            }
        }
        ("GET", "/api/session") => {
            let Some(req_path) = params.get("path").filter(|s| !s.trim().is_empty()) else {
                return HttpResponse::err(400, "Bad Request", "missing ?path= parameter");
            };
            // Only allow inspecting session files discovered inside configured local roots
            let rep = match scan_local_sessions(&ScanOptions {
                root_dir: cfg.root_dir.clone(),
                agent: AgentFilter::All,
                limit: 0,
            }) {
                Ok(r) => r,
                Err(e) => return HttpResponse::err(500, "Internal Server Error", &e),
            };
            let allowed = rep.top_sessions.iter().any(|s| s.file_path == *req_path);
            if !allowed {
                return HttpResponse::err(
                    403,
                    "Forbidden",
                    "requested path is not a scanned coding-agent session",
                );
            }
            match inspect_session_detail_json(Path::new(req_path)) {
                Ok(json) => HttpResponse::ok("application/json; charset=utf-8", json),
                Err(e) => HttpResponse::err(400, "Bad Request", &e),
            }
        }
        ("POST", "/api/analyze") => {
            if let Err(msg) = verify_post_security(req, csrf_token) {
                return HttpResponse::err(403, "Forbidden", msg);
            }
            let trace_owned: String;
            let trace = if let Ok(v) = parse_json(&req.body) {
                if let Some(t) = v.get_str("trace") {
                    trace_owned = t.to_string();
                    trace_owned.as_str()
                } else {
                    req.body.as_str()
                }
            } else {
                req.body.as_str()
            };
            match analyze_str(trace) {
                Ok(rep) => {
                    let svg = render_timeline_svg(&rep, 1140);
                    let out = format!(
                        "{{\"report\":{},\"svg\":{}}}",
                        rep.to_json(),
                        escape_json_str(&svg)
                    );
                    HttpResponse::ok("application/json; charset=utf-8", out)
                }
                Err(e) => HttpResponse::err(400, "Bad Request", &e),
            }
        }
        ("POST", "/api/diff") => {
            if let Err(msg) = verify_post_security(req, csrf_token) {
                return HttpResponse::err(403, "Forbidden", msg);
            }
            let Ok(v) = parse_json(&req.body) else {
                return HttpResponse::err(400, "Bad Request", "expected JSON {before, after}");
            };
            let before = v.get_str("before").unwrap_or("");
            let after = v.get_str("after").unwrap_or("");
            match diff_traces(before, after, 5.0) {
                Ok(d) => HttpResponse::ok("application/json; charset=utf-8", d.to_json()),
                Err(e) => HttpResponse::err(400, "Bad Request", &e),
            }
        }
        _ => HttpResponse::err(404, "Not Found", "route not found"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn ui_routes_enforce_security_and_serve_local_sessions() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("thinkxray_ui_test_{nanos}"));
        let claude_dir = root.join(".claude").join("projects").join("demo");
        fs::create_dir_all(&claude_dir).unwrap();
        let sess_path = claude_dir.join("s1.jsonl");
        let jsonl = r#"{"type":"assistant","sessionId":"s1","cwd":"/work/demo","message":{"id":"m1","model":"claude-opus-5-6","role":"assistant","usage":{"input_tokens":1000,"output_tokens":200,"cache_read_input_tokens":5000},"content":[{"type":"tool_use","id":"u1","name":"Read","input":{"file_path":"src/lib.rs"}},{"type":"tool_use","id":"u2","name":"Read","input":{"file_path":"src/lib.rs"}}]}}"#;
        fs::write(&sess_path, jsonl).unwrap();

        let cfg = UiConfig {
            root_dir: Some(root.clone()),
            agent: AgentFilter::All,
            limit: 20,
            port: 0,
            open_browser: false,
        };
        let tok = "txr_test_token";

        // 1. Index injects data-mode="local"
        let index_resp = dispatch_request(
            &HttpRequest {
                method: "GET".into(),
                target: "/".into(),
                headers: BTreeMap::new(),
                body: String::new(),
            },
            &cfg,
            tok,
        );
        assert_eq!(index_resp.status, 200);
        let html = String::from_utf8(index_resp.body).unwrap();
        assert!(html.contains(r#"data-mode="local""#));

        // 2. GET /api/scan returns scanned session
        let scan_resp = dispatch_request(
            &HttpRequest {
                method: "GET".into(),
                target: "/api/scan".into(),
                headers: BTreeMap::new(),
                body: String::new(),
            },
            &cfg,
            tok,
        );
        assert_eq!(scan_resp.status, 200);
        let scan_json = String::from_utf8(scan_resp.body).unwrap();
        assert!(scan_json.contains("\"sessions_scanned\":1"));
        assert!(scan_json.contains("\"duplicate_reads\":1"));

        // 3. GET /api/session allows scanned path and rejects arbitrary file paths
        let bad_sess = dispatch_request(
            &HttpRequest {
                method: "GET".into(),
                target: "/api/session?path=/etc/passwd".into(),
                headers: BTreeMap::new(),
                body: String::new(),
            },
            &cfg,
            tok,
        );
        assert_eq!(bad_sess.status, 403);

        let good_sess = dispatch_request(
            &HttpRequest {
                method: "GET".into(),
                target: format!("/api/session?path={}", sess_path.to_string_lossy()),
                headers: BTreeMap::new(),
                body: String::new(),
            },
            &cfg,
            tok,
        );
        assert_eq!(good_sess.status, 200);
        let det_json = String::from_utf8(good_sess.body).unwrap();
        assert!(det_json.contains("\"is_duplicate\":true"));

        // 4. POST /api/analyze rejects missing CSRF token and cross-site origin
        let no_tok = dispatch_request(
            &HttpRequest {
                method: "POST".into(),
                target: "/api/analyze".into(),
                headers: BTreeMap::new(),
                body: r#"{"trace":"<think>a</think>b"}"#.into(),
            },
            &cfg,
            tok,
        );
        assert_eq!(no_tok.status, 403);

        let mut bad_origin_hdrs = BTreeMap::new();
        bad_origin_hdrs.insert("x-thinkxray-token".into(), tok.into());
        bad_origin_hdrs.insert("origin".into(), "https://evil.example".into());
        let bad_origin = dispatch_request(
            &HttpRequest {
                method: "POST".into(),
                target: "/api/analyze".into(),
                headers: bad_origin_hdrs,
                body: r#"{"trace":"<think>a</think>b"}"#.into(),
            },
            &cfg,
            tok,
        );
        assert_eq!(bad_origin.status, 403);

        let mut ok_hdrs = BTreeMap::new();
        ok_hdrs.insert("x-thinkxray-token".into(), tok.into());
        ok_hdrs.insert("sec-fetch-site".into(), "same-origin".into());
        let ok_post = dispatch_request(
            &HttpRequest {
                method: "POST".into(),
                target: "/api/analyze".into(),
                headers: ok_hdrs,
                body: r#"{"trace":"<think>First check 2+2=4. Therefore 4.</think>\n4"}"#.into(),
            },
            &cfg,
            tok,
        );
        assert_eq!(ok_post.status, 200);
        let post_json = String::from_utf8(ok_post.body).unwrap();
        assert!(post_json.contains("\"report\":"));
        assert!(post_json.contains("<svg "));

        fs::remove_dir_all(&root).ok();
    }
}
