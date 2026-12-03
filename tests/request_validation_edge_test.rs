use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Router,
};
use pakem::core::request::{ApiRequest, PakemResult};
use pakem::core::validation::{ValidatedForm, ValidatedJson};
use pakem::testing::TestApp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tower::ServiceExt;
use validator::{Validate, ValidationError};

fn validate_not_reserved(username: &str) -> Result<(), ValidationError> {
    if username.eq_ignore_ascii_case("admin") {
        let mut err = ValidationError::new("reserved");
        err.message = Some("Username 'admin' tidak boleh dipakai.".into());
        return Err(err);
    }
    Ok(())
}

#[derive(Debug, Deserialize, Serialize, Validate)]
struct EdgeDto {
    #[validate(
        length(min = 3, max = 10),
        custom(function = "validate_not_reserved")
    )]
    username: String,
    #[validate(range(min = 1, max = 100))]
    age: u8,
    #[validate(url)]
    website: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    page: Option<usize>,
    q: String,
}

async fn submit_json(ValidatedJson(dto): ValidatedJson<EdgeDto>) -> PakemResult {
    Ok(axum::Json(json!({ "success": true, "data": dto })).into_response())
}

async fn submit_form(ValidatedForm(dto): ValidatedForm<EdgeDto>) -> impl IntoResponse {
    axum::Json(json!({ "success": true, "data": dto }))
}

async fn query_handler(req: ApiRequest) -> PakemResult {
    let decoded = req.query_val("email").unwrap_or_default();
    let typed: SearchQuery = req.query()?;
    req.ok(json!({
        "email": decoded,
        "page": typed.page,
        "q": typed.q
    }))
}

async fn auth_then_validate(req: ApiRequest) -> PakemResult {
    req.authorize("items.create")?;
    req.ok(json!({ "allowed": true }))
}

async fn test_app() -> Router {
    let app = TestApp::new().await;
    Router::new()
        .route("/edge/json", post(submit_json))
        .route("/edge/form", post(submit_form))
        .route("/edge/query", get(query_handler))
        .route("/edge/auth", post(auth_then_validate))
        .with_state(app.state)
}

async fn read_json(res: axum::response::Response) -> (StatusCode, Value) {
    let status = res.status();
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&bytes).unwrap();
    (status, val)
}

#[tokio::test]
async fn validated_json_handles_optional_null_and_boundaries() {
    let app = test_app().await;

    // 1. Optional field omitted + exact lower boundaries (len=3, age=1)
    let req_min = Request::builder()
        .method("POST")
        .uri("/edge/json")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"username":"ali","age":1}"#))
        .unwrap();
    let (s1, b1) = read_json(app.clone().oneshot(req_min).await.unwrap()).await;
    assert_eq!(s1, StatusCode::OK);
    assert_eq!(b1["data"]["website"], Value::Null);

    // 2. Optional field explicit null + exact upper boundaries (len=10, age=100)
    let req_max = Request::builder()
        .method("POST")
        .uri("/edge/json")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"username":"budi123456","age":100,"website":null}"#,
        ))
        .unwrap();
    let (s2, b2) = read_json(app.clone().oneshot(req_max).await.unwrap()).await;
    assert_eq!(s2, StatusCode::OK);
    assert_eq!(b2["data"]["age"], 100);

    // 3. Outside boundaries + invalid url -> 422 with default Indonesian messages
    let req_oob = Request::builder()
        .method("POST")
        .uri("/edge/json")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"username":"ab","age":101,"website":"not-a-url"}"#,
        ))
        .unwrap();
    let (s3, b3) = read_json(app.clone().oneshot(req_oob).await.unwrap()).await;
    assert_eq!(s3, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(b3["success"], false);
    assert_eq!(b3["errors"]["username"], "Minimal 3 karakter.");
    assert_eq!(b3["errors"]["age"], "Nilai harus antara 1 dan 100.");
    assert_eq!(b3["errors"]["website"], "Format URL tidak valid.");

    // 4. Custom validation function
    let req_custom = Request::builder()
        .method("POST")
        .uri("/edge/json")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"username":"admin","age":25}"#))
        .unwrap();
    let (s4, b4) = read_json(app.oneshot(req_custom).await.unwrap()).await;
    assert_eq!(s4, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        b4["errors"]["username"],
        "Username 'admin' tidak boleh dipakai."
    );
}

#[tokio::test]
async fn validated_json_handles_missing_fields_and_wrong_content_type() {
    let app = test_app().await;

    // Missing required field `age`
    let req_missing = Request::builder()
        .method("POST")
        .uri("/edge/json")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"username":"budi"}"#))
        .unwrap();
    let (s1, b1) = read_json(app.clone().oneshot(req_missing).await.unwrap()).await;
    assert_eq!(s1, StatusCode::BAD_REQUEST);
    assert_eq!(b1["success"], false);
    assert!(b1["error"].as_str().unwrap().contains("age"));

    // Wrong Content-Type
    let req_ct = Request::builder()
        .method("POST")
        .uri("/edge/json")
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Body::from(r#"{"username":"budi","age":20}"#))
        .unwrap();
    let (s2, b2) = read_json(app.oneshot(req_ct).await.unwrap()).await;
    assert_eq!(s2, StatusCode::BAD_REQUEST);
    assert_eq!(b2["success"], false);
}

#[tokio::test]
async fn validated_form_redirects_to_referer_on_invalid_or_malformed_input() {
    let app = test_app().await;

    // Valid form submission
    let req_ok = Request::builder()
        .method("POST")
        .uri("/edge/form")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("username=sari&age=22"))
        .unwrap();
    let (s1, b1) = read_json(app.clone().oneshot(req_ok).await.unwrap()).await;
    assert_eq!(s1, StatusCode::OK);
    assert_eq!(b1["data"]["username"], "sari");

    // Validation failure redirects to Referer
    let req_invalid = Request::builder()
        .method("POST")
        .uri("/edge/form")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::REFERER, "/register")
        .body(Body::from("username=a&age=200"))
        .unwrap();
    let res_invalid = app.clone().oneshot(req_invalid).await.unwrap();
    assert_eq!(res_invalid.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        res_invalid.headers().get(header::LOCATION).unwrap(),
        "/register"
    );

    // Deserialization failure (non-numeric age) redirects cleanly
    let req_bad = Request::builder()
        .method("POST")
        .uri("/edge/form")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::REFERER, "/register")
        .body(Body::from("username=budi&age=bukan_angka"))
        .unwrap();
    let res_bad = app.oneshot(req_bad).await.unwrap();
    assert_eq!(res_bad.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        res_bad.headers().get(header::LOCATION).unwrap(),
        "/register"
    );
}

#[tokio::test]
async fn query_val_decodes_percent_encoding_and_typed_query_validates() {
    let app = test_app().await;

    let req_ok = Request::builder()
        .method("GET")
        .uri("/edge/query?email=budi%40pakem.my.id&page=3&q=batik%20pekalongan")
        .body(Body::empty())
        .unwrap();
    let (s1, b1) = read_json(app.clone().oneshot(req_ok).await.unwrap()).await;
    assert_eq!(s1, StatusCode::OK);
    assert_eq!(b1["data"]["email"], "budi@pakem.my.id");
    assert_eq!(b1["data"]["page"], 3);
    assert_eq!(b1["data"]["q"], "batik pekalongan");

    // Missing required `q` field in typed SearchQuery -> 400
    let req_bad = Request::builder()
        .method("GET")
        .uri("/edge/query?page=1")
        .body(Body::empty())
        .unwrap();
    let (s2, b2) = read_json(app.oneshot(req_bad).await.unwrap()).await;
    assert_eq!(s2, StatusCode::BAD_REQUEST);
    assert_eq!(b2["success"], false);
}

#[tokio::test]
async fn authorization_is_distinct_from_validation() {
    let app = test_app().await;

    let req = Request::builder()
        .method("POST")
        .uri("/edge/auth")
        .body(Body::empty())
        .unwrap();
    let (status, body) = read_json(app.oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["success"], false);
}
