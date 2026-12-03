use super::{env_bool, env_opt, env_str};

/// Konfigurasi Mini Monitoring & Mini WAF (`MONITOR_*`, `WAF_*`).
#[derive(Debug, Clone)]
pub struct MonitorConfig {
    /// Aktifkan dashboard & telemetry monitoring (`MONITOR_ENABLED`, default: `true`).
    pub enabled: bool,
    /// Mode Mini WAF awal: `"monitor"` (default: catat & tampilkan peringatan), `"block"` (blokir 403), atau `"off"`.
    pub waf_mode: String,
    /// Role pengguna yang diizinkan mengakses monitoring di production (`MONITOR_ROLES`, default: `"developer,admin,superadmin"`).
    pub allowed_roles: Vec<String>,
    /// Token opsional untuk akses developer di production (`MONITOR_TOKEN`).
    pub access_token: Option<String>,
}

impl MonitorConfig {
    /// Memuat `MonitorConfig` dari `.env` / environment variables.
    pub fn load() -> Self {
        let allowed_roles = env_str("MONITOR_ROLES", "developer,admin,superadmin")
            .split(',')
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        Self {
            enabled: env_bool("MONITOR_ENABLED", true),
            waf_mode: env_str("WAF_MODE", "monitor").to_ascii_lowercase(),
            allowed_roles,
            access_token: env_opt("MONITOR_TOKEN"),
        }
    }
}
