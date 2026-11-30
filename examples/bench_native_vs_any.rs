use pakem::database::connection::DatabasePool;
use pakem::prelude::*;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::hint::black_box;
use std::time::Instant;

#[derive(Debug, Serialize, Deserialize, FromRow, Clone, Default, PakemModel)]
#[table("bench_users")]
pub struct BenchUser {
    pub id: i64,
    pub name: String,
    pub email: String,
}

#[tokio::main]
async fn main() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db_path = std::path::PathBuf::from(format!("target/bench_p2_{}.sqlite", nanos));
    let _ = std::fs::create_dir_all("target");
    let url = format!(
        "sqlite://{}?mode=rwc",
        db_path.display().to_string().replace('\\', "/")
    );
    let pool = DatabasePool::connect(&url).await.unwrap();
    let sqlite = pool.sqlite_pool.as_ref().unwrap();

    sqlx::query(
        "CREATE TABLE bench_users (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, email TEXT NOT NULL)",
    )
    .execute(sqlite)
    .await
    .unwrap();

    // Seed 10,000 rows in a single transaction
    let mut tx = sqlite.begin().await.unwrap();
    for i in 0..10_000 {
        sqlx::query("INSERT INTO bench_users (name, email) VALUES (?, ?)")
            .bind(format!("User {}", i))
            .bind(format!("user{}@pakem.id", i))
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();

    println!("| Rows | QueryBuilder (sqlx::Any) (us) | Model::native() + Positional (us) | Speedup |");
    println!("|---|---|---|---|");

    for &n in &[1usize, 10, 100, 1000, 10000] {
        let iters: u32 = if n <= 100 { 200 } else if n <= 1000 { 50 } else { 15 };

        // Warmup
        let _ = BenchUser::native(&pool).limit(n).get().await.unwrap();

        let t0 = Instant::now();
        for _ in 0..iters {
            let rows = BenchUser::query(&pool).limit(n).get().await.unwrap();
            black_box(rows);
        }
        let any_us = t0.elapsed().as_micros() as f64 / iters as f64;

        let t1 = Instant::now();
        for _ in 0..iters {
            let rows = BenchUser::native(&pool).limit(n).get().await.unwrap();
            black_box(rows);
        }
        let native_us = t1.elapsed().as_micros() as f64 / iters as f64;
        let speedup = any_us / native_us;

        println!(
            "| {} | {:.1} | {:.1} | {:.2}x |",
            n, any_us, native_us, speedup
        );
    }

    drop(pool);
    let _ = std::fs::remove_file(db_path);
}
