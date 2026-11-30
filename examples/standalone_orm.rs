//! Contoh penggunaan Pakem ORM secara mandiri di binary `tokio` biasa (tanpa web server).
//!
//! Jalankan:
//!   cargo run --example standalone_orm

use pakem::database::connection::DatabasePool;
use pakem::prelude::*;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Serialize, Deserialize, FromRow, Clone, Default, PakemModel)]
#[pakem(table = "users", naming = "snake_plural")]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = std::fs::create_dir_all("target");
    let db_path = std::path::PathBuf::from("target/pakem_standalone_example.sqlite");
    let url = format!(
        "sqlite://{}?mode=rwc",
        db_path.display().to_string().replace('\\', "/")
    );
    let pool = DatabasePool::connect(&url).await?;

    if let Some(ref sqlite) = pool.sqlite_pool {
        pakem::sqlx::query(
            "CREATE TABLE IF NOT EXISTS users (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, email TEXT NOT NULL)",
        )
        .execute(sqlite)
        .await?;
    }

    let id = User {
        id: 0,
        name: "Raka".to_string(),
        email: "raka@pakem.id".to_string(),
    }
    .save(&pool)
    .await?;

    let users = User::native(&pool)
        .where_col(User::ID.eq(id))
        .order_col(User::ID.desc())
        .get()
        .await?;

    println!("Inserted ID: {}, Loaded: {:?}", id, users);
    let _ = std::fs::remove_file(db_path);
    Ok(())
}
