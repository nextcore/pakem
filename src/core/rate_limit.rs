use axum::{
    body::Body,
    extract::State,
    http::{HeaderValue, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::core::application::AppState;
use axum::extract::ConnectInfo;
use serde::Serialize;
use std::borrow::Cow;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{LazyLock, Mutex, OnceLock};

const MAX_RATE_LIMIT_BUCKETS: usize = 50_000;
const RATE_SHARDS: usize = 64;

type RateBucketShard = Mutex<HashMap<Cow<'static, str>, RateLimitEntry>>;

static RATE_BUCKETS: LazyLock<Vec<RateBucketShard>> = LazyLock::new(|| {
    (0..RATE_SHARDS)
        .map(|_| Mutex::new(HashMap::with_capacity(16)))
        .collect()
});

#[inline]
fn shard_index(key: &str) -> usize {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in key.as_bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    (hash as usize) & (RATE_SHARDS - 1)
}

#[inline]
fn u64_to_header_value(mut n: u64) -> HeaderValue {
    if n == 0 {
        return HeaderValue::from_static("0");
    }
    let mut buf = [0u8; 20];
    let mut idx = buf.len();
    while n > 0 {
        idx -= 1;
        buf[idx] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    HeaderValue::from_bytes(&buf[idx..]).unwrap_or_else(|_| HeaderValue::from_static("0"))
}

/// Konfigurasi Rate Limiter yang bisa diatur via .env
#[derive(Clone, Debug)]
pub struct RateLimitConfig {
    /// Jumlah maksimum request per window
    pub max_requests: u32,
    /// Durasi window dalam detik
    pub window_seconds: u64,
}

impl RateLimitConfig {
    pub fn new(max_requests: u32, window_seconds: u64) -> Self {
        Self {
            max_requests,
            window_seconds,
        }
    }

    /// Baca konfigurasi dari environment variables:
    /// - `RATE_LIMIT_MAX` (default: 60)
    /// - `RATE_LIMIT_WINDOW` (default: 60 detik)
    pub fn from_env() -> Self {
        let cfg = crate::config::rate_limit();
        Self::new(cfg.max_requests as u32, cfg.window_seconds)
    }

    /// Konfigurasi rate limit yang di-cache sekali di memori untuk menghindari overhead per-request.
    pub fn cached() -> &'static Self {
        static CACHED: OnceLock<RateLimitConfig> = OnceLock::new();
        CACHED.get_or_init(Self::from_env)
    }

    /// Preset ketat untuk endpoint sensitif seperti login, register, forgot password
    pub fn strict() -> Self {
        Self::new(10, 60) // 10 request per menit
    }

    /// Preset longgar untuk API umum
    pub fn api() -> Self {
        Self::new(120, 60) // 120 request per menit
    }
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self::from_env()
    }
}

/// Data yang disimpan per-IP di CacheManager
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct RateLimitEntry {
    count: u32,
    window_start_secs: u64, // Unix timestamp saat window dimulai
}

#[derive(Serialize)]
struct RateLimitError {
    error: &'static str,
    message: String,
    retry_after: u64,
}

/// Middleware Rate Limiter berbasis IP menggunakan CacheManager (moka) yang sudah ada.
///
/// Cara penggunaan sebagai global middleware:
/// ```rust,ignore
/// // Di application.rs atau route builder:
/// use pakem::core::rate_limit::{RateLimitConfig, rate_limit_middleware};
/// use axum::middleware;
///
/// let config = RateLimitConfig::from_env();
/// router.layer(middleware::from_fn_with_state(state, rate_limit_middleware))
/// ```
pub async fn rate_limit_middleware(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let config = RateLimitConfig::cached().clone();
    rate_limit_with_config(state, config, req, next).await
}

enum TrustedProxies {
    None,
    All,
    List(Vec<String>),
}

fn trusted_proxies() -> &'static TrustedProxies {
    static PROXIES: OnceLock<TrustedProxies> = OnceLock::new();
    PROXIES.get_or_init(|| {
        let raw = std::env::var("TRUSTED_PROXIES").unwrap_or_default();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            TrustedProxies::None
        } else if trimmed == "*" {
            TrustedProxies::All
        } else {
            TrustedProxies::List(
                trimmed
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect(),
            )
        }
    })
}

/// Ekstrak IP klien dengan perlindungan anti-spoofing:
/// hanya mempercayai `X-Forwarded-For` / `X-Real-IP` jika `TRUSTED_PROXIES` dikonfigurasi
/// dan cocok dengan peer IP (atau `*`), serta memvalidasi format `IpAddr`.
fn extract_client_ip(req: &Request<Body>) -> Cow<'static, str> {
    let peer_ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip());

    let is_trusted_proxy = match trusted_proxies() {
        TrustedProxies::All => true,
        TrustedProxies::None => false,
        TrustedProxies::List(list) => {
            if let Some(peer) = peer_ip {
                let peer_str = peer.to_string();
                list.iter().any(|p| p == &peer_str)
            } else {
                false
            }
        }
    };

    if is_trusted_proxy {
        if let Some(forwarded) = req
            .headers()
            .get("X-Forwarded-For")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
            .map(str::trim)
            .filter(|ip| ip.parse::<IpAddr>().is_ok())
        {
            return Cow::Owned(forwarded.to_string());
        }
        if let Some(real_ip) = req
            .headers()
            .get("X-Real-IP")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|ip| ip.parse::<IpAddr>().is_ok())
        {
            return Cow::Owned(real_ip.to_string());
        }
    }

    peer_ip
        .map(|ip| Cow::Owned(ip.to_string()))
        .unwrap_or(Cow::Borrowed("local"))
}

/// Middleware Rate Limiter dengan konfigurasi kustom (berguna untuk per-route).
pub async fn rate_limit_with_config(
    _state: AppState,
    config: RateLimitConfig,
    req: Request<Body>,
    next: Next,
) -> Response {
    let client_ip = extract_client_ip(&req);
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let (exceeded, window_remaining, requests_remaining) = {
        let shard = &RATE_BUCKETS[shard_index(client_ip.as_ref())];
        let mut buckets = shard
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        // Cegah pertumbuhan memori tanpa batas saat serangan flood IP acak
        if buckets.len() >= (MAX_RATE_LIMIT_BUCKETS / RATE_SHARDS) {
            let max_age = config.window_seconds.max(60);
            buckets.retain(|_, v| now_secs.saturating_sub(v.window_start_secs) < max_age);
        }

        if !buckets.contains_key(client_ip.as_ref()) {
            buckets.insert(
                client_ip.clone(),
                RateLimitEntry {
                    count: 0,
                    window_start_secs: now_secs,
                },
            );
        }
        let entry = buckets.get_mut(client_ip.as_ref()).expect("bucket just inserted");

        if now_secs.saturating_sub(entry.window_start_secs) >= config.window_seconds {
            entry.count = 0;
            entry.window_start_secs = now_secs;
        }

        let remaining_secs = config
            .window_seconds
            .saturating_sub(now_secs.saturating_sub(entry.window_start_secs));

        if entry.count >= config.max_requests {
            (true, remaining_secs, 0)
        } else {
            entry.count += 1;
            let req_rem = config.max_requests.saturating_sub(entry.count);
            (false, remaining_secs, req_rem)
        }
    };

    if exceeded {
        tracing::warn!(
            ip = %client_ip,
            limit = config.max_requests,
            window_secs = config.window_seconds,
            "Rate limit exceeded"
        );

        let path = req.uri().path();
        let accept_html = req
            .headers()
            .get("Accept")
            .and_then(|v| v.to_str().ok())
            .map(|a| a.contains("text/html"))
            .unwrap_or(false);
        let is_xhr = req
            .headers()
            .get("X-Requested-With")
            .and_then(|v| v.to_str().ok())
            .map(|v| v.eq_ignore_ascii_case("XMLHttpRequest"))
            .unwrap_or(false);
        let wants_html = accept_html && !is_xhr && !path.starts_with("/api");

        let mut response = if wants_html {
            let secs = window_remaining.max(1);
            let html = format!(
                r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Mohon Tunggu Sebentar — Pakem</title>
<style>
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #F6F2EB;
    color: #1C1917;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    padding: 20px;
  }}
  .card {{
    max-width: 440px;
    width: 100%;
    background: #FFFFFF;
    border: 1px solid #E2DAD0;
    border-radius: 20px;
    padding: 36px 28px;
    text-align: center;
    box-shadow: 0 20px 50px rgba(28, 25, 23, 0.08);
  }}
  .ring-wrap {{
    position: relative;
    width: 108px;
    height: 108px;
    margin: 0 auto 22px;
  }}
  .ring-wrap svg {{
    transform: rotate(-90deg);
    width: 108px;
    height: 108px;
  }}
  .ring-bg {{ fill: none; stroke: #EFE9DF; stroke-width: 7; }}
  .ring-fg {{
    fill: none;
    stroke: #B85D3B;
    stroke-width: 7;
    stroke-linecap: round;
    stroke-dasharray: 289;
    stroke-dashoffset: 0;
    transition: stroke-dashoffset 0.95s linear;
  }}
  .countdown {{
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
  }}
  .countdown-num {{
    font-size: 30px;
    font-weight: 800;
    color: #1C1917;
    line-height: 1;
  }}
  .countdown-unit {{
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.14em;
    color: #78716C;
    margin-top: 4px;
  }}
  .badge {{
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 12px;
    border-radius: 999px;
    background: #EFE9DF;
    color: #B85D3B;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    margin-bottom: 14px;
  }}
  .dot {{
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #B85D3B;
    animation: pulse 1.2s ease-in-out infinite;
  }}
  @keyframes pulse {{
    0%, 100% {{ opacity: 1; transform: scale(1); }}
    50% {{ opacity: 0.35; transform: scale(0.75); }}
  }}
  h1 {{ font-size: 20px; font-weight: 700; margin-bottom: 10px; color: #1C1917; }}
  p {{ font-size: 14px; line-height: 1.6; color: #57534E; margin-bottom: 22px; }}
  .btn {{
    display: inline-block;
    padding: 11px 22px;
    border-radius: 10px;
    background: #B85D3B;
    color: #FFFFFF;
    font-size: 12px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    text-decoration: none;
    border: none;
    cursor: pointer;
    opacity: 0.55;
    pointer-events: none;
    transition: all 0.2s;
  }}
  .btn.ready {{
    opacity: 1;
    pointer-events: auto;
  }}
  .btn.ready:hover {{ background: #9E4B2B; }}
</style>
</head>
<body>
  <div class="card">
    <div class="badge"><span class="dot"></span> Antrean Request</div>
    <div class="ring-wrap">
      <svg viewBox="0 0 100 100">
        <circle class="ring-bg" cx="50" cy="50" r="46"></circle>
        <circle class="ring-fg" id="ringFg" cx="50" cy="50" r="46"></circle>
      </svg>
      <div class="countdown">
        <span class="countdown-num" id="secNum">{secs}</span>
        <span class="countdown-unit">detik</span>
      </div>
    </div>
    <h1>Request Anda Terlalu Banyak</h1>
    <p>Silakan tunggu sebentar lagi. Halaman akan dimuat ulang secara otomatis dalam <strong id="secText">{secs}</strong> detik.</p>
    <button type="button" id="retryBtn" class="btn" onclick="window.location.reload()">Muat Ulang Halaman</button>
  </div>
  <script>
    (function() {{
      var total = {secs};
      var left = total;
      var numEl = document.getElementById('secNum');
      var txtEl = document.getElementById('secText');
      var ring = document.getElementById('ringFg');
      var btn = document.getElementById('retryBtn');
      var circ = 289;
      var timer = setInterval(function() {{
        left = Math.max(0, left - 1);
        if (numEl) numEl.textContent = left;
        if (txtEl) txtEl.textContent = left;
        if (ring) ring.style.strokeDashoffset = String(circ * (1 - (left / total)));
        if (left <= 0) {{
          clearInterval(timer);
          if (btn) btn.classList.add('ready');
          window.location.reload();
        }}
      }}, 1000);
    }})();
  </script>
</body>
</html>"#,
                secs = secs
            );
            (StatusCode::TOO_MANY_REQUESTS, axum::response::Html(html)).into_response()
        } else {
            let error_body = serde_json::json!(RateLimitError {
                error: "Too Many Requests",
                message: format!(
                    "Terlalu banyak request. Silakan coba lagi dalam {} detik.",
                    window_remaining
                ),
                retry_after: window_remaining,
            });
            (StatusCode::TOO_MANY_REQUESTS, axum::Json(error_body)).into_response()
        };

        // Tambahkan rate limit headers
        let headers = response.headers_mut();
        if let Ok(val) = HeaderValue::from_str(&config.max_requests.to_string()) {
            headers.insert("X-RateLimit-Limit", val);
        }
        headers.insert("X-RateLimit-Remaining", HeaderValue::from_static("0"));
        if let Ok(val) = HeaderValue::from_str(&window_remaining.to_string()) {
            headers.insert("Retry-After", val);
        }

        return response;
    }

    // Lanjutkan ke handler berikutnya (counter sudah di-increment secara atomik di atas)
    let mut response = next.run(req).await;

    // Inject X-RateLimit-* headers ke response
    use axum::http::header::HeaderName;
    let headers = response.headers_mut();
    headers.insert(
        HeaderName::from_static("x-ratelimit-limit"),
        u64_to_header_value(config.max_requests as u64),
    );
    headers.insert(
        HeaderName::from_static("x-ratelimit-remaining"),
        u64_to_header_value(requests_remaining as u64),
    );

    response
}
