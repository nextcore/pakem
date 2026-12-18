use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
    routing::post,
    Router,
};
use pakem::core::error::{AppError, OptionExt};
use pakem::core::request::PakemResult;
use pakem::core::validation::ValidatedJson;
use serde::Deserialize;
use serde_json::{json, Value};
use tower::ServiceExt;
use validator::Validate;

#[derive(Debug, Deserialize, Validate)]
struct CreateUserPayload {
    #[validate(length(min = 3, message = "Nama minimal 3 karakter."))]
    name: String,
    #[validate(email(message = "Email tidak valid."))]
    email: String,
}

async fn create_user(ValidatedJson(payload): ValidatedJson<CreateUserPayload>) -> PakemResult {
    Ok(axum::Json(json!({
        "success": true,
        "data": {
            "name": payload.name,
            "email": payload.email
        }
    }))
    .into_response())
}

async fn trigger_not_found() -> PakemResult {
    let item: Option<String> = None;
    let _found = item.or_404("Item tidak ditemukan")?;
    unreachable!()
}

use axum::response::IntoResponse;

fn test_app() -> Router {
    Router::new()
        .route("/users", post(create_user))
        .route("/missing", post(trigger_not_found))
}

async fn read_json(res: axum::response::Response) -> (StatusCode, Value) {
    let status = res.status();
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&bytes).unwrap();
    (status, val)
}

#[tokio::test]
async fn validated_json_accepts_valid_payload() {
    let req = Request::builder()
        .method("POST")
        .uri("/users")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"name":"Budi","email":"budi@pakem.my.id"}"#))
        .unwrap();

    let (status, body) = read_json(test_app().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["success"], true);
    assert_eq!(body["data"]["name"], "Budi");
}

#[tokio::test]
async fn validated_json_returns_422_and_field_errors_map() {
    let req = Request::builder()
        .method("POST")
        .uri("/users")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"name":"Al","email":"bukan-email"}"#))
        .unwrap();

    let (status, body) = read_json(test_app().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["success"], false);
    assert_eq!(body["message"], "Validasi gagal.");
    assert_eq!(body["errors"]["name"], "Nama minimal 3 karakter.");
    assert_eq!(body["errors"]["email"], "Email tidak valid.");
}

#[tokio::test]
async fn validated_json_returns_400_with_parse_context_on_malformed_json() {
    let req = Request::builder()
        .method("POST")
        .uri("/users")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"name": "Budi""#))
        .unwrap();

    let (status, body) = read_json(test_app().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["success"], false);
    let err_msg = body["error"].as_str().unwrap();
    assert!(err_msg.starts_with("Format JSON tidak valid:"));
}

#[tokio::test]
async fn app_error_not_found_and_validation_error_use_modern_envelope() {
    let req = Request::builder()
        .method("POST")
        .uri("/missing")
        .body(Body::empty())
        .unwrap();

    let (status, body) = read_json(test_app().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["success"], false);
    assert_eq!(body["error"], "Item tidak ditemukan");
    assert!(body["request_id"].as_str().is_some_and(|s| !s.is_empty()));

    let (val_status, val_body) =
        read_json(AppError::ValidationError("Input tidak valid".to_string()).into_response()).await;
    assert_eq!(val_status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(val_body["success"], false);
    assert_eq!(val_body["error"], "Input tidak valid");
    assert!(val_body["request_id"].as_str().is_some_and(|s| !s.is_empty()));
}

#[tokio::test]
async fn app_error_conversions_and_safe_database_masking() {
    let (s_unauth, b_unauth) = read_json(AppError::Unauthorized.into_response()).await;
    assert_eq!(s_unauth, StatusCode::UNAUTHORIZED);
    assert_eq!(b_unauth["success"], false);

    let (s_forbid, b_forbid) =
        read_json(AppError::Forbidden("Dilarang".to_string()).into_response()).await;
    assert_eq!(s_forbid, StatusCode::FORBIDDEN);
    assert_eq!(b_forbid["success"], false);
    assert_eq!(b_forbid["error"], "Dilarang");
    assert!(b_forbid["request_id"].as_str().is_some_and(|s| !s.is_empty()));

    let (s_db, b_db) =
        read_json(AppError::from(sqlx::Error::RowNotFound).into_response()).await;
    assert_eq!(s_db, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(b_db["success"], false);
    assert_eq!(b_db["error"], pakem::core::i18n::t("error.internal"));
    assert!(b_db["request_id"].as_str().is_some_and(|s| !s.is_empty()));

    let (s_str, b_str) =
        read_json(AppError::from("Kesalahan bisnis".to_string()).into_response()).await;
    assert_eq!(s_str, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(b_str["success"], false);
    assert_eq!(b_str["error"], pakem::core::i18n::t("error.internal"));
    assert!(b_str["request_id"].as_str().is_some_and(|s| !s.is_empty()));
}

#[tokio::test]
async fn middleware_error_helpers_and_custom_api_response_work() {
    use pakem::core::response::ApiResponse;
    use pakem::http::middleware::{bad_request_json, forbidden_json, unauthorized_json};

    let (s1, b1) = read_json(unauthorized_json("Token expired")).await;
    assert_eq!(s1, StatusCode::UNAUTHORIZED);
    assert_eq!(b1, json!({ "success": false, "error": "Token expired" }));

    let (s2, b2) = read_json(forbidden_json("Akses ditolak")).await;
    assert_eq!(s2, StatusCode::FORBIDDEN);
    assert_eq!(b2, json!({ "success": false, "error": "Akses ditolak" }));

    let (s3, b3) = read_json(bad_request_json("Payload salah")).await;
    assert_eq!(s3, StatusCode::BAD_REQUEST);
    assert_eq!(b3, json!({ "success": false, "error": "Payload salah" }));

    // Custom BPJS-style ApiResponse remains intact for opt-in callers
    let (s4, b4) = read_json(ApiResponse::success(json!({ "id": 1 })).into_response()).await;
    assert_eq!(s4, StatusCode::OK);
    assert_eq!(b4["metaData"]["code"], "200");
    assert_eq!(b4["response"]["id"], 1);
}
