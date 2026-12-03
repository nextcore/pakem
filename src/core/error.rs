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
    /// Jika `None`, langsung mengembalikan `Err(AppError::NotFound(message))` (HTTP 404).
    ///
    /// # Contoh di Controller:
    /// ```rust,ignore
    /// let user = User::find(req.db(), id).await?.or_404("User tidak ditemukan")?;
    /// req.ok(user)
    /// ```
    fn or_404(self, message: &str) -> Result<T, AppError>;
}

impl<T> OptionExt<T> for Option<T> {
    fn or_404(self, message: &str) -> Result<T, AppError> {
        match self {
            Some(val) => Ok(val),
            None => Err(AppError::NotFound(message.to_string())),
        }
    }
}
