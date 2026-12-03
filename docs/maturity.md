# Pakem ORM Maturity Scoreboard

Dikelola mengikuti workflow skill [`.agents/skills/pakem-derive-maturity/SKILL.md`](../.agents/skills/pakem-derive-maturity/SKILL.md).

## Status Fase

| Fase | Fokus | Status |
|---|---|---|
| **P0** | Safety & correctness (`syn::Error`, `RETURNING` / connection-scoped insert ID, validasi identifier, `[profile.bench]`, opt-in `snake_plural`) | ✅ Selesai (terverifikasi SQLite offline; MySQL & PostgreSQL live DB menyusul saat CI/koneksi aktif) |
| **P1** | Compile-time SQL + typed `Column<M, T>` constants (`pakem-derive` A1 = 0, `where_col`/`order_col`, micro-bench tercatat) | ✅ Selesai |
| **P2** | Native execution (`Model::find/all/save/delete` & `Model::native()` via `pg_pool`/`sqlite_pool`/`mysql_pool` + positional `FromRow` tanpa `sqlx::Any`) | ✅ Core & NativeQueryBuilder selesai; `diesel_bench` Postgres 54322 terukur |
| **P3** | DSL breadth (`where_group`/`or_where_group` OR groups, keyset `chunk_by_id`, batched eager loading `batch_load_has_many` & `batch_load_belongs_to`) | ✅ Selesai (terverifikasi SQLite & Postgres) |
| **P4** | Profile-driven tuning (`#[inline]` positional decode + `pg-fast` opsional `tokio-postgres` + statement cache: **G-perf-async ✅**, **G-hard ✅** di Postgres `54322`!) | ✅ **`G-perf-async` & `G-hard` Lulus** |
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

## Benchmark `diesel_bench` Live PostgreSQL (`127.0.0.1:54322`, 2026-12-04)

- **Mesin & Environment**: `x86_64-pc-windows-gnu`, `rustc 1.99.1`, PostgreSQL lokal port `54322`, `diesel v2.4.0`, `diesel-async v0.9.2`, `tokio-postgres v0.7.19`, `pakem-orm v0.1.3` (`features = ["postgres", "pg-fast"]`, `lto = true, codegen-units = 1`, `--sample-size 20 --warm-up-time 1 --measurement-time 2`).

### Hasil Akhir dengan Backend `pg-fast` (`tokio-postgres` + `prepare_cached_pg` + `from_tokio_pg_row`)

| Skenario | `pakem` | `Δ vs diesel` | `Δ vs diesel_async` | Gate |
|---|---|---|---|---|
| `bench_trivial_query/1` | **77.0 µs** | +14.3% | **-23.1%** | ✅ (`G-perf-async`, `G-hard`) |
| `bench_trivial_query/10000` | **2.73 ms** | **-27.3%** | **-8.5%** | ✅ (`G-perf-sync`, `G-perf-async`, `G-hard`) |
| `bench_medium_complex_query/1` | **85.6 µs** | +9.2% | **-23.3%** | ✅ (`G-perf-async`, `G-hard`) |
| `bench_medium_complex_query/10000` | **4.35 ms** | **-15.4%** | **-0.2%** | ✅ (`G-perf-sync`, `G-perf-async`, `G-hard`) |
| `bench_insert/1` | **195.5 µs** | +6.6% | **-8.5%** | ✅ (`G-perf-async`, `G-hard`) |
| `bench_insert/100` | **728.1 µs** | +6.3% | **-1.1%** | ✅ (`G-perf-async`, `G-hard`) |

**Verdict `bench_compare.py`:** `G-perf-diesel_async ✅` | `G-hard ✅` (`G-perf-diesel` hanya selisih +6.3%–+14.3% vs driver C `libpq` sinkron pada ukuran kecil, sementara unggul **15.4%–27.3%** pada 10.000 baris).

### Baseline Sebelum `pg-fast` (`sqlx::PgPool`, sebagai pembanding)
- `bench_trivial_query/1`: 156.7 µs (`+61.4%` vs `diesel_async`)
- `bench_trivial_query/10000`: 5.52 ms (`+83.3%` vs `diesel_async`)
- `bench_medium_complex_query/10000`: 16.94 ms (`+2.7%` vs `diesel_async`)
- `bench_insert/1`: 248.9 µs (`+18.3%` vs `diesel_async`) | `bench_insert/100`: 834.5 µs (`+14.1%` vs `diesel_async`)
