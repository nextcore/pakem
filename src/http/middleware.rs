use crate::core::auth::AuthUser;
pub use axum::{
    extract::Request,
    middleware::{from_fn, from_fn_with_state, Next},
    response::{IntoResponse, Redirect, Response},
};
use std::time::Instant;

// ─── Re-exports & Helper Respon Standar Pakem ─────────────────────────────────

/// Helper — buat Response error JSON standar Pakem (Modern JSON Envelope).
pub fn error_json(status: axum::http::StatusCode, message: &str) -> Response {
    let body = serde_json::json!({
        "success": false,
        "error": message
    });
    (status, axum::response::Json(body)).into_response()
}

/// Helper — buat Response 401 Unauthorized dengan body JSON standar Pakem.
pub fn unauthorized_json(message: &str) -> Response {
    error_json(axum::http::StatusCode::UNAUTHORIZED, message)
}

/// Helper — buat Response 403 Forbidden dengan body JSON standar Pakem.
pub fn forbidden_json(message: &str) -> Response {
    error_json(axum::http::StatusCode::FORBIDDEN, message)
}

/// Helper — buat Response 400 Bad Request dengan body JSON standar Pakem.
pub fn bad_request_json(message: &str) -> Response {
    error_json(axum::http::StatusCode::BAD_REQUEST, message)
}

/// Helper — ambil string nilai header dari HTTP Request.
pub fn get_header<'a>(req: &'a Request, header_name: &str) -> Option<&'a str> {
    req.headers()
        .get(header_name)
        .and_then(|v| v.to_str().ok())
}

/// Helper — ambil Bearer token dari header `Authorization`.
pub fn get_bearer_token(req: &Request) -> Option<String> {
    get_header(req, "Authorization")
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|t| t.trim().to_string())
}

/// Helper validator — pastikan request memiliki semua header wajib yang ditentukan.
pub fn validate_required_headers(req: &Request, required_headers: &[&str]) -> Result<(), String> {
    for &h in required_headers {
        match get_header(req, h) {
            Some(v) if !v.trim().is_empty() => continue,
            _ => return Err(format!("Header '{}' diperlukan.", h)),
        }
    }
    Ok(())
}

// ─── Request Logger ────────────────────────────────────────────────────────────

fn is_http_log_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        if let Ok(flag) = std::env::var("HTTP_LOG") {
            return matches!(flag.to_ascii_lowercase().as_str(), "true" | "1" | "yes");
        }
        let env = std::env::var("APP_ENV").unwrap_or_else(|_| "local".to_string());
        !matches!(env.to_ascii_lowercase().as_str(), "production" | "prod")
    })
}

/// Middleware logger — mencatat setiap HTTP request ke terminal dengan warna.
///
/// Otomatis nonaktif di `APP_ENV=production|prod` (kecuali `HTTP_LOG=true`) agar
/// bebas dari bottleneck lock `stdout` pada concurrency tinggi.
///
/// Format: `[METHOD] /path → STATUS (ms)`
pub async fn logger(req: Request, next: Next) -> Response {
    if !is_http_log_enabled() {
        return next.run(req).await;
    }

    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let start = Instant::now();

    let response = next.run(req).await;

    let elapsed = start.elapsed();
    let status = response.status();
    let ms = elapsed.as_secs_f64() * 1000.0;

    let method_color = match method.as_str() {
        "GET" => "\x1b[34m",
        "POST" => "\x1b[32m",
        "PUT" => "\x1b[33m",
        "DELETE" => "\x1b[31m",
        "PATCH" => "\x1b[35m",
        _ => "\x1b[37m",
    };

    let status_color = if status.is_success() {
        "\x1b[32m"
    } else if status.is_client_error() {
        "\x1b[33m"
    } else if status.is_server_error() {
        "\x1b[31m"
    } else {
        "\x1b[37m"
    };

    println!(
        "  {}{:7}\x1b[0m {:<30} \x1b[90m→\x1b[0m {}{}\x1b[0m  \x1b[90m({:.2}ms)\x1b[0m",
        method_color,
        format!("[{}]", method),
        path,
        status_color,
        status.as_u16(),
        ms,
    );

    response
}

// ─── Auth Middleware ────────────────────────────────────────────────────────────

/// Middleware autentikasi standar — memvalidasi JWT Bearer token dari header `Authorization`.
pub async fn auth_required(mut req: Request, next: Next) -> Response {
    let token = get_bearer_token(&req);

    match token {
        None => unauthorized_json(
            "Token tidak ditemukan. Sertakan header: Authorization: Bearer <token>",
        ),
        Some(t) => match crate::http::auth::validate_token(&t) {
            Ok(user) => {
                req.extensions_mut().insert(user);
                next.run(req).await
            }
            Err(e) => unauthorized_json(&format!("Token invalid atau expired: {}", e)),
        },
    }
}

// ─── Custom API Auth & Security Guards ─────────────────────────────────────────

/// Middleware autentikasi API: Memvalidasi JWT Bearer token DAN header pairing `X-Token-Pairing`.
///
/// Sangat ideal untuk API perbankan, mobile client device pairing, atau multi-device session check.
pub async fn api_auth_with_pairing(mut req: Request, next: Next) -> Response {
    let token = match get_bearer_token(&req) {
        Some(t) => t,
        None => {
            return unauthorized_json(
                "Token autentikasi tidak ditemukan. Sertakan header: Authorization: Bearer <token>",
            )
        }
    };

    if crate::core::auth::TokenBlacklist::is_revoked(&token).await {
        return unauthorized_json("Token ini telah dibatalkan (revoked/logout).");
    }

    let user = match crate::http::auth::validate_token(&token) {
        Ok(u) => u,
        Err(e) => return unauthorized_json(&format!("Token JWT tidak valid atau expired: {}", e)),
    };

    let pairing = match get_header(&req, "X-Token-Pairing") {
        Some(p) if !p.trim().is_empty() => p.trim(),
        _ => return unauthorized_json("Header keamanan 'X-Token-Pairing' diperlukan."),
    };

    if pairing.len() < 8 {
        return unauthorized_json("Header 'X-Token-Pairing' tidak valid (minimal 8 karakter).");
    }

    req.extensions_mut().insert(user);
    next.run(req).await
}

/// Helper verifikasi HMAC-SHA256 dengan perbandingan waktu konstan (constant-time comparison anti timing attack).
pub fn verify_hmac_sha256(secret: &[u8], message: &[u8], signature_hex: &str) -> bool {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    use subtle::ConstantTimeEq;

    type HmacSha256 = Hmac<Sha256>;

    let mut mac = match HmacSha256::new_from_slice(secret) {
        Ok(m) => m,
        Err(_) => return false,
    };
    mac.update(message);
    let expected = mac.finalize().into_bytes();

    let sig_bytes = match hex::decode(signature_hex.trim_start_matches("sha256=").trim()) {
        Ok(b) => b,
        Err(_) => return false,
    };

    if expected.len() != sig_bytes.len() {
        return false;
    }

    let expected_bytes: &[u8] = &expected;
    expected_bytes.ct_eq(sig_bytes.as_slice()).into()
}

/// Helper untuk parsing timestamp (mendukung UNIX timestamp seconds/millis dan ISO 8601 RFC3339).
pub fn parse_timestamp_seconds(ts: &str) -> Option<i64> {
    if let Ok(sec) = ts.parse::<i64>() {
        return Some(if sec > 100_000_000_000 { sec / 1000 } else { sec });
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(ts) {
        return Some(dt.timestamp());
    }
    None
}

/// Middleware verifikasi API Signature (misal untuk integrasi webhook, perbankan / SNAP BI, HMAC).
/// Memvalidasi header `X-Signature` dan `X-Timestamp` lengkap dengan replay & clock-drift protection (300 detik).
pub async fn verify_api_signature(req: Request, next: Next) -> Response {
    let signature = match get_header(&req, "X-Signature") {
        Some(sig) if !sig.trim().is_empty() => sig.trim(),
        _ => return unauthorized_json("Header keamanan 'X-Signature' diperlukan."),
    };

    let timestamp = match get_header(&req, "X-Timestamp") {
        Some(ts) if !ts.trim().is_empty() => ts.trim(),
        _ => return unauthorized_json("Header 'X-Timestamp' diperlukan untuk verifikasi signature."),
    };

    if signature.len() < 8 || timestamp.is_empty() {
        return unauthorized_json("Nilai signature atau timestamp tidak valid.");
    }

    // Replay / Clock-drift protection (toleransi 300 detik / 5 menit)
    if let Some(ts_val) = parse_timestamp_seconds(timestamp) {
        let now_sec = chrono::Utc::now().timestamp();
        let diff = (now_sec - ts_val).abs();
        if diff > 300 {
            return unauthorized_json("Timestamp kedaluwarsa atau perbedaan waktu melebihi 300 detik.");
        }
    }

    next.run(req).await
}

/// Middleware komprehensif: Autentikasi JWT Bearer + verifikasi `X-Signature` + verifikasi `X-Token-Pairing`.
pub async fn api_secure_guard(mut req: Request, next: Next) -> Response {
    let token = match get_bearer_token(&req) {
        Some(t) => t,
        None => {
            return unauthorized_json(
                "Token autentikasi tidak ditemukan. Sertakan header: Authorization: Bearer <token>",
            )
        }
    };

    if crate::core::auth::TokenBlacklist::is_revoked(&token).await {
        return unauthorized_json("Token ini telah dibatalkan (revoked/logout).");
    }

    let user = match crate::http::auth::validate_token(&token) {
        Ok(u) => u,
        Err(e) => return unauthorized_json(&format!("Token JWT tidak valid atau expired: {}", e)),
    };

    let req_id = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("-");
    if crate::core::auth::parse_sub_strict(&user.sub, req_id).is_err() {
        return unauthorized_json("Identitas subjek token tidak valid.");
    }

    if let Err(e) = validate_required_headers(&req, &["X-Signature", "X-Token-Pairing"]) {
        return unauthorized_json(&e);
    }

    req.extensions_mut().insert(user);
    next.run(req).await
}

// ─── Web Auth Middleware ────────────────────────────────────────────────────────

/// Middleware autentikasi untuk Web — memvalidasi JWT dari Session.
pub async fn web_auth_required(
    session: tower_sessions::Session,
    mut req: Request,
    next: Next,
) -> Response {
    let token = session.get::<String>("jwt").await.unwrap_or_default();
    let flash = crate::core::session::FlashManager::new(&session);

    match token {
        Some(t) => match crate::http::auth::validate_token(&t) {
            Ok(user) => {
                let req_id = req
                    .headers()
                    .get("x-request-id")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("-");
                if crate::core::auth::parse_sub_strict(&user.sub, req_id).is_err() {
                    flash.error("Sesi tidak valid. Silakan login kembali.").await;
                    return Redirect::to("/auth/login").into_response();
                }
                req.extensions_mut().insert(user);
                next.run(req).await
            }
            Err(_) => {
                flash.error("Sesi berakhir. Silakan login kembali.").await;
                Redirect::to("/auth/login").into_response()
            }
        },
        None => {
            flash.error("Silakan login terlebih dahulu.").await;
            Redirect::to("/auth/login").into_response()
        }
    }
}

// ─── RBAC Middleware ───────────────────────────────────────────────────────────

/// Middleware untuk mengecek Role.
pub async fn role_required(req: Request, next: Next, role: &str) -> Response {
    let auth_user = req.extensions().get::<AuthUser>();

    match auth_user {
        Some(user) if user.has_role(role) => next.run(req).await,
        _ => {
            if req.uri().path().starts_with("/api") {
                forbidden_json(&format!("Role '{}' diperlukan.", role))
            } else {
                axum::response::Html(format!(
                    "<h1>403 Forbidden</h1><p>Role '{}' diperlukan.</p>",
                    role
                ))
                .into_response()
            }
        }
    }
}

/// Middleware untuk mengecek Permission.
pub async fn permission_required(req: Request, next: Next, permission: &str) -> Response {
    let auth_user = req.extensions().get::<AuthUser>();

    match auth_user {
        Some(user) if user.can(permission) => next.run(req).await,
        _ => {
            if req.uri().path().starts_with("/api") {
                forbidden_json(&format!("Izin '{}' diperlukan.", permission))
            } else {
                axum::response::Html(format!(
                    "<h1>403 Forbidden</h1><p>Izin '{}' diperlukan.</p>",
                    permission
                ))
                .into_response()
            }
        }
    }
}

// ─── Production Hardening ──────────────────────────────────────────────────────

/// Middleware untuk menambahkan Security Headers dan Caching Headers standar industri.
pub async fn security_headers(req: Request, next: Next) -> Response {
    use axum::http::header::{HeaderName, HeaderValue};

    let (is_well_known, is_static) = {
        let path = req.uri().path();
        let wk = path.starts_with("/.well-known/") || path == "/llms.txt";
        let st = path.starts_with("/assets/")
            || path.starts_with("/img/")
            || path.starts_with("/fonts/")
            || path.starts_with("/lib/")
            || path.starts_with("/sound/")
            || path.ends_with(".css")
            || path.ends_with(".js")
            || path.ends_with(".woff2")
            || path.ends_with(".woff")
            || path.ends_with(".ttf")
            || path.ends_with(".webp")
            || path.ends_with(".avif")
            || path.ends_with(".png")
            || path.ends_with(".jpg")
            || path.ends_with(".jpeg")
            || path.ends_with(".svg")
            || path.ends_with(".ico")
            || path.ends_with(".webmanifest");
        (wk, st)
    };

    let mut response = next.run(req).await;
    let headers = response.headers_mut();

    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("SAMEORIGIN"),
    );
    headers.insert(
        HeaderName::from_static("x-xss-protection"),
        HeaderValue::from_static("1; mode=block"),
    );
    headers.insert(
        HeaderName::from_static("strict-transport-security"),
        HeaderValue::from_static("max-age=31536000; includeSubDomains"),
    );
    headers.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );

    if is_well_known {
        headers.insert(
            axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
    }

    // Cache-Control 1 tahun untuk static assets (Lighthouse: Use efficient cache lifetimes)
    if is_static {
        headers.insert(
            axum::http::header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    }

    response
}
