use super::{env_parse, env_str};

/// Konfigurasi pengiriman email (`MAIL_*`).
#[derive(Debug, Clone)]
pub struct MailConfig {
    /// Driver mailer: `log` atau `smtp` (`MAIL_DRIVER`, default: `"log"`).
    pub driver: String,
    /// Host SMTP (`MAIL_HOST`, default: `"127.0.0.1"`).
    pub host: String,
    /// Port SMTP (`MAIL_PORT`, default: `1025`).
    pub port: u16,
    /// Alamat pengirim default (`MAIL_FROM_ADDRESS`, default: `"hello@example.com"`).
    pub from_address: String,
    /// Nama pengirim default (`MAIL_FROM_NAME`, default: `"Pakem"`).
    pub from_name: String,
}

impl MailConfig {
    /// Memuat `MailConfig` dari `.env` / environment variables dengan nilai default.
    pub fn load() -> Self {
        Self {
            driver: env_str("MAIL_DRIVER", "log").to_lowercase(),
            host: env_str("MAIL_HOST", "127.0.0.1"),
            port: env_parse("MAIL_PORT", 1025),
            from_address: env_str("MAIL_FROM_ADDRESS", "hello@example.com"),
            from_name: env_str("MAIL_FROM_NAME", "Pakem"),
        }
    }
}
