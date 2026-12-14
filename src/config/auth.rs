use super::{env_bool, env_opt, env_parse, env_str};

/// Konfigurasi autentikasi, password hashing, dan JWT (`AUTH_*` / `JWT_*`).
#[derive(Debug, Clone)]
pub struct AuthConfig {
    /// Aktifkan hashing Tri-Layer Pakem (`Sandi A-N + HMAC Pepper + Bcrypt`).
    /// Default `false` agar menggunakan full standard Bcrypt secara langsung.
    pub tri_layer: bool,
    /// Cost factor Bcrypt (`AUTH_BCRYPT_COST`, default: `12`).
    pub bcrypt_cost: u32,
    /// Izinkan verifikasi hash legacy lemah SHA-1 / MD5 (`AUTH_ALLOW_LEGACY_WEAK_HASH`, default: `true`).
    pub allow_legacy_weak_hash: bool,
    /// Secret JWT (`JWT_SECRET`, fallback ke `APP_KEY` jika kosong).
    pub jwt_secret: String,
    /// Masa berlaku token JWT dalam detik (`JWT_TTL`, default: `86400` = 24 jam).
    pub jwt_ttl_seconds: u64,
    /// Daftar key cadangan untuk verifikasi lintas aplikasi / rotasi key (`AUTH_FALLBACK_KEYS`).
    pub fallback_keys: Vec<String>,
    /// Durasi idle logout otomatis session web dalam menit (`SESSION_LIFETIME`, default: `120` menit).
    pub session_lifetime_minutes: i64,
    /// Flag cookie HTTPS-only untuk session web (`SESSION_SECURE_COOKIE`, default: `false`).
    pub session_secure_cookie: bool,
}

impl AuthConfig {
    /// Memuat `AuthConfig` dari `.env` / environment variables dengan nilai default.
    pub fn load() -> Self {
        let app_key = env_opt("APP_KEY");
        let jwt_secret = env_opt("JWT_SECRET")
            .or(app_key)
            .unwrap_or_else(|| "secret".to_string());

        let fallback_keys = env_str("AUTH_FALLBACK_KEYS", "")
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        Self {
            tri_layer: env_bool("AUTH_TRI_LAYER", false),
            bcrypt_cost: env_parse("AUTH_BCRYPT_COST", bcrypt::DEFAULT_COST).clamp(4, 31),
            allow_legacy_weak_hash: env_bool("AUTH_ALLOW_LEGACY_WEAK_HASH", true),
            jwt_secret,
            jwt_ttl_seconds: env_parse("JWT_TTL", 86400),
            fallback_keys,
            session_lifetime_minutes: env_parse::<i64>("SESSION_LIFETIME", 120).max(1),
            session_secure_cookie: env_bool("SESSION_SECURE_COOKIE", false),
        }
    }
}
