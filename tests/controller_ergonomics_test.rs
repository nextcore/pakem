use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use pakem::core::request::{ApiRequest, PakemResult};
use pakem::core::router::Router;
use pakem::testing::TestApp;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn fn_list_items(req: ApiRequest) -> PakemResult {
    let (page, per_page) = req.pagination();
    let search = req.query_val("search").unwrap_or_default();
    req.ok(json!({
        "page": page,
        "per_page": per_page,
        "search": search
    }))
}

struct ItemController;

impl ItemController {
    async fn show(req: ApiRequest) -> PakemResult {
        let id = req.id_or_fail()?;
        if id == 999 {
            return req.not_found("Item tidak ditemukan");
        }
        req.created(json!({ "id": id }))
    }
}

async fn test_router() -> axum::Router {
    let app = TestApp::new().await;

    Router::new()
        .get("/api/items", fn_list_items)
        .get("/api/items/:id", ItemController::show)
        .into_axum()
        .with_state(app.state)
}

async fn read_json(res: axum::response::Response) -> (StatusCode, Value) {
    let status = res.status();
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&bytes).unwrap();
    (status, val)
}

#[tokio::test]
async fn function_and_struct_controllers_work_with_api_request_ergonomics() {
    let router = test_router().await;

    // 1. Function-based controller with pagination & query_val
    let req1 = Request::builder()
        .method("GET")
        .uri("/api/items?page=2&per_page=25&search=batik")
        .body(Body::empty())
        .unwrap();
    let (status1, body1) = read_json(router.clone().oneshot(req1).await.unwrap()).await;
    assert_eq!(status1, StatusCode::OK);
    assert_eq!(body1["success"], true);
    assert_eq!(body1["data"]["page"], 2);
    assert_eq!(body1["data"]["per_page"], 25);
    assert_eq!(body1["data"]["search"], "batik");

    // 2. Struct-based controller with :id param and created()
    let req2 = Request::builder()
        .method("GET")
        .uri("/api/items/42")
        .body(Body::empty())
        .unwrap();
    let (status2, body2) = read_json(router.clone().oneshot(req2).await.unwrap()).await;
    assert_eq!(status2, StatusCode::CREATED);
    assert_eq!(body2["success"], true);
    assert_eq!(body2["data"]["id"], 42);

    // 3. Struct-based controller with not_found()
    let req3 = Request::builder()
        .method("GET")
        .uri("/api/items/999")
        .body(Body::empty())
        .unwrap();
    let (status3, body3) = read_json(router.oneshot(req3).await.unwrap()).await;
    assert_eq!(status3, StatusCode::NOT_FOUND);
    assert_eq!(
        body3,
        json!({ "success": false, "error": "Item tidak ditemukan" })
    );
}
