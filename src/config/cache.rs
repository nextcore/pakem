use super::env_str;

/// Konfigurasi cache (`CACHE_DRIVER`, `REDIS_URL`).
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Driver cache: `moka` atau `redis` (`CACHE_DRIVER`, default: `"moka"`).
    pub driver: String,
    /// URL koneksi Redis (`REDIS_URL`, default: `"redis://127.0.0.1:6379/0"`).
    pub redis_url: String,
}

impl CacheConfig {
    /// Memuat `CacheConfig` dari `.env` / environment variables dengan nilai default.
    pub fn load() -> Self {
        Self {
            driver: env_str("CACHE_DRIVER", "moka").to_lowercase(),
            redis_url: env_str("REDIS_URL", "redis://127.0.0.1:6379/0"),
        }
    }
}
