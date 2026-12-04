//! Konfigurasi terpusat Pakem Framework (`src/config/`).
//!
//! Seluruh konfigurasi dimuat **satu kali** saat aplikasi boot dari `.env` / environment variables
//! dengan nilai default yang aman dan konsisten, lalu di-cache di `OnceLock<PakemConfig>`
//! sehingga pembacaan di hot-path HTTP request bersifat zero-overhead (tanpa I/O dan tanpa syscall OS).

pub mod app;
pub mod auth;
pub mod cache;
pub mod cors;
pub mod database;
pub mod filesystem;
pub mod logging;
pub mod mail;
pub mod monitor;
pub mod queue;
pub mod rate_limit;

use std::sync::OnceLock;

pub use app::AppConfig;
pub use auth::AuthConfig;
pub use cache::CacheConfig;
pub use cors::CorsConfig;
pub use database::DatabaseConfig;
pub use filesystem::FilesystemConfig;
pub use logging::LoggingConfig;
pub use mail::MailConfig;
pub use monitor::MonitorConfig;
pub use queue::QueueConfig;
pub use rate_limit::RateLimitConfig;

static GLOBAL_CONFIG: OnceLock<PakemConfig> = OnceLock::new();

/// Root struktur konfigurasi terpadu Pakem Framework.
#[derive(Debug, Clone)]
pub struct PakemConfig {
    pub app: AppConfig,
    pub database: DatabaseConfig,
    pub auth: AuthConfig,
    pub cache: CacheConfig,
    pub cors: CorsConfig,
    pub queue: QueueConfig,
    pub filesystem: FilesystemConfig,
    pub mail: MailConfig,
    pub monitor: MonitorConfig,
    pub logging: LoggingConfig,
    pub rate_limit: RateLimitConfig,
}

impl PakemConfig {
    /// Memuat seluruh konfigurasi dari environment variables saat ini dengan fallback default.
    pub fn from_env() -> Self {
        Self {
            app: AppConfig::load(),
            database: DatabaseConfig::load(),
            auth: AuthConfig::load(),
            cache: CacheConfig::load(),
            cors: CorsConfig::load(),
            queue: QueueConfig::load(),
            filesystem: FilesystemConfig::load(),
            mail: MailConfig::load(),
            monitor: MonitorConfig::load(),
            logging: LoggingConfig::load(),
            rate_limit: RateLimitConfig::load(),
        }
    }
}

/// Memuat file `.env` (jika ada) dan menginisialisasi cache global `PakemConfig` satu kali.
pub fn init() -> &'static PakemConfig {
    GLOBAL_CONFIG.get_or_init(|| {
        let _ = dotenvy::dotenv();
        PakemConfig::from_env()
    })
}

/// Mengambil referensi `&'static PakemConfig` dari cache `OnceLock` (zero-overhead).
pub fn get() -> &'static PakemConfig {
    GLOBAL_CONFIG.get_or_init(PakemConfig::from_env)
}

/// Akses cepat ke konfigurasi aplikasi (`APP_*`).
pub fn app() -> &'static AppConfig {
    &get().app
}

/// Akses cepat ke konfigurasi database (`DB_*` / `DATABASE_URL`).
pub fn database() -> &'static DatabaseConfig {
    &get().database
}

/// Akses cepat ke konfigurasi autentikasi & hashing (`AUTH_*` / `JWT_*`).
pub fn auth() -> &'static AuthConfig {
    &get().auth
}

/// Akses cepat ke konfigurasi cache (`CACHE_DRIVER` / `REDIS_URL`).
pub fn cache() -> &'static CacheConfig {
    &get().cache
}

/// Akses cepat ke konfigurasi CORS (`CORS_*`).
pub fn cors() -> &'static CorsConfig {
    &get().cors
}

/// Akses cepat ke konfigurasi queue (`QUEUE_CONNECTION` / `REDIS_URL`).
pub fn queue() -> &'static QueueConfig {
    &get().queue
}

/// Akses cepat ke konfigurasi storage (`FILESYSTEM_DISK` / `AWS_*`).
pub fn filesystem() -> &'static FilesystemConfig {
    &get().filesystem
}

/// Akses cepat ke konfigurasi mailer (`MAIL_*`).
pub fn mail() -> &'static MailConfig {
    &get().mail
}

/// Akses cepat ke konfigurasi monitoring & Mini WAF (`MONITOR_*`, `WAF_*`).
pub fn monitor() -> &'static MonitorConfig {
    &get().monitor
}

/// Akses cepat ke konfigurasi logging (`LOG_*`).
pub fn logging() -> &'static LoggingConfig {
    &get().logging
}

/// Akses cepat ke konfigurasi rate limiter (`RATE_LIMIT_*`).
pub fn rate_limit() -> &'static RateLimitConfig {
    &get().rate_limit
}

// ─── Shared env parsing helpers (dipakai oleh seluruh sub-config) ─────────────

pub(crate) fn env_str(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

pub(crate) fn env_opt(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

pub(crate) fn env_bool(key: &str, default: bool) -> bool {
    match std::env::var(key).ok().map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("true") | Some("1") | Some("yes") | Some("on") => true,
        Some("false") | Some("0") | Some("no") | Some("off") => false,
        _ => default,
    }
}

pub(crate) fn env_parse<T: std::str::FromStr>(key: &str, default: T) -> T {
    std::env::var(key)
        .ok()
        .and_then(|v| v.trim().parse::<T>().ok())
        .unwrap_or(default)
}
