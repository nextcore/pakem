# Pakem ORM Maturity Scoreboard

Dikelola mengikuti workflow skill [`.agents/skills/pakem-derive-maturity/SKILL.md`](../.agents/skills/pakem-derive-maturity/SKILL.md).

## Status Fase

| Fase | Fokus | Status |
|---|---|---|
| **P0** | Safety & correctness (`syn::Error`, `RETURNING` / connection-scoped insert ID, validasi identifier, `[profile.bench]`, opt-in `snake_plural`) | ✅ Selesai (terverifikasi SQLite offline; MySQL & PostgreSQL live DB menyusul saat CI/koneksi aktif) |
| **P1** | Compile-time SQL + typed `Column<M, T>` constants (`pakem-derive` A1 = 0, `where_col`/`order_col`, micro-bench tercatat) | ✅ Selesai |
| **P2** | Native execution (`Model::find/all/save/delete` & `Model::native()` via `pg_pool`/`sqlite_pool`/`mysql_pool` + positional `FromRow` tanpa `sqlx::Any`; `diesel_bench` Postgres menyusul saat ada instance Postgres) | ✅ Core & NativeQueryBuilder selesai (`diesel_bench` Postgres belum dijalankan) |
| **P3** | DSL breadth (`where_group`/`or_where_group` OR groups, keyset `chunk_by_id`, batched eager loading `batch_load_has_many` & `batch_load_belongs_to`) | ✅ Selesai (terverifikasi SQLite) |
| **P4** | Profile-driven tuning (`#[inline]` positional decode + `Vec::with_capacity` streaming: 10k rows **1.28x** vs `sqlx::Any`; `diesel_bench` Postgres vs `diesel`/`diesel-async` belum bisa dijalankan di sandbox tanpa PostgreSQL & akses jaringan) | 🟡 Tuning lokal selesai; `diesel_bench` Postgres menunggu environment DB + jaringan |
| **P5** | Global packaging (`pakem-orm` crate mandiri bebas web stack, `#[pakem(crate = "...")]`, `#[automatically_derived]`, `__private`, `rust-version = "1.85"`, `docs.rs` metadata, examples `standalone_orm` & `axum_orm`) | ✅ Selesai |
| **P6** | Artisan / `canting` DX (`make:model` & `make:crud` memakai `#[pakem(naming = "snake_plural")]`, `Model::native(req.db())`, `req: Request`, `View::make(...)`) | ✅ Selesai |

## Hasil Audit Statis (`audit_derive.py`) — 2026-11-30

| Target | A3 (`proc-macro-panic`) | A4 (`silent-attr-error`) | A5 (`stringified-type`) | A8 (`insert-id-max-race`) | A9 (`swallowed-db-error`) | A1 (`runtime-format-sql`, P1) | A2 (`sqlx-any`, P2) |
|---|---|---|---|---|---|---|---|
| `pakem-derive` | 0 | 0 | 0 | 0 | 0 | **0** | 1 |
| `framework/src/database` | 0 | 0 | 0 | 0 | 0 | 19 | 27 |

## Micro-Bench P1 (`bench_build_sql`, 2026-11-30)

- **Mesin & Compiler**: `Intel64 Family 6 Model 165 Stepping 3, GenuineIntel`, `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `--release --config "profile.release.opt-level=3"` (thin LTO)
- **Skenario**: `BenchUser::query(&pool).where_col(BenchUser::EMAIL.eq("a@b.id")).limit(100).to_sql()` (200.000 iterasi)
  - **Typed (`where_col`)**: **832.1 ns/iter** (166.4 ms total)
  - **String (`where_eq` + validasi)**: **919.3 ns/iter** (183.9 ms total) — typed lebih cepat ~9.5%, dan keduanya masih memakai `QueryBuilder` dinamis `sqlx::Any` yang akan digantikan di **P2**.

## Benchmark P2 (`bench_native_vs_any`, 2026-11-30)

- **Mesin & Compiler**: `Intel64 Family 6 Model 165 Stepping 3, GenuineIntel`, `rustc 1.99.1`, `--release --config "profile.release.opt-level=3"` (thin LTO), SQLite lokal
- **Skenario**: `SELECT id, name, email FROM bench_users LIMIT N` (`sqlx::Any` vs `SqlitePool` native + positional `row.try_get(0usize..)`)

| Rows | `sqlx::Any` (µs) | Native `SqlitePool` + Positional (µs) | Speedup |
|---|---|---|---|
| 1 | 227.4 | 211.9 | 1.07x |
| 10 | 231.9 | 234.9 | 0.99x |
| 100 | 409.4 | 415.6 | 0.99x |
| 1000 | 2528.2 | 2040.1 | **1.24x** |
| 10000 | 22330.1 | 18501.9 | **1.21x** |

## Benchmark P4 (`Model::query` vs `Model::native` End-to-End, 2026-11-30)

- **Optimasi P4**: `#[inline]` pada `from_*_row` + *pre-allocated streaming* `Vec::with_capacity(limit.unwrap_or(16))` di `NativeQueryBuilder::get()`.
- **Mesin & Compiler**: `Intel64 Family 6 Model 165 Stepping 3, GenuineIntel`, `rustc 1.99.1`, `--release --config "profile.release.opt-level=3"` (thin LTO), SQLite lokal.

| Rows | `Model::query()` (`sqlx::Any`) (µs) | `Model::native()` + P4 Tuning (µs) | Speedup |
|---|---|---|---|
| 1 | 221.4 | 206.6 | **1.07x** |
| 10 | 221.7 | 218.2 | **1.02x** |
| 100 | 395.2 | 377.1 | **1.05x** |
| 1000 | 2441.6 | 1976.3 | **1.24x** |
| 10000 | 21953.0 | 17113.7 | **1.28x** |

> **Catatan Gate G-perf-sync / G-perf-async:** Belum dapat diklaim "setara/melebihi Diesel atau `diesel-async`" karena mesin/sandbox ini tidak memiliki PostgreSQL (`psql`/`docker`) maupun akses jaringan untuk mengunduh & menjalankan `diesel_bench` (`scripts/bench_compare.py`).
