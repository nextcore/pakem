use axum::{
    body::{to_bytes, Body},
    http::{header, Request as HttpRequest, StatusCode},
};
use pakem::core::request::{ApiRequest, PakemResult, Request};
use pakem::core::validation::ValidatedJson;
use pakem::prelude::*;
use pakem::testing::TestApp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tower::ServiceExt;
use validator::Validate;

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]
#[table("products")]
struct Product {
    pub id: i64,
    pub name: String,
    pub price: i64,
    pub stock: i64,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Deserialize, Validate)]
struct CreateProductDto {
    #[validate(length(min = 3, message = "Nama produk minimal 3 karakter."))]
    name: String,
    #[validate(range(min = 1000, message = "Harga minimal Rp 1.000."))]
    price: i64,
    #[validate(range(min = 0, message = "Stok tidak boleh negatif."))]
    stock: i64,
}

struct ProductService;

impl ProductService {
    async fn create(db: &DatabasePool, dto: CreateProductDto) -> ServiceResult<Product> {
        let product = Product {
            name: dto.name,
            price: dto.price,
            stock: dto.stock,
            ..Default::default()
        };
        product.save(db).await?;
        Ok(product)
    }
}

struct ProductController;

impl ProductController {
    async fn api_index(req: ApiRequest) -> PakemResult {
        let (page, per_page) = req.pagination();
        let paginator = Product::paginate(req.db(), page, per_page).await?;
        req.paginate(paginator)
    }

    async fn api_store(
        req: ApiRequest,
        ValidatedJson(dto): ValidatedJson<CreateProductDto>,
    ) -> PakemResult {
        let created = ProductService::create(req.db(), dto).await?;
        req.created_with(created, "Produk berhasil ditambahkan")
    }

    async fn api_show(req: ApiRequest) -> PakemResult {
        let id = req.id_or_fail()?;
        let product = Product::find(req.db(), id)
            .await?
            .or_404("Produk tidak ditemukan")?;
        req.ok(product)
    }

    async fn api_destroy(req: ApiRequest) -> PakemResult {
        let id = req.id_or_fail()?;
        let product = Product::find(req.db(), id)
            .await?
            .or_404("Produk tidak ditemukan")?;
        product.delete(req.db()).await?;
        req.no_content()
    }

    async fn web_index(req: Request) -> PakemResult {
        let products = Product::query(req.db())
            .order_by("id", "ASC")
            .get()
            .await?;

        req.view("products.index")
            .with("title", "Katalog Batik")
            .with("products", products)
            .render()
            .await
    }

    async fn web_redirect_demo(req: Request) -> impl IntoResponse {
        req.redirect("/products")
            .with_success("Produk disimpan!")
            .go()
            .await
    }
}

async fn setup_dogfooding_app() -> axum::Router {
    let _ = std::fs::remove_file("target/test_dogfooding.db");
    let pool = DatabasePool::connect("sqlite:target/test_dogfooding.db?mode=rwc")
        .await
        .expect("Failed to connect SQLite dogfooding DB");

    pool.execute_raw(
        "CREATE TABLE products (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, price INTEGER NOT NULL, stock INTEGER NOT NULL, deleted_at TEXT);",
    )
    .await
    .unwrap();

    let mut app = TestApp::new().await;
    app.state.db = Some(std::sync::Arc::new(pool));
    let mut blade = pakem::core::blade::BladeEngine::new();
    blade.templates.insert(
        "products/index.blade.rs".to_string(),
        "<h1>{{ title }}</h1><ul>@foreach(products as p)<li>{{ loop.iteration }}. {{ p.name }} - {{ p.price | rupiah }}</li>@endforeach</ul>".to_string(),
    );
    app.state.view = pakem::core::view::ViewEngine::from_engine(blade, None);

    let session_store = pakem::core::session::store::PakemSessionStore::Memory(
        tower_sessions::MemoryStore::default(),
    );

    let api_routes = Router::new()
        .get("/products", ProductController::api_index)
        .post("/products", ProductController::api_store)
        .get("/products/:id", ProductController::api_show)
        .delete("/products/:id", ProductController::api_destroy);

    let web_routes = Router::new()
        .get("/products", ProductController::web_index)
        .post("/products/redirect-demo", ProductController::web_redirect_demo);

    Application::new()
        .with_api(api_routes)
        .with_web(web_routes)
        .build_router(app.state, session_store)
}

async fn read_json(res: axum::response::Response) -> (StatusCode, Value) {
    let status = res.status();
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&bytes).unwrap();
    (status, val)
}

#[tokio::test]
async fn end_to_end_crud_dogfooding_api_and_blade_without_dollar() {
    let router = setup_dogfooding_app().await;

    // 1. Validation failure returns HTTP 422 with per-field errors map
    let bad_req = HttpRequest::builder()
        .method("POST")
        .uri("/api/products")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"name":"AB","price":500,"stock":-1}"#))
        .unwrap();
    let (s_bad, b_bad) = read_json(router.clone().oneshot(bad_req).await.unwrap()).await;
    assert_eq!(s_bad, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(b_bad["success"], false);
    assert_eq!(b_bad["errors"]["name"], "Nama produk minimal 3 karakter.");
    assert_eq!(b_bad["errors"]["price"], "Harga minimal Rp 1.000.");
    assert_eq!(b_bad["errors"]["stock"], "Stok tidak boleh negatif.");

    // 2. Create valid product via Eloquent + Service -> HTTP 201 Modern JSON
    let create_req = HttpRequest::builder()
        .method("POST")
        .uri("/api/products")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"name":"Batik Parang","price":250000,"stock":12}"#))
        .unwrap();
    let (s_create, b_create) = read_json(router.clone().oneshot(create_req).await.unwrap()).await;
    assert_eq!(s_create, StatusCode::CREATED);
    assert_eq!(b_create["success"], true);
    assert_eq!(b_create["message"], "Produk berhasil ditambahkan");
    assert_eq!(b_create["data"]["name"], "Batik Parang");

    // 3. List paginated products -> HTTP 200 with meta
    let list_req = HttpRequest::builder()
        .method("GET")
        .uri("/api/products?page=1&per_page=10")
        .body(Body::empty())
        .unwrap();
    let (s_list, b_list) = read_json(router.clone().oneshot(list_req).await.unwrap()).await;
    assert_eq!(s_list, StatusCode::OK);
    assert_eq!(b_list["success"], true);
    assert_eq!(b_list["meta"]["total"], 1);
    assert_eq!(b_list["data"][0]["name"], "Batik Parang");

    // 4. Not found -> HTTP 404 Modern JSON
    let nf_req = HttpRequest::builder()
        .method("GET")
        .uri("/api/products/9999")
        .body(Body::empty())
        .unwrap();
    let (s_nf, b_nf) = read_json(router.clone().oneshot(nf_req).await.unwrap()).await;
    assert_eq!(s_nf, StatusCode::NOT_FOUND);
    assert_eq!(b_nf["success"], false);
    assert_eq!(b_nf["error"], "Produk tidak ditemukan");
    assert!(b_nf["request_id"].as_str().is_some_and(|s| !s.is_empty()));

    // 5. Web Blade view rendered WITHOUT `$`
    let web_req = HttpRequest::builder()
        .method("GET")
        .uri("/products")
        .body(Body::empty())
        .unwrap();
    let web_res = router.clone().oneshot(web_req).await.unwrap();
    assert_eq!(web_res.status(), StatusCode::OK);
    let html = String::from_utf8(to_bytes(web_res.into_body(), usize::MAX).await.unwrap().to_vec())
        .unwrap();
    assert!(html.contains("<h1>Katalog Batik</h1>"));
    assert!(html.contains("1. Batik Parang - Rp 250.000"));

    // 6. Redirect::go(req) without `&`
    let redir_req = HttpRequest::builder()
        .method("POST")
        .uri("/products/redirect-demo")
        .body(Body::empty())
        .unwrap();
    let redir_res = router.clone().oneshot(redir_req).await.unwrap();
    assert_eq!(redir_res.status(), StatusCode::SEE_OTHER);
    assert_eq!(redir_res.headers().get(header::LOCATION).unwrap(), "/products");

    // 7. Delete product -> HTTP 204
    let id = b_list["data"][0]["id"].as_i64().unwrap();
    let del_req = HttpRequest::builder()
        .method("DELETE")
        .uri(format!("/api/products/{}", id))
        .body(Body::empty())
        .unwrap();
    let del_res = router.oneshot(del_req).await.unwrap();
    assert_eq!(del_res.status(), StatusCode::NO_CONTENT);
}
