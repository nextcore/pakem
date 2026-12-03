use pakem::prelude::*;
use axum::extract::Path;

/// Server benchmark sesuai spesifikasi https://github.com/the-benchmarker/web-frameworks
///
/// Endpoints (port 3000):
/// - `GET /`          -> 200 OK (empty body)
/// - `GET /user/{id}` -> 200 OK (`{id}`)
/// - `POST /user`     -> 200 OK (empty body)
///
/// Jalankan mode minimal (apples-to-apples dengan axum/actix):
///   cargo run --release --example bench_web_frameworks
/// Jalankan mode full middleware stack:
///   cargo run --release --example bench_web_frameworks -- --full-stack
#[tokio::main]
async fn main() {
    let full_stack = std::env::args().any(|a| a == "--full-stack");
    let axum_raw = std::env::args().any(|a| a == "--axum-raw");

    if axum_raw {
        let app = axum::Router::new()
            .route("/", axum::routing::get(|| async { "" }))
            .route(
                "/user/{id}",
                axum::routing::get(|Path(id): Path<String>| async move { id }),
            )
            .route("/user", axum::routing::post(|| async { "" }));

        let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
            .await
            .expect("Failed to bind 127.0.0.1:3000");
        println!("Axum 0.8 (raw) listening on http://127.0.0.1:3000");
        axum::serve(listener, app).await.unwrap();
        return;
    }

    unsafe {
        std::env::set_var("DATABASE_URL", "sqlite::memory:");
        std::env::set_var("APP_ENV", "production");
        std::env::set_var("RATE_LIMIT_MAX", "10000000");
    }

    if !full_stack {
        let router = Router::new()
            .get("/", || async { "" })
            .get("/user/{id}", |Path(id): Path<String>| async move { id })
            .post("/user", || async { "" });
        println!("Pakem (minimal / serve_minimal) listening on http://127.0.0.1:3000");
        router.serve_minimal("127.0.0.1:3000").await;
        return;
    }

    let router = Router::new()
        .get("/", || async { "" })
        .get("/user/{id}", |Path(id): Path<String>| async move { id })
        .post("/user", || async { "" });

    let app = Application::new().with_web(router);
    println!("Pakem (full-stack) listening on http://127.0.0.1:3000");
    app.serve("127.0.0.1:3000").await;
}
