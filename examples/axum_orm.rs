//! Contoh integrasi Pakem ORM (`Model::native`) di dalam aplikasi Axum.
//!
//! Jalankan compile check:
//!   cargo check --example axum_orm

use axum::{extract::State, routing::get, Json, Router};
use pakem::database::connection::DatabasePool;
use pakem::prelude::*;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Serialize, Deserialize, FromRow, Clone, Default, PakemModel)]
#[table("users")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
}

async fn list_users(State(pool): State<DatabasePool>) -> Result<Json<Vec<User>>, String> {
    let users = User::native(&pool)
        .order_col(User::ID.desc())
        .limit(50)
        .get()
        .await
        .map_err(|e| e.to_string())?;
    Ok(Json(users))
}

#[tokio::main]
async fn main() {
    let pool = DatabasePool::connect("sqlite::memory:").await.unwrap();
    let app: Router<()> = Router::new()
        .route("/users", get(list_users))
        .with_state(pool);
    let _ = app;
    println!("Axum + Pakem ORM router ready.");
}
