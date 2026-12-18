//! Uji Wave 3: `strict-auth`, `UserId`, error boundary ter-sanitasi, dan single `.resource::<T>()`.

use axum::{
    body::Body,
    http::{Request as HttpRequest, StatusCode},
};
use pakem::core::auth::{AuthUser, parse_sub_strict};
use pakem::prelude::*;
use pakem::testing::TestApp;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower::util::ServiceExt;

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]
#[table("w3_articles")]
pub struct W3Article {
    pub id: i64,
    pub title: String,
    pub subtitle: Option<String>,
}

#[derive(Resource)]
#[resource(from = W3Article)]
pub struct W3ArticleResource {
    pub id: i64,
    #[resource(rename = "judul")]
    pub title: String,
    #[resource(skip_if_none)]
    pub subtitle: Option<String>,
}

pub struct W3Controller;

#[controller("/w3")]
impl W3Controller {
    #[public]
    #[post("/public-ping")]
    pub async fn public_ping() -> Reply {
        json!({ "ok": true })
    }

    #[authorize("articles.create")]
    #[post("/articles")]
    pub async fn create_article(user: CurrentUser) -> Reply {
        let uid = user.0.user_id()?;
        json!({ "user_id": uid.get() })
    }

    #[get("/db-fail")]
    pub async fn db_fail() -> Reply {
        Err::<(), AppError>(AppError::DatabaseError(sqlx::Error::Protocol(
            "SELECT * FROM secret_users WHERE password_hash = 'x'".into(),
        )))?;
    }
}

#[test]
fn wave3_strict_sub_rejects_invalid_and_never_falls_back_to_one() {
    assert_eq!(parse_sub_strict("42", "req-1").unwrap(), UserId(42));
    for bad in ["", "   ", "abc", "0", "-5", "1;DROP TABLE"] {
        let err = parse_sub_strict(bad, "req-bad").unwrap_err();
        assert!(matches!(err, AppError::Unauthorized));
    }
}

#[tokio::test]
async fn wave3_error_boundary_sanitizes_db_error_and_emits_request_id() {
    let app = TestApp::new().await;
    let router = W3Controller::routes()
        .into_axum_router()
        .unwrap()
        .with_state(app.state.clone());

    let req = HttpRequest::builder()
        .method("GET")
        .uri("/w3/db-fail")
        .body(Body::empty())
        .unwrap();
    let res = router.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let header_req_id = res
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    assert!(!header_req_id.is_empty());

    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let body_text = String::from_utf8_lossy(&bytes);
    assert!(!body_text.contains("secret_users"));
    assert!(!body_text.contains("password_hash"));
    assert!(!body_text.contains("SELECT"));
    let json_val: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json_val["request_id"], header_req_id);
}

#[tokio::test]
async fn wave3_invalid_sub_in_session_or_extension_returns_401() {
    let app = TestApp::new().await;
    let router = W3Controller::routes()
        .into_axum_router()
        .unwrap()
        .with_state(app.state.clone());

    let mut bad_user = AuthUser::new(1, "a@b.id".into(), "admin".into(), vec!["articles.create".into()], 1);
    bad_user.sub = "not-a-number".to_string();

    let req = HttpRequest::builder()
        .method("POST")
        .uri("/w3/articles")
        .header("content-type", "application/json")
        .extension(bad_user)
        .body(Body::empty())
        .unwrap();
    let res = router.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    let good_user = AuthUser::new(77, "a@b.id".into(), "admin".into(), vec!["articles.create".into()], 1);
    let req_ok = HttpRequest::builder()
        .method("POST")
        .uri("/w3/articles")
        .header("content-type", "application/json")
        .extension(good_user)
        .body(Body::empty())
        .unwrap();
    let res_ok = router.oneshot(req_ok).await.unwrap();
    assert_eq!(res_ok.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res_ok.into_body(), usize::MAX)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["user_id"], 77);
}

#[test]
fn wave3_single_model_resource_matches_paginator_item_shape() {
    let item = W3Article {
        id: 10,
        title: "Batik Pekalongan".into(),
        subtitle: None,
    };
    let single_json = item.clone().resource::<W3ArticleResource>().to_resource_json();

    let paginator = LengthAwarePaginator {
        items: vec![item],
        total: 1,
        per_page: 15,
        current_page: 1,
        last_page: 1,
    };
    let page = paginator.resource::<W3ArticleResource>();
    let page_item_json = page.items[0].to_resource_json();

    assert_eq!(single_json, page_item_json);
    assert_eq!(single_json["judul"], "Batik Pekalongan");
    assert!(single_json.get("subtitle").is_none());
}
