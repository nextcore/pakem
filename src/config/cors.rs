use super::{env_bool, env_str};

/// Konfigurasi CORS (`CORS_*`).
/// Secara default `allowed_origins` kosong (tidak aktif / zero-overhead) kecuali disetel di `.env`.
#[derive(Debug, Clone)]
pub struct CorsConfig {
    /// Daftar origin yang diizinkan, dipisahkan koma (`CORS_ALLOWED_ORIGINS`, contoh: `"*"` atau `"http://localhost:3000,https://app.example.com"`).
    pub allowed_origins: Vec<String>,
    /// Izinkan credentials/cookies lintas-origin (`CORS_ALLOW_CREDENTIALS`, default: `false`).
    pub allow_credentials: bool,
}

impl CorsConfig {
    /// Memuat `CorsConfig` dari `.env` / environment variables.
    pub fn load() -> Self {
        let allowed_origins = env_str("CORS_ALLOWED_ORIGINS", "")
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        Self {
            allowed_origins,
            allow_credentials: env_bool("CORS_ALLOW_CREDENTIALS", false),
        }
    }

    /// Mengembalikan `true` jika `CORS_ALLOWED_ORIGINS` disetel.
    pub fn is_active(&self) -> bool {
        !self.allowed_origins.is_empty()
    }
}
