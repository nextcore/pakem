use super::env_parse;

/// Konfigurasi rate limiting (`RATE_LIMIT_MAX`, `RATE_LIMIT_WINDOW`).
#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    /// Jumlah maksimum request per window (`RATE_LIMIT_MAX`, default: `60`).
    pub max_requests: u64,
    /// Durasi window dalam detik (`RATE_LIMIT_WINDOW`, default: `60`).
    pub window_seconds: u64,
}

impl RateLimitConfig {
    /// Memuat `RateLimitConfig` dari `.env` / environment variables dengan nilai default.
    pub fn load() -> Self {
        Self {
            max_requests: env_parse("RATE_LIMIT_MAX", 60),
            window_seconds: env_parse("RATE_LIMIT_WINDOW", 60),
        }
    }
}
