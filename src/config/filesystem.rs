use super::{env_opt, env_parse, env_str};

/// Konfigurasi penyimpanan berkas (`FILESYSTEM_DISK`, `UPLOAD_MAX_SIZE_MB`, `AWS_*`).
#[derive(Debug, Clone)]
pub struct FilesystemConfig {
    /// Disk default: `local`, `public`, atau `s3` (`FILESYSTEM_DISK` / `STORAGE_DISK`, default: `"local"`).
    pub disk: String,
    /// Batas maksimal ukuran upload dalam MB (`UPLOAD_MAX_SIZE_MB`, default: `10`).
    pub max_upload_mb: u64,
    /// Region S3 (`AWS_DEFAULT_REGION`, default: `"us-east-1"`).
    pub s3_region: String,
    /// Bucket S3 (`AWS_BUCKET`).
    pub s3_bucket: Option<String>,
    /// Custom endpoint S3 / MinIO / R2 / RustFS (`AWS_ENDPOINT`).
    pub s3_endpoint: Option<String>,
}

impl FilesystemConfig {
    /// Memuat `FilesystemConfig` dari `.env` / environment variables dengan nilai default.
    pub fn load() -> Self {
        let disk = env_opt("FILESYSTEM_DISK")
            .or_else(|| env_opt("STORAGE_DISK"))
            .unwrap_or_else(|| "local".to_string())
            .to_lowercase();

        Self {
            disk,
            max_upload_mb: env_parse("UPLOAD_MAX_SIZE_MB", 10),
            s3_region: env_str("AWS_DEFAULT_REGION", "us-east-1"),
            s3_bucket: env_opt("AWS_BUCKET"),
            s3_endpoint: env_opt("AWS_ENDPOINT"),
        }
    }
}
