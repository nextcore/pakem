use super::{env_bool, env_str};

/// Konfigurasi logging aplikasi (`LOG_LEVEL`, `LOG_TO_FILE`).
#[derive(Debug, Clone)]
pub struct LoggingConfig {
    /// Level log (`LOG_LEVEL`, default: `"info"`).
    pub level: String,
    /// Simpan log ke file (`LOG_TO_FILE`, default: `true`).
    pub to_file: bool,
}

impl LoggingConfig {
    /// Memuat `LoggingConfig` dari `.env` / environment variables dengan nilai default.
    pub fn load() -> Self {
        Self {
            level: env_str("LOG_LEVEL", "info").to_lowercase(),
            to_file: env_bool("LOG_TO_FILE", true),
        }
    }
}
