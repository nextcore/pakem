use super::{env_opt, env_str};

/// Konfigurasi antrean tugas (`QUEUE_CONNECTION`, `REDIS_URL`).
#[derive(Debug, Clone)]
pub struct QueueConfig {
    /// Driver queue: `database` atau `redis` (`QUEUE_CONNECTION` / `QUEUE_DRIVER`, default: `"database"`).
    pub connection: String,
    /// URL koneksi Redis untuk driver `redis` (`REDIS_URL`).
    pub redis_url: String,
}

impl QueueConfig {
    /// Memuat `QueueConfig` dari `.env` / environment variables dengan nilai default.
    pub fn load() -> Self {
        let connection = env_opt("QUEUE_CONNECTION")
            .or_else(|| env_opt("QUEUE_DRIVER"))
            .unwrap_or_else(|| "database".to_string())
            .to_lowercase();

        Self {
            connection,
            redis_url: env_str("REDIS_URL", "redis://127.0.0.1:6379/0"),
        }
    }
}
