use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use std::collections::HashMap;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Data tidak ditemukan: {0}")]
    NotFound(String),

    #[error("Terjadi kesalahan database: {0}")]
    DatabaseError(#[from] sqlx::Error),

    #[error("Validasi gagal: {0}")]
    ValidationError(String),

    #[error("Validasi gagal: {message}")]
    ValidationFields {
        message: String,
        errors: HashMap<String, String>,
    },

    #[error("Bad Request: {0}")]
    BadRequest(String),

    #[error("{0}")]
    Generic(String),

    #[error("Akses tidak diizinkan")]
    Unauthorized,

    #[error("Akses ditolak (Forbidden): {0}")]
    Forbidden(String),

    #[error("Kesalahan internal server")]
    InternalServerError,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::ValidationFields { message, errors } => {
                let body = Json(json!({
                    "success": false,
                    "message": message,
                    "errors": errors
                }));
                (StatusCode::UNPROCESSABLE_ENTITY, body).into_response()
            }
            other => {
                let (status, message) = match other {
                    AppError::NotFound(msg) => (StatusCode::NOT_FOUND, msg),
                    AppError::DatabaseError(e) => {
                        // Sembunyikan detail teknis di log, tampilkan pesan umum di response
                        tracing::error!("Database Error: {:?}", e);
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "Masalah koneksi database".to_string(),
                        )
                    }
                    AppError::ValidationError(msg) => (StatusCode::UNPROCESSABLE_ENTITY, msg),
                    AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
                    AppError::Generic(msg) => {
                        tracing::error!("Application Generic Error: {}", msg);
                        (StatusCode::INTERNAL_SERVER_ERROR, msg)
                    }
                    AppError::Unauthorized => (
                        StatusCode::UNAUTHORIZED,
                        "Anda harus login terlebih dahulu".to_string(),
                    ),
                    AppError::Forbidden(msg) => (StatusCode::FORBIDDEN, msg),
                    AppError::InternalServerError => {
                        tracing::error!("Internal Server Error");
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            "Kesalahan internal server".to_string(),
                        )
                    }
                    AppError::ValidationFields { .. } => unreachable!(),
                };

                let body = Json(json!({
                    "success": false,
                    "error": message
                }));

                (status, body).into_response()
            }
        }
    }
}

/// Type alias ergonomis untuk Service Layer yang mengembalikan domain result atau `AppError`.
pub type ServiceResult<T> = std::result::Result<T, AppError>;

impl From<String> for AppError {
    fn from(error: String) -> Self {
        AppError::Generic(error)
    }
}

impl From<validator::ValidationErrors> for AppError {
    fn from(err: validator::ValidationErrors) -> Self {
        use crate::core::validation::Validatable;
        AppError::ValidationFields {
            message: "Validasi gagal.".to_string(),
            errors: err.to_map(),
        }
    }
}

/// Helper extension untuk Option<T> agar menghasilkan HTTP 404 otomatis jika None.
pub trait OptionExt<T> {
    /// Mengonversi `Option<T>` menjadi `Result<T, AppError>`.
    /// Jika `Some(val)`, mengembalikan `Ok(val)`.
    /// Jika `None`, mengembalikan `Err(AppError::NotFound("<nama> tidak ditemukan"))` (HTTP 404).
    ///
    /// # Contoh di Controller:
    /// ```rust,ignore
    /// let post = Post::find(req.db(), id).await?.or_404("Postingan")?;
    /// req.ok(post)
    /// ```
    fn or_404(self, nama: &str) -> Result<T, AppError>;
}

impl<T> OptionExt<T> for Option<T> {
    fn or_404(self, nama: &str) -> Result<T, AppError> {
        self.ok_or_else(|| {
            if nama.to_ascii_lowercase().contains("tidak ditemukan") {
                AppError::NotFound(nama.to_string())
            } else {
                AppError::NotFound(format!("{nama} tidak ditemukan"))
            }
        })
    }
}

/// Extension untuk `TableQueryBuilder` agar mendukung `.first_or_404("Resource")` langsung di handler.
#[allow(async_fn_in_trait)]
pub trait TableQueryBuilderExt {
    async fn first_or_404(&self, nama: &str) -> Result<crate::database::row::Row, AppError>;
}

impl TableQueryBuilderExt for crate::database::transaction::TableQueryBuilder {
    async fn first_or_404(&self, nama: &str) -> Result<crate::database::row::Row, AppError> {
        self.first().await?.or_404(nama)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[test]
    fn test_option_ext_or_404_ok_and_err_message() {
        assert_eq!(Some(42).or_404("A").unwrap(), 42);

        let err = None::<i32>.or_404("A").unwrap_err();
        match &err {
            AppError::NotFound(msg) => assert_eq!(msg, "A tidak ditemukan"),
            other => panic!("Expected NotFound, got {:?}", other),
        }

        // Kompatibilitas pesan penuh yang sudah mengandung "tidak ditemukan"
        let legacy = None::<i32>.or_404("User tidak ditemukan").unwrap_err();
        match legacy {
            AppError::NotFound(msg) => assert_eq!(msg, "User tidak ditemukan"),
            other => panic!("Expected NotFound, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_app_error_not_found_response_json_and_status() {
        let resp = None::<i32>.or_404("A").unwrap_err().into_response();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let body = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], false);
        assert_eq!(json["error"], "A tidak ditemukan");
    }
}
