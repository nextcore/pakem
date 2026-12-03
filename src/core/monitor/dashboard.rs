use super::{
    collect_system_telemetry, scan_integrity, WafDecision, WafEngine, WafMode,
};
use crate::core::auth::AuthUser;
use axum::{
    extract::Request as AxumRequest,
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{Html, IntoResponse, Json, Response},
};
use serde::Deserialize;
use serde_json::json;
use tower_sessions::Session;

fn extract_client_ip(headers: &HeaderMap) -> String {
    if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first) = xff.split(',').next() {
            let trimmed = first.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    if let Some(xri) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        let trimmed = xri.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "127.0.0.1".to_string()
}

/// Middleware Mini WAF ringan: mendeteksi serangan (SQLi, XSS, LFI, CmdInj) dan memblokir IP / request sesuai mode.
pub async fn waf_middleware(req: AxumRequest, next: Next) -> Response {
    let path_and_query = req
        .uri()
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/");

    // Jangan blokir endpoint dashboard monitor itu sendiri saat developer mengelolanya
    if path_and_query.starts_with("/_pakem/") {
        return next.run(req).await;
    }

    let ip = extract_client_ip(req.headers());
    let method = req.method().as_str();
    let user_agent = req
        .headers()
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    match WafEngine::global().inspect_request(&ip, method, path_and_query, user_agent) {
        WafDecision::Allow => next.run(req).await,
        WafDecision::Flagged(inc) => {
            tracing::warn!(
                ip = %inc.ip,
                threat = %inc.threat_type,
                path = %inc.path,
                "[Pakem Mini WAF] Ancaman terdeteksi (mode: monitor)"
            );
            next.run(req).await
        }
        WafDecision::Blocked(inc) => {
            tracing::warn!(
                ip = %inc.ip,
                threat = %inc.threat_type,
                path = %inc.path,
                "[Pakem Mini WAF] Request diblokir (403)"
            );
            (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "success": false,
                    "error": "Request blocked by Pakem Mini WAF",
                    "threat": inc.threat_type,
                    "incident_id": inc.id
                })),
            )
                .into_response()
        }
    }
}

/// Memeriksa otorisasi akses dashboard monitoring:
/// - Terbuka otomatis saat `APP_ENV != production` atau `APP_DEBUG=true`.
/// - Di `production` (`APP_DEBUG=false`), wajib login role `developer`/`admin` atau membawa `MONITOR_TOKEN`.
pub async fn is_monitor_authorized(headers: &HeaderMap, session: &Session) -> bool {
    let mon_cfg = crate::config::monitor();
    if !mon_cfg.enabled {
        return false;
    }

    let app_cfg = crate::config::app();
    if !app_cfg.is_production() || app_cfg.debug {
        return true;
    }

    // Production guard: cek MONITOR_TOKEN (X-Monitor-Token atau Bearer)
    if let Some(expected_token) = &mon_cfg.access_token {
        if let Some(hdr) = headers.get("x-monitor-token").and_then(|v| v.to_str().ok()) {
            if hdr.trim() == expected_token {
                return true;
            }
        }
        if let Some(auth_hdr) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
            if let Some(bearer) = auth_hdr.strip_prefix("Bearer ") {
                if bearer.trim() == expected_token {
                    return true;
                }
            }
        }
    }

    // Cek session user (role developer / admin)
    if let Ok(Some(user)) = session.get::<AuthUser>("user").await {
        let role = user.role.trim().to_ascii_lowercase();
        if mon_cfg.allowed_roles.iter().any(|r| r == &role) {
            return true;
        }
    }

    // Cek JWT Bearer user (role developer / admin)
    if let Some(auth_hdr) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        if let Some(token) = auth_hdr.strip_prefix("Bearer ") {
            if let Ok(user) = crate::http::auth::validate_token(token.trim()) {
                let role = user.role.trim().to_ascii_lowercase();
                if mon_cfg.allowed_roles.iter().any(|r| r == &role) {
                    return true;
                }
            }
        }
    }

    false
}

fn unauthorized_response() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({
            "success": false,
            "error": "Unauthorized: Monitoring hanya tersedia di mode local/debug atau untuk akun Developer/Admin."
        })),
    )
        .into_response()
}

pub async fn telemetry_handler(headers: HeaderMap, session: Session) -> Response {
    if !is_monitor_authorized(&headers, &session).await {
        return unauthorized_response();
    }

    let sys = collect_system_telemetry();
    let waf = WafEngine::global();
    let (total_requests, total_threats, total_blocked) = waf.stats();
    let integrity = scan_integrity();
    let app_cfg = crate::config::app();

    Json(json!({
        "success": true,
        "app": {
            "name": app_cfg.name,
            "env": app_cfg.env,
            "debug": app_cfg.debug,
            "timezone": app_cfg.timezone,
            "tri_layer_auth": crate::config::auth().tri_layer,
        },
        "system": sys,
        "waf": {
            "mode": waf.mode().as_str(),
            "total_requests": total_requests,
            "total_threats": total_threats,
            "total_blocked": total_blocked,
            "blocked_ips": waf.blocked_ips(),
            "incidents": waf.recent_incidents(),
        },
        "integrity": integrity,
    }))
    .into_response()
}

#[derive(Deserialize)]
pub struct WafModePayload {
    pub mode: String,
}

pub async fn set_waf_mode_handler(
    headers: HeaderMap,
    session: Session,
    Json(payload): Json<WafModePayload>,
) -> Response {
    if !is_monitor_authorized(&headers, &session).await {
        return unauthorized_response();
    }
    let mode = WafMode::from_str(&payload.mode);
    WafEngine::global().set_mode(mode);
    Json(json!({ "success": true, "mode": mode.as_str() })).into_response()
}

#[derive(Deserialize)]
pub struct IpPayload {
    pub ip: String,
}

pub async fn block_ip_handler(
    headers: HeaderMap,
    session: Session,
    Json(payload): Json<IpPayload>,
) -> Response {
    if !is_monitor_authorized(&headers, &session).await {
        return unauthorized_response();
    }
    WafEngine::global().block_ip(&payload.ip);
    Json(json!({
        "success": true,
        "blocked_ips": WafEngine::global().blocked_ips()
    }))
    .into_response()
}

pub async fn unblock_ip_handler(
    headers: HeaderMap,
    session: Session,
    Json(payload): Json<IpPayload>,
) -> Response {
    if !is_monitor_authorized(&headers, &session).await {
        return unauthorized_response();
    }
    WafEngine::global().unblock_ip(&payload.ip);
    Json(json!({
        "success": true,
        "blocked_ips": WafEngine::global().blocked_ips()
    }))
    .into_response()
}

pub async fn monitor_page_handler(headers: HeaderMap, session: Session) -> Response {
    if !is_monitor_authorized(&headers, &session).await {
        return (
            StatusCode::UNAUTHORIZED,
            Html("<h1>401 Unauthorized</h1><p>Login sebagai Developer/Admin untuk mengakses Pakem Monitor di production.</p>"),
        )
            .into_response();
    }

    Html(MONITOR_DASHBOARD_HTML).into_response()
}

const MONITOR_DASHBOARD_HTML: &str = r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Pakem System & WAF Monitor</title>
<style>
  :root { color-scheme: dark; }
  body { margin:0; font-family: system-ui, -apple-system, sans-serif; background:#0b1120; color:#e2e8f0; }
  .wrap { max-width:1120px; margin:0 auto; padding:24px; }
  .top { display:flex; flex-wrap:wrap; justify-content:space-between; align-items:center; gap:12px; margin-bottom:20px; }
  .title { font-size:22px; font-weight:700; display:flex; align-items:center; gap:10px; }
  .badge { font-size:12px; padding:3px 10px; border-radius:999px; background:#1e293b; border:1px solid #334155; color:#94a3b8; }
  .grid { display:grid; grid-template-columns:repeat(auto-fit,minmax(230px,1fr)); gap:14px; margin-bottom:20px; }
  .card { background:#111827; border:1px solid #1f2937; border-radius:12px; padding:16px; }
  .label { font-size:12px; color:#94a3b8; text-transform:uppercase; letter-spacing:.05em; }
  .val { font-size:26px; font-weight:700; margin-top:6px; color:#f8fafc; }
  .sub { font-size:12px; color:#64748b; margin-top:4px; }
  .bar { height:6px; background:#1e293b; border-radius:999px; overflow:hidden; margin-top:10px; }
  .bar > div { height:100%; background:linear-gradient(90deg,#6366f1,#06b6d4); transition:width .3s; }
  .controls { display:flex; flex-wrap:wrap; gap:8px; align-items:center; }
  button { cursor:pointer; border:1px solid #334155; background:#1e293b; color:#e2e8f0; padding:6px 12px; border-radius:8px; font-size:13px; font-weight:600; }
  button.active-monitor { background:#854d0e; border-color:#ca8a04; color:#fef08a; }
  button.active-block { background:#991b1b; border-color:#ef4444; color:#fecaca; }
  button.active-off { background:#334155; border-color:#475569; }
  button.danger { background:#7f1d1d; border-color:#dc2626; color:#fecaca; padding:4px 8px; font-size:12px; }
  table { width:100%; border-collapse:collapse; font-size:13px; margin-top:10px; }
  th, td { text-align:left; padding:9px 10px; border-bottom:1px solid #1f2937; }
  th { color:#94a3b8; font-weight:600; font-size:12px; }
  .pill { padding:2px 8px; border-radius:999px; font-size:11px; font-weight:600; }
  .pill-warn { background:#422006; color:#fbbf24; }
  .pill-block { background:#450a0a; color:#f87171; }
  .pill-ok { background:#064e3b; color:#34d399; }
</style>
</head>
<body>
<div class="wrap">
  <div class="top">
    <div class="title">⚡ Pakem System &amp; Mini WAF Monitor <span class="badge" id="app-env">loading...</span></div>
    <div class="controls">
      <span class="label">WAF Mode:</span>
      <button id="btn-monitor" onclick="setWafMode('monitor')">Monitor</button>
      <button id="btn-block" onclick="setWafMode('block')">Block (403)</button>
      <button id="btn-off" onclick="setWafMode('off')">Off</button>
      <a href="/" style="color:#38bdf8;font-size:13px;text-decoration:none;margin-left:8px;">← Kembali ke Home</a>
    </div>
  </div>

  <div class="grid">
    <div class="card">
      <div class="label">CPU Usage</div>
      <div class="val" id="cpu-val">-</div>
      <div class="sub" id="cpu-sub">-</div>
      <div class="bar"><div id="cpu-bar" style="width:0%"></div></div>
    </div>
    <div class="card">
      <div class="label">System RAM</div>
      <div class="val" id="ram-val">-</div>
      <div class="sub" id="ram-sub">-</div>
      <div class="bar"><div id="ram-bar" style="width:0%"></div></div>
    </div>
    <div class="card">
      <div class="label">Pakem App Memory (RSS)</div>
      <div class="val" id="rss-val">-</div>
      <div class="sub" id="uptime-sub">Uptime: -</div>
    </div>
    <div class="card">
      <div class="label">Mini WAF &amp; Integrity</div>
      <div class="val" id="waf-val">-</div>
      <div class="sub" id="integrity-sub">Scan: -</div>
    </div>
  </div>

  <div class="card" style="margin-bottom:16px;">
    <div class="label">IP Terblokir (Blacklist)</div>
    <div id="blocked-list" style="margin-top:8px; display:flex; flex-wrap:wrap; gap:8px;"></div>
  </div>

  <div class="card" style="margin-bottom:16px;">
    <div class="label">Aktivitas Serangan &amp; Peringatan WAF Terbaru</div>
    <table>
      <thead><tr><th>Waktu</th><th>IP</th><th>Ancaman</th><th>Path</th><th>Status</th><th>Aksi</th></tr></thead>
      <tbody id="incidents-body"><tr><td colspan="6" style="color:#64748b">Belum ada ancaman terdeteksi.</td></tr></tbody>
    </table>
  </div>

  <div class="card">
    <div class="label">Upload &amp; Project Integrity Guard</div>
    <div id="integrity-list" style="margin-top:8px;font-size:13px;"></div>
  </div>
</div>

<script>
async function refresh() {
  const res = await fetch('/_pakem/telemetry');
  if (!res.ok) return;
  const d = await res.json();
  document.getElementById('app-env').textContent = `${d.app.name} (${d.app.env}) · ${d.system.os_name}`;
  document.getElementById('cpu-val').textContent = `${d.system.cpu_percent}%`;
  document.getElementById('cpu-sub').textContent = `${d.system.cpu_cores} CPU Cores`;
  document.getElementById('cpu-bar').style.width = `${Math.min(100, d.system.cpu_percent)}%`;

  document.getElementById('ram-val').textContent = `${d.system.ram_percent}%`;
  document.getElementById('ram-sub').textContent = `${d.system.ram_used_mb} MB / ${d.system.ram_total_mb} MB`;
  document.getElementById('ram-bar').style.width = `${Math.min(100, d.system.ram_percent)}%`;

  document.getElementById('rss-val').textContent = `${d.system.app_rss_mb} MB`;
  document.getElementById('uptime-sub').textContent = `Uptime: ${d.system.uptime_seconds}s · TZ: ${d.app.timezone}`;

  document.getElementById('waf-val').textContent = `${d.waf.total_threats} Threats / ${d.waf.total_blocked} Blocked`;
  document.getElementById('integrity-sub').textContent = `Integrity: ${d.integrity.status.toUpperCase()} (${d.integrity.scanned_files} file)`;

  ['monitor','block','off'].forEach(m => {
    const b = document.getElementById('btn-' + m);
    b.className = d.waf.mode === m ? ('active-' + m) : '';
  });

  const blk = document.getElementById('blocked-list');
  blk.innerHTML = d.waf.blocked_ips.length
    ? d.waf.blocked_ips.map(ip => `<span class="badge">${ip} <button class="danger" onclick="unblockIp('${ip}')">Unblock</button></span>`).join('')
    : '<span style="color:#64748b;font-size:13px;">Tidak ada IP yang diblokir.</span>';

  const tbody = document.getElementById('incidents-body');
  if (d.waf.incidents.length) {
    tbody.innerHTML = d.waf.incidents.map(i => `
      <tr>
        <td>${i.timestamp}</td>
        <td><code>${i.ip}</code></td>
        <td>${i.threat_type}</td>
        <td><code>${i.method} ${i.path}</code></td>
        <td><span class="pill ${i.action === 'Blocked' ? 'pill-block' : 'pill-warn'}">${i.action}</span></td>
        <td><button class="danger" onclick="blockIp('${i.ip}')">Block IP</button></td>
      </tr>
    `).join('');
  } else {
    tbody.innerHTML = '<tr><td colspan="6" style="color:#64748b">Belum ada ancaman terdeteksi.</td></tr>';
  }

  const intList = document.getElementById('integrity-list');
  intList.innerHTML = d.integrity.findings.length
    ? d.integrity.findings.map(f => `<div style="margin-bottom:6px;"><span class="pill ${f.severity === 'critical' ? 'pill-block' : 'pill-warn'}">${f.severity}</span> <code>${f.path}</code> — ${f.reason}</div>`).join('')
    : '<span class="pill pill-ok">CLEAN</span> Tidak ada file berbahaya atau kejanggalan konfigurasi.';
}
async function setWafMode(mode) {
  await fetch('/_pakem/waf/mode', { method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify({mode}) });
  refresh();
}
async function blockIp(ip) {
  await fetch('/_pakem/waf/block-ip', { method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify({ip}) });
  refresh();
}
async function unblockIp(ip) {
  await fetch('/_pakem/waf/unblock-ip', { method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify({ip}) });
  refresh();
}
refresh();
setInterval(refresh, 5000);
</script>
</body>
</html>"#;
