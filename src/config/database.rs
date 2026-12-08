use super::{env_opt, env_parse, env_str};

/// Konfigurasi koneksi database (`DB_*` & `DATABASE_URL`).
#[derive(Debug, Clone)]
pub struct DatabaseConfig {
    /// Driver database: `sqlite`, `pgsql`, `mysql`, `sqlsrv` (`DB_CONNECTION`, default: `"sqlite"`).
    pub connection: String,
    /// URL koneksi eksplisit jika disetel (`DATABASE_URL`).
    pub url: Option<String>,
    /// Host database (`DB_HOST`, default: `"127.0.0.1"`).
    pub host: String,
    /// Port database (`DB_PORT`, otomatis mengikuti driver bila kosong).
    pub port: u16,
    /// Nama database atau path file SQLite (`DB_DATABASE`, default: `"./database.sqlite"`).
    pub database: String,
    /// Username database (`DB_USERNAME`).
    pub username: String,
    /// Password database (`DB_PASSWORD`).
    pub password: String,
    /// Opsi trust certificate untuk SQL Server (`DB_TRUST_CERT`, default: `"true"`).
    pub trust_cert: String,
    /// Opsi enkripsi untuk SQL Server (`DB_ENCRYPT`, misal `"DANGER_PLAINTEXT"` atau `"true"`).
    pub encrypt: Option<String>,
    /// Maksimum koneksi pool (`DB_MAX_CONNECTIONS`, default: `10`).
    pub max_connections: u32,
    /// Minimum koneksi pool (`DB_MIN_CONNECTIONS`, default: `1`).
    pub min_connections: u32,
}

impl DatabaseConfig {
    /// Memuat `DatabaseConfig` dari `.env` / environment variables dengan nilai default.
    pub fn load() -> Self {
        let connection = env_str("DB_CONNECTION", "sqlite").to_lowercase();
        let default_port = match connection.as_str() {
            "pgsql" | "postgres" | "postgresql" => 5432,
            "mysql" | "mariadb" => 3306,
            "sqlsrv" | "mssql" => 1433,
            _ => 0,
        };
        let default_db = if connection == "sqlite" || connection == "sqlite3" {
            "./database.sqlite"
        } else {
            "pakem_db"
        };

        Self {
            connection,
            url: env_opt("DATABASE_URL"),
            host: env_str("DB_HOST", "127.0.0.1"),
            port: env_parse("DB_PORT", default_port),
            database: env_str("DB_DATABASE", default_db),
            username: env_str("DB_USERNAME", ""),
            password: env_str("DB_PASSWORD", ""),
            trust_cert: env_str("DB_TRUST_CERT", "true"),
            encrypt: env_opt("DB_ENCRYPT"),
            max_connections: env_parse("DB_MAX_CONNECTIONS", 10),
            min_connections: env_parse("DB_MIN_CONNECTIONS", 1),
        }
    }
}
