use super::{env_bool, env_parse, env_str};

/// Konfigurasi inti aplikasi (`APP_*`).
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// Nama aplikasi (`APP_NAME`, default: `"Pakem"`).
    pub name: String,
    /// Environment aplikasi (`APP_ENV`, default: `"local"`).
    pub env: String,
    /// Mode debug (`APP_DEBUG`, default: `true` di non-production).
    pub debug: bool,
    /// Host/IP bind server HTTP (`APP_HOST`, default: `"127.0.0.1"`).
    pub host: String,
    /// Port server HTTP (`APP_PORT`, default: `8000`).
    pub port: u16,
    /// Base URL aplikasi (`APP_URL`, default: `"http://localhost:8000"`).
    pub url: String,
    /// Zona waktu aplikasi (`APP_TIMEZONE`, default: `"Asia/Jakarta"`).
    pub timezone: String,
    /// Bahasa default aplikasi (`APP_LOCALE`, default: `"id"`).
    pub locale: String,
    /// Kunci enkripsi & signing aplikasi (`APP_KEY`).
    pub key: String,
}

impl AppConfig {
    /// Memuat `AppConfig` dari `.env` / environment variables dengan nilai default.
    pub fn load() -> Self {
        let env = env_str("APP_ENV", "local");
        let default_debug = !env.eq_ignore_ascii_case("production");
        Self {
            name: env_str("APP_NAME", "Pakem"),
            env,
            debug: env_bool("APP_DEBUG", default_debug),
            host: env_str("APP_HOST", "127.0.0.1"),
            port: env_parse("APP_PORT", 8000),
            url: env_str("APP_URL", "http://localhost:8000"),
            timezone: env_str("APP_TIMEZONE", "Asia/Jakarta"),
            locale: env_str("APP_LOCALE", "id"),
            key: env_str("APP_KEY", ""),
        }
    }

    /// Bernilai `true` jika aplikasi berjalan di `APP_ENV=production`.
    pub fn is_production(&self) -> bool {
        self.env.eq_ignore_ascii_case("production")
    }

    /// Memeriksa apakah `APP_KEY` sudah diisi dengan kunci yang bukan placeholder/kosong.
    pub fn has_secure_key(&self) -> bool {
        let k = self.key.trim();
        !k.is_empty()
            && k != "pakem-super-secret-key-change-me-in-production"
            && k != "change-this-to-32-char-random-secret"
            && k.len() >= 16
    }
}
