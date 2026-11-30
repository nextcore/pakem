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
    let pool = DatabasePool::connect("sqlite::memory:").await.unwrap();
    let iters: u32 = 200_000;

    // Warmup
    for _ in 0..10_000 {
        let sql = BenchUser::query(black_box(&pool))
            .where_col(BenchUser::EMAIL.eq("a@b.id"))
            .limit(100)
            .to_sql();
        black_box(sql);
    }

    // 1. Typed column query build
    let t0 = Instant::now();
    for _ in 0..iters {
        let sql = BenchUser::query(black_box(&pool))
            .where_col(BenchUser::EMAIL.eq("a@b.id"))
            .limit(100)
            .to_sql();
        black_box(sql);
    }
    let dt_typed = t0.elapsed();

    // 2. String-based query build (validated)
    let t1 = Instant::now();
    for _ in 0..iters {
        let sql = BenchUser::query(black_box(&pool))
            .where_eq("email", "a@b.id")
            .limit(100)
            .to_sql();
        black_box(sql);
    }
    let dt_str = t1.elapsed();

    println!(
        "build_sql (1 filter + limit, {} iters): typed = {:.1} ns/iter ({:?}), string = {:.1} ns/iter ({:?})",
        iters,
        dt_typed.as_nanos() as f64 / iters as f64,
        dt_typed,
        dt_str.as_nanos() as f64 / iters as f64,
        dt_str
    );
}
