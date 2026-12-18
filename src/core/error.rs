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

    #[error("Validasi gagal: {message}")]
    ValidationMap {
        message: String,
        errors: HashMap<String, Vec<String>>,
    },

    #[error("Redirect")]
    RedirectResponse(String),

    #[error("Bad Request: {0}")]
    BadRequest(String),

    #[error("Payload terlalu besar: {0}")]
    PayloadTooLarge(String),

    #[error("{0}")]
    Generic(String),

    #[error("Akses tidak diizinkan")]
    Unauthorized,

    #[error("Akses ditolak (Forbidden): {0}")]
    Forbidden(String),

    #[error("Kesalahan internal server")]
    InternalServerError,
}

/// Hasilkan `request_id` ringkas untuk korelasi log dan respons error HTTP.
pub fn generate_request_id() -> String {
    let raw = uuid::Uuid::new_v4().simple().to_string();
    raw[..12].to_string()
}

impl AppError {
    /// Konversi `AppError` menjadi `Response` ter-sanitasi dengan konteks `route` dan `request_id`.
    ///
    /// Error database dan internal server dicatat penuh ke `tracing::error!` namun tidak pernah
    /// membocorkan teks SQL, nama tabel, atau stack trace ke klien HTTP.
    pub fn into_response_with_context(self, route: &str, request_id: &str) -> Response {
        let mut resp = match self {
            AppError::ValidationFields { message, errors } => {
                let body = Json(json!({
                    "success": false,
                    "message": message,
                    "errors": errors,
                    "request_id": request_id
                }));
                (StatusCode::UNPROCESSABLE_ENTITY, body).into_response()
            }
            AppError::ValidationMap { message, errors } => {
                let body = Json(json!({
                    "success": false,
                    "message": message,
                    "errors": errors,
                    "request_id": request_id
                }));
                (StatusCode::UNPROCESSABLE_ENTITY, body).into_response()
            }
            AppError::RedirectResponse(target) => {
                axum::response::Redirect::to(&target).into_response()
            }
            other => {
                let (status, message) = match other {
                    AppError::NotFound(msg) => (StatusCode::NOT_FOUND, msg),
                    AppError::DatabaseError(e) => {
                        tracing::error!(
                            request_id = %request_id,
                            route = %route,
                            error = ?e,
                            "Database error caught at boundary"
                        );
                        if matches!(e, sqlx::Error::PoolTimedOut) {
                            (
                                StatusCode::SERVICE_UNAVAILABLE,
                                "Koneksi database sedang sibuk, silakan coba lagi sebentar".to_string(),
                            )
                        } else {
                            (
                                StatusCode::INTERNAL_SERVER_ERROR,
                                crate::core::i18n::t("error.internal").to_string(),
                            )
                        }
                    }
                    AppError::ValidationError(msg) => (StatusCode::UNPROCESSABLE_ENTITY, msg),
                    AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
                    AppError::PayloadTooLarge(msg) => (StatusCode::PAYLOAD_TOO_LARGE, msg),
                    AppError::Generic(msg) => {
                        tracing::error!(
                            request_id = %request_id,
                            route = %route,
                            error = %msg,
                            "Application generic error caught at boundary"
                        );
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            crate::core::i18n::t("error.internal").to_string(),
                        )
                    }
                    AppError::Unauthorized => (
                        StatusCode::UNAUTHORIZED,
                        "Anda harus login terlebih dahulu".to_string(),
                    ),
                    AppError::Forbidden(msg) => (StatusCode::FORBIDDEN, msg),
                    AppError::InternalServerError => {
                        tracing::error!(
                            request_id = %request_id,
                            route = %route,
                            "Internal server error caught at boundary"
                        );
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            crate::core::i18n::t("error.internal").to_string(),
                        )
                    }
                    AppError::ValidationFields { .. }
                    | AppError::ValidationMap { .. }
                    | AppError::RedirectResponse(_) => unreachable!(),
                };

                let body = Json(json!({
                    "success": false,
                    "error": message,
                    "request_id": request_id
                }));

                (status, body).into_response()
            }
        };

        if let Ok(hv) = axum::http::HeaderValue::from_str(request_id) {
            resp.headers_mut().insert("X-Request-Id", hv);
        }
        resp
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let req_id = generate_request_id();
        self.into_response_with_context("-", &req_id)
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
