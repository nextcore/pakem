use std::collections::HashMap;
use std::sync::Arc;

/// ConfigManager menyimpan semua konfigurasi aplikasi yang dimuat dari .env atau file lain.
pub struct ConfigManager {
    settings: HashMap<String, String>,
}

impl Default for ConfigManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfigManager {
    /// Inisialisasi ConfigManager dengan memuat data dari environment variables.
    pub fn new() -> Self {
        let mut settings = HashMap::new();

        // Muat semua environment variables ke dalam HashMap
        for (key, value) in std::env::vars() {
            settings.insert(key, value);
        }

        Self { settings }
    }

    /// Set atau override nilai konfigurasi secara programatik.
    pub fn set(&mut self, key: &str, value: &str) {
        self.settings.insert(key.to_string(), value.to_string());
    }

    /// Ambil nilai konfigurasi berdasarkan key.
    /// Contoh: config.get("APP_NAME")
    pub fn get(&self, key: &str) -> Option<String> {
        self.settings.get(key).cloned()
    }

    /// Ambil nilai konfigurasi dengan fallback default.
    pub fn get_or(&self, key: &str, default: &str) -> String {
        self.settings
            .get(key)
            .cloned()
            .unwrap_or_else(|| default.to_string())
    }

    /// Ambil nilai konfigurasi sebagai integer.
    pub fn get_int(&self, key: &str, default: i32) -> i32 {
        self.get(key)
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(default)
    }

    /// Ambil nilai konfigurasi sebagai boolean.
    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.get(key).as_deref() {
            Some("true") | Some("1") | Some("yes") => true,
            Some("false") | Some("0") | Some("no") => false,
            _ => default,
        }
    }
    /// Membangun DATABASE_URL dari variabel DB_* ala Laravel atau mengambil langsung dari DATABASE_URL.
    pub fn get_db_url(&self) -> String {
        // 1. Jika DATABASE_URL sudah ada di .env secara eksplisit dan valid, gunakan itu (prioritas).
        if let Some(explicit) = self.get("DATABASE_URL") {
            let trimmed = explicit.trim();
            if !trimmed.is_empty() {
                if trimmed.contains("://")
                    || trimmed.starts_with("sqlite:")
                    || trimmed.starts_with("jdbc:")
                    || trimmed.to_ascii_lowercase().starts_with("server=")
                {
                    return trimmed.to_string();
                } else if trimmed.ends_with(".sqlite")
                    || trimmed.ends_with(".db")
                    || trimmed.starts_with("./")
                    || trimmed.starts_with('/')
                    || trimmed.contains(":\\")
                    || trimmed.contains(":/")
                {
                    // Fallback jika user menulis DATABASE_URL=database.sqlite tanpa prefix sqlite:
                    return if trimmed.starts_with("./") || trimmed.starts_with('/') || trimmed.contains(":\\") || trimmed.contains(":/") {
                        format!("sqlite:{}", trimmed)
                    } else {
                        format!("sqlite:./{}", trimmed)
                    };
                }
            }
        }

        // 2. Format dinamis ala Laravel (DB_CONNECTION, DB_HOST, DB_PORT, DB_DATABASE, DB_USERNAME, DB_PASSWORD)
        let raw_conn = self.get_or("DB_CONNECTION", "sqlite");
        let connection = if raw_conn.trim().is_empty() {
            "sqlite".to_string()
        } else {
            raw_conn.trim().to_lowercase()
        };

        match connection.as_str() {
            "sqlite" | "sqlite3" => {
                let raw_db = self.get_or("DB_DATABASE", "./database.sqlite");
                let db = if raw_db.trim().is_empty() { "./database.sqlite" } else { raw_db.trim() };
                if db.starts_with("sqlite:") {
                    db.to_string()
                } else if db.starts_with("./") || db.starts_with('/') || db.contains(":\\") || db.contains(":/") {
                    format!("sqlite:{}", db)
                } else {
                    format!("sqlite:./{}", db)
                }
            }
            "mysql" | "mariadb" => {
                let host = self.get_or("DB_HOST", "127.0.0.1");
                let port = self.get_or("DB_PORT", "3306");
                let user = self.get_or("DB_USERNAME", "root");
                let pass = self.get_or("DB_PASSWORD", "");
                let db = self.get_or("DB_DATABASE", "pakem");
                let auth = if pass.is_empty() { user } else { format!("{}:{}", user, pass) };
                format!("mysql://{}@{}:{}/{}", auth, host, port, db)
            }
            "postgres" | "postgresql" | "pgsql" | "pg" => {
                let host = self.get_or("DB_HOST", "127.0.0.1");
                let port = self.get_or("DB_PORT", "5432");
                let user = self.get_or("DB_USERNAME", "postgres");
                let pass = self.get_or("DB_PASSWORD", "");
                let db = self.get_or("DB_DATABASE", "pakem");
                let auth = if pass.is_empty() { user } else { format!("{}:{}", user, pass) };
                format!("postgres://{}@{}:{}/{}", auth, host, port, db)
            }
            "mssql" | "sqlserver" | "sqlsrv" => {
                let host = self.get_or("DB_HOST", "127.0.0.1");
                let port = self.get_or("DB_PORT", "1433");
                let user = self.get_or("DB_USERNAME", "sa");
                let pass = self.get_or("DB_PASSWORD", "");
                let db = self.get_or("DB_DATABASE", "pakem");
                let trust = self.get_or("DB_TRUST_CERT", "true");
                format!(
                    "jdbc:sqlserver://{}:{};user={};password={};database={};trustServerCertificate={}",
                    host, port, user, pass, db, trust
                )
            }
            _ => {
                let fallback = self.get_or("DATABASE_URL", "sqlite:./database.sqlite");
                let trimmed = fallback.trim();
                if trimmed.contains("://")
                    || trimmed.starts_with("sqlite:")
                    || trimmed.starts_with("jdbc:")
                    || trimmed.to_ascii_lowercase().starts_with("server=")
                {
                    trimmed.to_string()
                } else if trimmed.starts_with("./") || trimmed.starts_with('/') || trimmed.contains(":\\") || trimmed.contains(":/") {
                    format!("sqlite:{}", trimmed)
                } else {
                    format!("sqlite:./{}", trimmed)
                }
            }
        }
    }
}

/// Helper untuk memudahkan akses config jika menggunakan Arc.
pub type Config = Arc<ConfigManager>;
