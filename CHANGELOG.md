# 📝 Changelog

Semua perubahan penting pada proyek **Pakem Framework** didokumentasikan di dalam berkas ini.

Format pencatatan mengacu pada [Keep a Changelog](https://keepachangelog.com/en/1.0.0/) dan mengikuti standar [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.10.0] - 2026-12-21

### ✨ Pakem Five Cores — View Guard, Zero-Alloc Manifest & Opt-In `pakem::flow`
- **Startup View Verification Guard (`src/core/application.rs`)**:
  - Menambahkan `Application::verify_views()`, `with_verify_views(bool)`, dan `verify_views_dir(dir)` untuk menjalankan `pakem_blade::analyze_dir` via `spawn_blocking` saat boot, mencatat warning ke `tracing::warn!`, dan menggagalkan boot secara terstruktur bila ditemukan error.
- **Zero-Alloc `SlotMeta` & AI-Friendly Manifest (`src/manifest.rs`, feature `manifest`)**:
  - Menambahkan modul `pakem::manifest` (`InputMeta`, `SlotMeta`, `SlotKind`, `ManifestEntry`, `build_manifest`, `manifest_to_json`, `manifest_to_markdown`, `export_manifest_json`, `export_manifest_markdown`, serta `dev_manifest_handler` khusus `debug_assertions`) dengan validasi integritas (`MAN-E001`, `MAN-E002`, `MAN-W001`, `MAN-W002`) dan penulisan atomik.
- **Opt-In Sandboxed `pakem::flow` (`src/flow.rs`, feature `flow`)**:
  - Menambahkan engine workflow deklaratif native (default off) dengan 7-token zero-copy lexer, flat arena `CompiledFlow`, 3-color DFS + `SafeIncludeRoot` untuk `include: "*.flow"`, validasi `SlotMeta`, `FlowEngine` berbatas (`max_steps`, `max_depth`, `timeout`), atomic `reload_from_file`, serta `interpolate_plain_escaped`.
- **Dependensi**: Memperbarui `pakem-blade` ke `1.4.0` dan `pakem-derive` ke `1.6.0` (termasuk dukungan ekstensi `.blade` dan re-export `diagnostic`, `analyzer`, `arena` di `pakem::prelude`).

## [1.9.1] - 2026-12-20

### 🐛 Perbaikan Issue #26 & #27
- **Preservasi Context Key Controller di `render_with_session` (`src/core/view.rs`, closes #26)**:
  - Menggunakan pola *insert-if-absent* (`insert_default`) untuk `locale`, `email`, `user_id`, `role`, `is_admin`, `user_name`, dan `auth_user` agar nilai yang dikirim controller via `.with(...)` tidak tertimpa oleh session.
- **Aktifkan `pakem-blade/sanitize` di Feature `blade` (`Cargo.toml`, closes #27)**:
  - Memastikan `SafeHtml::clean(...)` dan `{!! htmlspecialchars_decode(...) !!}` langsung merender HTML aman secara bawaan pada seluruh proyek `pakem` (termasuk starter `canting new`).

## [1.9.0] - 2026-12-19

### 🚀 Phase 10b — Pure Core, `pakem::jawa`, `TxScope`, `strict-auth`, `UserId`, Streaming `Upload` & `#[view_composer]`
- **Wave 1 (Pure Core, Waktu WIB, `pakem::jawa`, Flash & Compile-Time i18n)**:
  - Menambahkan `PublishStatus` (`Draft`, `Published`, `Scheduled`) & `resolve_publish_date` (`src/helpers/publish.rs`), `now_wib()` & `today_wib()` berbasis `FixedOffset +07:00` (`src/helpers/date.rs`), modul zero-alloc `pakem::jawa` (`PASARAN`, `pasaran`, `Weton`, `weton`, feature `jawa`), helper `.success()`/`.error()` berbasis `Cow<'static, str>` pada redirect, serta katalog i18n compile-time (`lang/id.toml`, `lang/jv.toml`, `lang/en.toml`, `build.rs`, `pakem::core::i18n::t`).
- **Wave 2 (`TxScope`, `PivotSync`, `agg_counts` & Dev Telemetry)**:
  - Menghubungkan `run_transactional` ke `pakem_orm::ambient` (`tx_on_commit`, `tx_on_rollback`), re-ekspor `PivotSync`/`PublishStats`/`find_or_create_by_names`, serta menambahkan `dev_query_telemetry_middleware` (`X-Pakem-Queries`, `X-Pakem-Query-Ms` di mode debug).
- **Wave 3 (`UserId`, `strict-auth`, `SafeHtml`, Error Boundary & Single Resource)**:
  - Menambahkan `UserId(pub i64)` (`Copy`) dan `parse_sub_strict` yang menolak `sub` kosong/non-numerik dengan `401 Unauthorized` + `tracing::warn!`.
  - Menambahkan `AppError::into_response_with_context` (sanitized message + `X-Request-Id` + log terstruktur `tracing::error!`), feature `sanitize` & `strict-auth`, serta `ModelResourceExt::resource::<T>()`.
- **Wave 4 (Streaming `Upload` & `#[view_composer]`)**:
  - Menambahkan `pakem::upload` (feature `upload = ["storage", "multipart"]`) dengan `stream_multipart` via `field.chunk().await`, magic-byte sniffing, `TempUploadGuard` (`spawn_blocking` drop), validasi prefix/traversal, promosi atomik `<uuidv7>.<ext>` + `tx_on_rollback`, serta `storage_delete_after_commit`.
  - Menambahkan `pakem::view_composer` dengan `CompiledGlob` saat `boot()`, memoization per-request di `Ctx`, cache TTL opsional berbasis `Arc<Value>`, dan propagasi error.

## [1.8.0] - 2026-12-14

### ✨ Phase 10 — Helper Dasar (`pakem::helpers`), Buku Resep & Override Konfigurasi Server/Session
- **Modul `pakem::helpers` (`src/helpers/`) & Ekspor `pakem::prelude::*`**:
  - **`text` & `number`**: `digits`, `digits_to_int`, `first_number`, `pad_left`, `thousands`, `rupiah`, `terbilang`, `terbilang_rupiah`, `parse_decimal_id`, `parse_decimal`, `slug`, `limit` (aman emoji/UTF-8), dan `mask`.
  - **`date`**: `parse_date` (ketat), `parse_datetime`, `date_iso` (longgar), `date_short`, `date_id`, `date_long`, `month_name`, `day_name`, `Zone` (`Wib`, `Wita`, `Wit`), `now_in`, dan `today`.
  - **`collection::RowsExt`**: `max_number`, `next_number`, `pluck_str`, `pluck_int`, `sum_int`, `sum_decimal`, `group_by`, dan `key_by` berbasis nama kolom string tanpa closure.
  - **`numbering::Number`**: Penomoran dokumen otomatis aman konkurensi berbasis `pakem_sequences` (sinkron dengan `#[transactional]`, reset scope tahunan/bulanan otomatis, `render_pattern`, `roman_month`).
  - **`search::Search`**: Re-ekspor builder pencarian banyak kolom & `EXISTS` relasi (`where_search`) dari `pakem-orm 0.6.0`.
- **Override Konfigurasi & Desktop Listener (`src/config/`, `src/core/application.rs`, `src/http/server.rs`)**:
  - Menambahkan override `SESSION_LIFETIME` (default `120` menit), `SESSION_SECURE_COOKIE`, `APP_HOST`, dan `APP_PORT` (dipakai otomatis oleh `Application::serve` dan `canting serve --host/--port`).
  - Menambahkan `Application::serve_listener` dan `Server::start_listener` untuk mode Desktop (`wry` + `tao`).
  - Memperbaiki warning deprecation `GenericArray::as_slice` pada `src/http/middleware.rs`.
- **Dokumentasi Dua Bahasa**:
  - Menambahkan [Buku Resep Pakem (12 resep PHP/JS ↔ Pakem)](./docs/documentations/recipes.md) (teruji via `cargo test --doc`) serta [Kamus Rust & Cheat Sheet](./docs/documentations/kamus_dan_cheat_sheet.md) dalam bahasa Indonesia dan Inggris, serta tautan dari Modul 03 dan Modul 04.

## [1.7.0] - 2026-12-12

### ✨ Phase 9 — Konteks Ambient (`Ctx`), `IntoReply`, Clean Controller, Validasi & Dokumentasi
- **Kontrak Runtime Phase 9 (`src/core/ctx.rs`, `src/core/reply.rs`)**:
  - Menambahkan `Ctx`, `FromContext`, `FromRoute`, `IntoReply`, `Reply`, serta helper ambient (`db()`, `user()`, `view()`, `redirect()`, `back()`, `flash()`, `pakem::spawn`) berbasis `task_local` untuk mendukung controller dan service bersih tanpa meneruskan `req` atau `&db`.
  - Menambahkan `Page<T>`, `RequestValidator`, `AuditLogger`, serta `TestClient` untuk pengujian integrasi end-to-end.
- **Sinkronisasi `pakem-derive 1.4.0`**:
  - Menghadirkan `#[controller]`, atribut route (`#[get]`, `#[post]`, `#[put]`, `#[delete]`, `#[patch]`), `#[authorize]`, `#[can]`, `#[request]`, `#[rules]`, `#[filter]`, `#[derive(Resource)]`, `#[service]`, `#[repository]`, `#[transactional]`, `#[audit]`, `#[middleware]`, dan `#[provider]`.
  - Gaya Phase 5 (`req: Request -> PakemResult`, `ValidatedForm<T>`, `ValidatedJson<T>`) tetap dipertahankan penuh untuk kompatibilitas mundur.
- **Dokumentasi Dua Bahasa (`Modul 03`)**:
  - Menulis ulang `docs/documentations/03_controller_dan_request.md` (ID) dan menambahkan `docs/documentations/en/03_controller_dan_request.md` (EN) lengkap dengan *"Rust dalam 10 Kata"*, tangga *"Naik ke Rust Biasa"*, dan panduan migrasi dari Phase 5 ke Phase 9.

## [1.6.5] - 2026-12-12

### 🐛 Sinkronisasi `pakem-orm 0.5.4` & `pakem-derive 1.3.3`
- Memperbarui dependensi ke `pakem-orm = "0.5.4"` dan `pakem-derive = "1.3.3"` untuk memperbaiki kompilasi saat mengaktifkan kombinasi fitur `--all-features` (`pg-fast` + `any-fallback`) pada model bertipe `u64`, `NaiveDate`, `NaiveDateTime`, `Decimal`, dan `serde_json::Value`.

## [1.6.4] - 2026-12-12

### 🐛 Sinkronisasi `pakem-orm 0.5.3` — Perbaikan MSSQL `TOP (n)` & `nvarchar`/`bigint` (Closes #25)
- Memperbarui dependensi ke `pakem-orm = "0.5.3"` yang memperbaiki:
  - `req.table(...).limit(n)` pada `DatabaseKind::Mssql` agar menghasilkan `SELECT TOP (n) ...` (dan `OFFSET ... ROWS FETCH NEXT ... ROWS ONLY` saat memakai `offset`) yang kompatibel dengan SQL Server 2012+.
  - Filter `TableQueryBuilder` (`where_eq`, `or_where_eq`, dll.) kini menerima `V: Into<Value>` untuk menjaga tipe string numerik tetap `NVARCHAR` tanpa memicu error SQL Server `8114` (`nvarchar` to `bigint`).

## [1.6.3] - 2026-12-11

### ✨ Sinkronisasi `pakem-orm 0.5.1` — Ergonomi `TableQueryBuilder` & `DB::raw` (Closes #24)
- Memperbarui dependensi ke `pakem-orm = "0.5.1"` yang menghadirkan:
  - Chaining `.order_by(col, dir)` multi-kolom pada `req.table(...)` / `TableQueryBuilder`.
  - `.where_raw(sql, binds)`, `.or_where(col, op, val)` (beserta varian `.or_where_*` & `.or_where_group`), serta `.where_year` / `.where_month` / `.where_date` lintas dialek.
  - `DB::raw(pool, sql, binds)` yang menerima `&str` / `String` lokal (tidak terbatas pada `&'static str`).

## [1.6.2] - 2026-12-11

### 🔄 Sinkronisasi `pakem-orm 0.5.0` & `pakem-derive 1.3.2` (Phase 8)
- **Pembaruan Dependensi ORM (`Cargo.toml`, `src/lib.rs`)**:
  - Memperbarui dependensi ke `pakem-orm = { version = "0.5.0", default-features = false, features = ["any-fallback"] }` dan `pakem-derive = "1.3.2"`.
  - Mengekspor ulang makro `__pakem_if_any_fallback` dan `__pakem_if_not_any_fallback` dari `pakem_orm` di `src/lib.rs` agar `#[derive(PakemModel)]` bekerja melalui `pakem::prelude::*`.
- **Penanganan Pool Timeout (`src/core/error.rs`)**:
  - Memetakan `sqlx::Error::PoolTimedOut` pada `AppError::DatabaseError` menjadi HTTP `503 Service Unavailable` agar selaras dengan WP6 `pakem-orm 0.5.0`.

## [1.6.1] - 2026-12-11

### 🐛 Pembaruan `pakem-orm 0.4.1` & `pakem-derive 1.3.1` (Full Native Pool & MySQL Date/Time/Unsigned Fix)
- Memperbarui dependensi ke `pakem-orm = "0.4.1"` dan `pakem-derive = "1.3.1"` sehingga seluruh query `Model::query(req.db())`, `Model::native(req.db())`, dan `DB::raw`/`DB::exec` langsung berjalan di native pool (`MySqlPool`, `PgPool`, `SqlitePool`) tanpa terblokir validasi tipe `sqlx::Any` pada kolom MySQL `DATE`, `TIME`, `DATETIME`, `TIMESTAMP`, dan `BIGINT UNSIGNED`.

## [1.6.0] - 2026-12-11

### ✨ Phase 7: Integrasi `pakem-orm 0.4.0`, `pakem-derive 1.3.0`, & Helper Gambar (`media`)
- **Pembaruan Ekosistem ORM (`Cargo.toml`, `docs/documentations/04_model_dan_eloquent_orm.md`, `AGENTS.md`)**:
  - Memperbarui dependensi ke `pakem-orm = "0.4.0"` dan `pakem-derive = "1.3.0"` (dukungan penuh MSSQL native TDS, BLOB `Option<Vec<u8>>`, `#[pakem(lazy)]`, `Column::cast`, `DB::raw`/`DB::exec`/`DB::proc`, `string_agg`, `top`, `table_hint`, `with_cte`, `outer_apply_sub`, `cross_apply_sub`).
  - Memperbarui `AGENTS.md` dan Modul 04 dengan larangan merakit SQL mentah via `format!` dan panduan lengkap Phase 7 (termasuk pola `preview_avatar` tanpa SQL mentah).
- **Helper Media & Response Gambar (`src/support/media.rs`, `src/core/request.rs`, `src/lib.rs`)**:
  - Menambahkan `sniff_mime(&[u8])`, `strip_ole_header(&[u8])` (pemotongan header OLE warisan Delphi/VB/MS Access), dan `data_url(&[u8])` ke `pakem::support::media` dan `pakem::prelude::*`.
  - Menambahkan `Request::image(bytes)` dan `ApiRequest::image(bytes)` yang otomatis mengisi header `Content-Type`, `ETag` (SHA-256), dan `Cache-Control`.

## [1.5.2] - 2026-12-09

### 🐛 Perbaikan Mode `lite` (Tanpa Driver Database) & Pembaruan Benchmark
- **Queue No-Op (`src/core/queue/mod.rs`, `src/core/application.rs`)**:
  - Menambahkan varian `QueueBackend::Disabled` dan konstruktor `QueueManager::noop()`.
  - Mengganti fallback `sqlx::AnyPool::connect("sqlite::memory:").await.unwrap()` di `Application::build()` saat `db_pool` bernilai `None` dengan `QueueManager::noop()` agar aplikasi `lite` tanpa driver SQLx tetap dapat berjalan tanpa panic.
- **Benchmark `the-benchmarker/web-frameworks` (`benches/the-benchmarker/rust/pakem/`)**:
  - Memperbarui dependensi ke `pakem` `1.5.2` dengan `default-features = false, features = ["lite", "multipart"]` dan `config.yaml` ke `version: 1.5`.

## [1.5.1] - 2026-12-09

### ⚡ Modularisasi Feature Flags (`lite`, `api`, `fullstack`) & Zero-Bloat Build
- **Pemangkasan Fitur Inti (`Cargo.toml`, `src/lib.rs`, `src/core/`)**:
  - Memangkas fitur default `tokio` (`rt-multi-thread`, `macros`, `net`, `time`, `sync`, `signal`), `axum` (`macros`), dan `tower-http` (`catch-panic`, `cors`, `trace`).
  - Memisahkan `clap`, `zip`, dan `walkdir` ke balik fitur `cli` (`required-features = ["cli"]` pada `[[bin]] pakem`) dan `backup` agar aplikasi web tidak lagi mengompilasi dependensi CLI.
  - Membuat `pakem-blade` (`blade`), `indonesian-script` (`is-engine`), `reqwest` (`http-client`), `multipart`, `static-files`, dan `compression` opsional (`optional = true`) dengan stub aman saat nonaktif.
  - Menambahkan preset `core` / `lite` di samping `api` dan `fullstack` (default tetap `fullstack` untuk kompatibilitas mundur).
- **Ekspor `pakem-orm` `0.3.1` (`src/lib.rs`)**:
  - Mengekspor `Expr`, `SqlType`, `VarcharLen`, `Func`, serta helper (`col`, `val`, `cast`, `rtrim`, `ltrim`, `trim`, `upper`, `lower`, `coalesce`, `len`, `substr`, `concat`) ke `pakem::prelude::*`.

## [1.5.0] - 2026-12-09

### ✨ Phase 6: Integrasi `Row`, `pakem::serde`, `TableQueryBuilderExt`, & Dokumentasi ORM
- **`Row` & `TableQueryBuilderExt` (`src/core/request.rs`, `src/core/error.rs`, `src/lib.rs`)**:
  - `Request::find` kini mengembalikan `Result<Option<Row>, AppError>`.
  - Menambahkan `TableQueryBuilderExt::first_or_404("Resource")` dan mengekspor `Row`, `CursorPaginator`, `RelationFilter`, `TableQueryBuilderExt`, serta `pakem::serde` (`trim`, `trim_opt`, `empty_as_none`, `bool_from_any`, `string_from_number`, `decimal_from_any`) di `pakem::prelude::*`.
- **Dokumentasi & Pedoman (`docs/documentations/04_model_dan_eloquent_orm.md`, `AGENTS.md`)**:
  - Menambahkan panduan JOIN, grup kondisi, `cursor_paginate`, `Row`, dan `pakem::serde` di Modul 04 serta aturan wajib penggunaan getter `Row` di `AGENTS.md`.

## [1.4.2] - 2026-12-08

### ⚙️ Dukungan `.env` SQL Server (`DB_ENCRYPT` & Safe Password) Tanpa `DATABASE_URL`
- **`ConfigManager::get_db_url()` & `DatabaseConfig` (`src/core/config/mod.rs`, `src/config/database.rs`)**:
  - Menambahkan dukungan variabel `.env` `DB_ENCRYPT` (misal `DB_ENCRYPT=DANGER_PLAINTEXT`) untuk koneksi MSSQL/SQL Server tanpa perlu menulis `DATABASE_URL` secara manual.
  - Membungkus `DB_PASSWORD` otomatis dengan `{...}` bila mengandung karakter `;` atau `=` agar tidak memotong parser JDBC.
  - Menambahkan unit test `test_get_db_url_mssql_without_database_url_and_with_db_encrypt` dan `test_get_db_url_mssql_without_db_encrypt`.
- **Dokumentasi (`docs/documentations/04_model_dan_eloquent_orm.md`)**:
  - Menambahkan panduan konfigurasi `.env` MSSQL tanpa `DATABASE_URL` beserta opsi `DB_TRUST_CERT` dan `DB_ENCRYPT`.

## [1.4.1] - 2026-12-08

### 🧹 Penyeragaman `PakemResult` di Skeleton Starter, Stub & Dokumentasi
- **Skeleton & Stub (`src/cli/skeleton.rs`, `src/cli/stubs/controller.stub`)**:
  - Memperbarui `WelcomeController`, `DashboardController`, `README.md` starter, `AGENTS.md` starter, dan `controller.stub` agar seluruhnya menggunakan `PakemResult`, `req.user_or_fail()?`, `req.view(...).render().await`, dan `req.redirect(...).go().await`.
- **Dokumentasi & Pedoman (`AGENTS.md`, `README.md`, `docs/documentations/`)**:
  - Memperbarui `AGENTS.md`, `README.md`, `05_blade_template_engine.md`, dan `14_pakem_aurora_starter_kit.md` ke standar `PakemResult` Phase 5, `OptionExt::or_404`, `Model::create`, serta menghapus `FromRow` yang bentrok dengan `#[derive(PakemModel)]`.

## [1.4.0] - 2026-12-07

### ✨ Phase 5: Ergonomi Controller, Service, Request, Generator & Dokumentasi
- **`OptionExt::or_404` (`src/core/error.rs`)**:
  - Mengubah `Option<T>` menjadi `Result<T, AppError>` dengan pesan otomatis `"{nama} tidak ditemukan"` (HTTP 404 JSON envelope), tetap kompatibel mundur jika pesan sudah mengandung `"tidak ditemukan"`.
- **`Request::user_or_fail` & `AuthUser::id` (`src/core/request.rs`, `src/core/auth/mod.rs`)**:
  - Menambahkan `req.user_or_fail()` pada `Request` dan `ApiRequest` (HTTP 401 `AppError::Unauthorized` bila belum login) serta `AuthUser::id(&self) -> i64`.
- **`Model::create(pool, data)` (`pakem-derive` `1.2.0`) & Prelude (`src/lib.rs`)**:
  - Macro `#[derive(PakemModel)]` kini menghasilkan `Model::create(pool, data)` yang menyimpan record dan langsung mengembalikan `Self` dengan primary key terisi.
  - `pakem::prelude::*` mengekspor `async_trait` dan `sqlx` agar model cukup memakai `use pakem::prelude::*;`.
- **`render()` & `go()` Tanpa Argumen (`src/core/view.rs`, `src/core/response.rs`, `src/core/request.rs`)**:
  - Menambahkan `BoundViewBuilder::render(self) -> PakemResult` dan `BoundRedirect::go(self) -> PakemResult` yang menyimpan salinan `Session`, `AppState`, `CsrfToken`, dan `Locale` dari `Request`.
  - `ViewBuilder::render(req)` dan `Redirect::go(req)` lama dipertahankan dengan atribut `#[deprecated(since = "1.4.0")]`.
- **Generator `canting make:service` & `make:crud` (`src/cli/mod.rs`, `src/cli/stubs/`)**:
  - Memperbarui stub `service.stub`, `crud_service.stub`, `crud_request.stub` (`Create<Model>Request` + `Update<Model>Request`), `crud_controller.stub`, `crud_api_controller.stub`, `model.stub`, dan `auth_controller.stub` ke standar `PakemResult` & ergonomi Phase 5.
  - Menambahkan `tests/generator_test.rs` untuk memverifikasi `cargo check` pada proyek hasil generate.
- **Dokumentasi (`docs/documentations/`)**:
  - Memperbarui [03_controller_dan_request.md](docs/documentations/03_controller_dan_request.md) dan membersihkan pola `impl IntoResponse`, `.unwrap()`, `.expect()`, serta `.unwrap_or_default()` di modul dokumentasi terkait.

## [1.3.1] - 2026-12-04

### ⚡ Tuning Performa Full-Stack Default Middleware & Benchmark Update
- **Middleware Hot-Path (`src/core/application.rs`, `src/http/middleware.rs`, `src/core/rate_limit.rs`, `src/core/monitor/`, `src/core/telescope/manager.rs`, `src/core/i18n/middleware.rs`)**:
  - Menghapus pemasangan ganda `security_headers` di `Application::build_router` (sudah diterapkan oleh `HttpKernel::global_middleware`) dan mengubah header security menjadi zero-alloc (`HeaderName::from_static` / `HeaderValue::from_static`).
  - Menambahkan `is_http_log_enabled()` (`OnceLock`) pada `logger` agar nonaktif di `APP_ENV=production|prod` (kecuali `HTTP_LOG=true`), menghilangkan bottleneck mutex `stdout` per request.
  - Memecah `RATE_BUCKETS` menjadi **64 shard** (`Mutex<HashMap<Cow<'static, str>, RateLimitEntry>>`), meng-cache `RateLimitConfig::cached()` & `trusted_proxies()` via `OnceLock`, dan memformat `X-RateLimit-*` di stack tanpa alokasi heap.
  - Menambahkan fast-path zero-allocation (`contains_ascii_ci`) di `WafEngine::scan_signature`, `&str` `extract_client_ip`, caching `TelescopeManager::is_enabled()` via `OnceLock`, serta urutan cek query/header sebelum fallback config di `localization_middleware`.
- **Dependensi & Benchmark (`Cargo.toml`, `benches/README.md`)**:
  - Memperbarui dependensi ke `pakem-blade = "1.1.4"`.
  - Memperbarui `benches/README.md` dengan hasil ukur `Pakem 1.3.0` (`c=64`, `5s`, `err=0`): Full-Stack Default melonjak **5.1x–5.4x** dari `6,730–6,948 RPS` menjadi **`35,600–36,419 RPS`** (`p99 = 3.37–3.54 ms`), dan `/db-users` mencapai **`47,760.6 RPS`** (`+40%`).

## [1.3.0] - 2026-12-04

### ✨ Pakem DX Evolution (Response, Validation, Controller, Service & Docs)
- **Modern JSON Envelope & HTTP 422 (`src/core/error.rs`, `src/core/validation.rs`, `src/core/middleware.rs`, `src/http/middleware.rs`)**:
  - Menyeragamkan `AppError` dan helper error middleware (`error_json`, Zero-Panic Boundary JSON) ke Modern JSON Envelope (`{ "success": false, "error": ... }`).
  - Memperbaiki `AppError::ValidationError` dan varian baru `AppError::ValidationFields` agar mengembalikan HTTP `422 Unprocessable Entity` dengan map `errors` per-field (`e.to_map()`).
  - Memperbaiki `ValidatedJson<T>` agar mempertahankan konteks error deserialisasi JSON (`e.body_text()`) pada HTTP `400`.
  - `ApiResponse<T>` (`{ "metaData", "response" }`) tetap dipertahankan sebagai custom wrapper opsional.
- **Ergonomi Controller, Redirect & Upload (`src/core/request.rs`, `src/core/response.rs`, `src/core/upload.rs`)**:
  - Menyetarakan `ApiRequest` dengan helper `Request` (`pagination`, `query_val`, `query`, `id`, `header`, `user_id`, `authorize`, `created`, `not_found`, `bad_request`, `unauthorized`, `forbidden`, `unprocessable`, `paginate`) lewat helper internal bersama.
  - Memperbaiki `query_val()` menggunakan `url::form_urlencoded::parse` untuk dekode percent-encoding.
  - Menambahkan dukungan pemanggilan tanpa `&` pada `Redirect::go(req)` (`Borrow<Request>`), `with_success`/`with_error`/`with_info`/`with_warning` (`impl AsRef<str>`), serta `UploadedFile::store` / `store_as` / `PakemMultipart::store_image(req.storage(), ...)` (`IntoStorage`).
- **Service & Data Access (`src/core/error.rs`, `src/lib.rs`)**:
  - Menambahkan `ServiceResult<T>` di `pakem::prelude::*` dan `impl From<validator::ValidationErrors> for AppError`.
- **Pedoman AI, Starter Skeleton & Dokumentasi (`AGENTS.md`, `src/cli/skeleton.rs`, `docs_portal/`)**:
  - Menegaskan kebijakan **Eloquent-first (`PakemModel`)** untuk CRUD dan **Query Builder** untuk kecepatan super, serta sintaks Blade **tanpa `$`** (`$` tetap opsional).
  - Menambahkan modul dokumentasi **27. Memahami Konsep Rust di Balik Pakem** (`docs_portal/src/27_memahami_konsep_rust.md`).

## [1.2.6] - 2026-12-03

### ✨ Ergonomi Pemula (`PakemMultipart`, `Request::user_id`) & Example KontakManajer
- **Helper Multipart Ramah Pemula (`src/core/upload.rs`)**:
  - Menambahkan `PakemMultipart::str(name)`, `str_or(name, default)`, `i64_or(name, default)`, `bool(name)`, dan `flag(name)` agar controller tidak perlu menulis helper parsing/trimming manual.
  - Menambahkan `PakemMultipart::store_image(&req, field, dir, max_mb, thumbnail).await` untuk validasi gambar, batas ukuran, auto-thumbnail, dan penyimpanan ke `/storage/<dir>/...` dalam 1 baris.
- **Helper User ID di `Request` (`src/core/request.rs`)**:
  - Menambahkan `Request::user_id() -> Option<i64>` dan `Request::user_id_or_fail() -> Result<i64, AppError>`.
- **Example Aplikasi Lengkap (`examples/contact_manager.rs`)**:
  - Menambahkan contoh aplikasi **KontakManajer** (Basic Auth, seluruh tipe input HTML dari teks hingga upload gambar avatar dengan preview, serta Blade UI modern), tersinkron dengan repositori [pakem-rs/examples-contact-manager](https://github.com/pakem-rs/examples-contact-manager) dan tutorial di `pakem.my.id`.

---

## [1.2.5] - 2026-12-03

### ⚡ `TemplateCache` ViewEngine, `ApiRequest` Fast-Path & Hardening Rate Limiter
- **Blade `TemplateCache` di `ViewEngine` (`src/core/view.rs`)**: `ViewEngine::render()` kini otomatis menggunakan `render_cached_v2()` dengan `CacheMode::Production` (saat `APP_ENV=production`) atau `CacheMode::Development`, menghilangkan re-parsing template di setiap request HTTP.
- **`ApiRequest` & Lazy Session Lookup (`src/core/request.rs`, `src/lib.rs`)**:
  - Menambahkan extractor ringan `ApiRequest` (re-export di `pakem::prelude::*`) untuk endpoint REST API stateless tanpa `Session`, `CsrfToken`, maupun alokasi `Arc<Mutex>`.
  - Mengubah `Request::from_request_parts` agar hanya memanggil `session.get::<AuthUser>("user").await` bila `AuthUser` belum ada di extensions dan header `Cookie` tersedia.
  - Menghapus `.unwrap()` di `Request::table()` dan menambahkan `Request::try_db_arc() -> Result<Arc<DatabasePool>, AppError>`.
- **Hardening & In-Memory Atomic `RateLimiter` (`src/core/rate_limit.rs`)**:
  - Mengganti round-trip JSON `CacheManager` per request dengan in-memory bucket `RATE_BUCKETS` berkapasitas terbatas (`MAX_RATE_LIMIT_BUCKETS = 50_000`) untuk mencegah *memory exhaustion* saat flood.
  - Menambahkan `extract_client_ip` dengan validasi `ConnectInfo<SocketAddr>`, parsing `IpAddr`, dan pengecekan `TRUSTED_PROXIES` agar header `X-Forwarded-For` / `X-Real-IP` tidak dapat di-spoof.

---

## [1.2.4] - 2026-12-03

### 🛡️ Mini System & WAF Monitor, Preset `api`/`fullstack` & Hardening
- **Feature-Gated `api` vs `fullstack` Preset (`Cargo.toml`)**: Memisahkan dependensi berat (`wasmi` via `wasm`, `image` codec ringan via `media`, `oauth2` via `socialite`, `tokio-cron-scheduler` via `scheduler`, `rustyline` via `tinker`, `sysinfo` via `monitor`) agar proyek mode `api` memiliki binary jauh lebih ramping dan kompilasi lebih cepat, sementara mode `fullstack` tetap baterai lengkap.
- **Mini System & WAF Monitor (`feature = "monitor"`, default aktif di `fullstack`)**:
  - Menambahkan telemetry sistem (CPU %, System RAM, App RSS, Uptime), **Mini WAF** (`WAF_MODE=monitor|block|off`, deteksi SQLi/XSS/LFI/CmdInj + blokir IP langsung dari dashboard), dan **Integrity Guard** (pemindaian ekstensi berbahaya & *magic-bytes mismatch* pada `storage/app/public/` & `public/`).
  - Menyediakan dashboard `/_pakem/monitor` dan `/_pakem/telemetry` (otomatis terbuka di `local`/`APP_DEBUG=true`, wajib login role `developer`/`admin` atau `MONITOR_TOKEN` di `production`).
- **Optimasi `Router::serve_minimal()` & `fast-alloc`**: Menggunakan jalur cepat HTTP/1.1 (`hyper::server::conn::http1::Builder` + `pipeline_flush(true)` + `TCP_NODELAY`) serta opsi `fast-alloc` (`mimalloc`).
- **CORS, Notifikasi, Timezone & Keamanan**: Menambahkan `CorsConfig` (`CORS_ALLOWED_ORIGINS`), melengkapi `Notify::send` (`to_database` & `to_whatsapp`), menambahkan `pakem::support::time` berbasis `APP_TIMEZONE`, memperbaiki UTF-8 slicing di `LogDriver::send`, mengurangi `.unwrap()` di `rate_limit.rs`, serta memperbarui `pakem-blade` ke `1.1.3`.

---

## [1.2.3] - 2026-12-03

### ⚙️ Konfigurasi Terpusat (`src/config/`), Full Bcrypt Default & `storage:link`
- **Modul Konfigurasi Terpusat (`src/config/`)**: Menambahkan `PakemConfig` dengan cache `OnceLock` (zero-overhead per request) yang memuat pengaturan dari `.env` satu kali saat boot untuk `app` (`APP_TIMEZONE`, `APP_LOCALE`, `APP_KEY`, `APP_NAME`, `APP_ENV`, `APP_DEBUG`, `APP_URL`), `database`, `auth`, `cache`, `queue`, `filesystem`, `mail`, `logging`, dan `rate_limit`.
- **Full Bcrypt sebagai Default (`AUTH_TRI_LAYER=false`)**: Menjadikan `AUTH_TRI_LAYER=false` sebagai default di `AuthConfig`, `.env.example`, dan template scaffolding sehingga `Hash::make` menggunakan full standard Bcrypt secara default (opsi Tri-Layer tetap tersedia via `AUTH_TRI_LAYER=true` atau `make_tri_layer()`).
- **Storage Public Symlink (`storage:link`)**: Menambahkan command `pakem storage:link` serta auto-linking best-effort `public/storage` -> `storage/app/public` saat scaffolding proyek baru (mendukung symlink Unix maupun symlink/NTFS junction Windows tanpa hak admin), melengkapi static serving `/storage` bawaan Axum.
- **Auto-Generate Key di Skeleton**: `pakem new` kini otomatis men-generate `APP_KEY` dan `JWT_SECRET` acak di `.env` serta menyertakan `APP_TIMEZONE=Asia/Jakarta`, `APP_LOCALE=id`, dan `AUTH_TRI_LAYER=false`.

---

## [1.2.2] - 2026-12-03

### 🚀 Peningkatan Produksi, RBAC Router, View Composer & Zero-Overhead `serve_minimal`
- **Router RBAC Deklaratif (`src/core/router.rs`)**: Menambahkan `.auth()`, `.permission("...")`, `.role("...")`, dan `auth_middleware` langsung pada `Router` / `Router::group`.
- **View Composer & Global Data (`src/core/view.rs`)**: Menambahkan `View::share(key, val)`, `View::composer(pattern, |req, ctx| ...)`, serta auto-injeksi `is_admin`, `user_name`, dan `auth_user`.
- **Serde Helpers SQL (`pakem::sql`)**: Menambahkan `pakem::sql::datetime_string` dan `pakem::sql::flexible_f64` untuk menangani tipe `DATETIME` & `DECIMAL`/`NUMERIC` SQL secara aman.
- **Auth Multi-App (`AUTH_FALLBACK_KEYS`)**: Menambahkan dukungan `AUTH_FALLBACK_KEYS` (comma-separated), `make_with_key`, dan `check_with_keys` pada `core::auth::hash`.
- **`Router::serve_minimal()`**: Menambahkan mode serve stateless zero-`AppState`-clone (`124.6k RPS`, setara Axum 0.8 polos).
- **Dependensi & CI**: Memperbarui `pakem-orm` ke `0.1.3` dan `pakem-blade` ke `1.1.2`, mewajibkan `--all-features` di `.github/workflows/ci.yml`, serta menyelaraskan `README.md` dengan filosofi PAKEM (*Productivity · Performance · Safety · Simplicity*).

---

## [1.2.1] - 2026-12-01

### 🐛 Perbaikan Dependensi & Dokumentasi (`docs.rs`)
- Memperbarui dependensi `pakem-orm` menjadi `0.1.2` (memperbaiki error missing `url` pada fitur `mssql` agar build `docs.rs` dengan `all-features = true` sukses, sekaligus membawa optimasi `NativeQueryBuilder::get` sinkron, dukungan native MSSQL, dan pool production).
- Menambahkan benchmark sesuai spesifikasi `the-benchmarker/web-frameworks` (`examples/bench_web_frameworks.rs`, `examples/bench_web_frameworks_load.rs`, dan `.github/workflows/benchmark.yml`).

---

## [1.2.0] - 2026-12-01

### 🚀 Ekstraksi `pakem-orm` Mandiri & ORM Generasi Baru (P0–P5)
- **Ekstraksi Crate ORM Mandiri (`pakem-orm v0.1.0`)**:
  - Memisahkan seluruh lapisan database & ORM ke crate [`pakem-orm`](https://github.com/pakem-rs/pakem-orm) yang bebas dari web stack (`axum`, `tower`, `wasmi`, `image`), lalu me-re-export lewat `pakem::database` tanpa breaking change bagi aplikasi Pakem.
- **Safety & Anti-SQL Injection (P0)**:
  - Validasi nama kolom terhadap `Model::COLUMNS` (atau identifier `table.column` untuk join/pivot) serta whitelist operator dan arah `ORDER BY` pada `QueryBuilder`.
  - Mengganti fallback `SELECT COALESCE(MAX(id), 0)` di `orm.rs` & `audit.rs` dengan `RETURNING` / `LAST_INSERT_ID()` pada koneksi yang sama.
  - Menambahkan `[profile.bench]` (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `debug = true`).
- **Typed Columns, Native Execution & DSL Breadth (P1–P5)**:
  - Menambahkan `Column<M, T>`, `Condition<M, V>`, `Order<M>`, `NativeQueryBuilder` (`Model::native(&pool)`), grup `OR` (`where_group` / `or_where_group`), keyset chunking (`chunk_by_id`), serta batched eager loading (`batch_load_has_many`, `batch_load_belongs_to`).
  - Menambahkan `#[doc(hidden)] pub mod __private`, `rust-version = "1.85"`, `[package.metadata.docs.rs]`, scoreboard `docs/maturity.md`, serta contoh `standalone_orm` & `axum_orm`.

---

## [1.0.6] - 2026-11-28

### 📦 Rilis Kestabilan, Keamanan & Benchmark Reproducible
- **Crate Ecosystem & Dependencies**:
  - Menggunakan `pakem-derive = "1.0.5"` (menggantikan `pakem_macros` agar konsisten memakai tanda hubung `-` di crates.io).
  - Pembaruan `wasmi` ke versi non-yanked (`2.0.3`).
- **Security Hardening & Transparansi**:
  - Menambahkan `LICENSE` (MIT) dan `SECURITY.md` (*responsible disclosure*).
  - Constant-time comparison (`subtle::ConstantTimeEq`) untuk legacy SHA-1 & MD5 + flag opt-out `AUTH_ALLOW_LEGACY_WEAK_HASH=false`.
  - Hardening `/pakem/telescope` (default mati di production) + redaksi otomatis field/query sensitif.
  - Batas fuel (`1_000_000`) & memori (`16 MiB`) pada sandbox WASM serta batas kedalaman (`64`) & timeout (`500ms`) pada `.is`.
- **Ergonomi, Skalabilitas & Benchmark**:
  - Menambahkan typed extractors ringan (`ExtractDb`, `AppSession`, `OptionalUser`), trait `RequestLike`, dan `DatabasePool::raw_pool()`.
  - Menambahkan `Application::without_default_middleware()` & `.with_default_middleware(bool)`.
  - Upgrade queue DB (`FOR UPDATE SKIP LOCKED`, `UPDLOCK, READPAST`, `failed_jobs`, exponential backoff) & `Scheduler::cron_on_one_server()`.
  - Menambahkan benchmark reproducible (`benches/README.md`, `examples/bench_server.rs`, `examples/bench_load.rs`).

---

## [1.0.5] - 2026-11-27

### 🦀 Rust 2024 Edition & Axum 0.8 Upgrade
- **Modernisasi Fondasi Inti (Pull Request #23 oleh @nextcore)**:
  - **Migrasi ke Rust 2024 Edition (`edition = "2024"`)**:
    - Diterapkan pada root manifest serta seluruh ekosistem crate (`canting`, `pakem-live`, `pakem-macros`, `indonesian-script`, `pakem`).
    - Penyesuaian aturan keselamatan Rust 2024 pada fungsi mutasi environment variable (`std::env::set_var` / `remove_var`) dengan membungkusnya dalam blok `unsafe` yang terdokumentasi.
  - **Web Engine & Middleware Modern (Axum 0.8 Stack)**:
    - Upgrade `axum` ke `0.8.9` (termasuk pada `pakem-live`).
    - Upgrade `tower-http` ke `0.6.11`.
    - Upgrade `tower-sessions` & `tower-sessions-sqlx-store` ke `0.15.0` / `0.15.1`.
    - Upgrade `axum_csrf` ke `0.11.0` dan `axum-extra` ke `0.10.3`.
  - **Adaptasi API & Ergonomi Developer**:
    - **Native Async Traits**: Menghapus dependensi macro `#[async_trait]` pada implementasi extractor `FromRequest` dan `FromRequestParts` (mengadopsi native async trait bawaan Axum 0.8).
    - **WebSocket Messages**: Menyesuaikan payload `Message::Text` ke tipe data zero-copy `Utf8Bytes`.
    - **Service & Sync Bounds**: Menyelaraskan signature generic middleware pada `Router` dan `Application` agar mematuhi syarat `Sync + 'static` Axum 0.8.
    - **Backward Compatibility Rute**: Router Pakem otomatis menormalisasi sintaks parameter `:param` (gaya Express/Laravel) menjadi `{param}` (bawaan Axum 0.8) sehingga tidak memecahkan aplikasi yang sudah ada.

### 📦 Dekoupling Ekosistem & Konsistensi Penamaan Crate
- **Repositori Independen**: Memisahkan sub-crate dan starter kit menjadi repositori mandiri (`pakem-macros`, `pakem-blade`, `pakem-live`, `canting`, dan `pakem`) dengan dukungan pengembangan lokal via `.cargo/config.toml` (`[patch.crates-io]`).
- **Konsistensi Nama Crate**: Mengganti nama package `pakem_macros` menjadi `pakem-macros` di crates.io agar seluruh ekosistem konsisten memakai tanda hubung (`-`).
- **Pembaruan `canting` CLI**: Menambahkan perintah `canting update` (ringkasan diff paket ala Composer, `--dry-run`, `--pakem-only`) dan menyempurnakan `canting upgrade` dengan UI streaming progress interaktif.
- **Pembaruan Starter `pakem`**: Memasang logo resmi SVG Canting, memperbarui copywriting bernuansa batik Pekalongan pada halaman welcome, serta menyelaraskan versi `1.0.5` / `Rust 2024` / `Axum 0.8`.

### 🛡️ Keamanan, Transparansi & Ergonomi Core (Phase 1–3)
- **Auth & Security Policy**:
  - Menambahkan [SECURITY.md](./SECURITY.md) untuk jalur pelaporan kerentanan (*responsible disclosure*).
  - Menggunakan pembandingan constant-time (`subtle::ConstantTimeEq`) pada verifikasi legacy SHA-1 & MD5 di `LegacyAuthAdapter`, serta menambahkan flag `AUTH_ALLOW_LEGACY_WEAK_HASH=false` untuk menonaktifkan hash lemah pasca-migrasi.
  - Memperjelas dokumentasi bahwa keamanan password bertumpu pada **Bcrypt (Cost 12) + HMAC-SHA256 Pepper (`APP_KEY`)**, dengan Sandi A-N sebagai pre-encoding opsional.
- **Hardening `/telescope` & Sandbox WASM / `.is`**:
  - `/pakem/telescope` kini nonaktif secara default saat `APP_ENV=production|prod` (kecuali `TELESCOPE_ENABLED=true`) dan meredaksi field/query sensitif (`password`, `token`, `secret`, `api_key`, `authorization`, `cookie`).
  - Menambahkan batas `wasmi` fuel (`1_000_000`) & memori (`16 MiB`) pada sandbox WASM, serta batas kedalaman rekursi (`64`) dan timeout (`500ms`) pada interpreter `.is`.
  - Menambahkan workflow CI [.github/workflows/ci.yml](.github/workflows/ci.yml) (`cargo check`, `cargo clippy -- -D warnings`, security tests, dan `cargo audit`).
- **Modularitas Feature Flags, Typed Extractors & Escape Hatch**:
  - Menambahkan taksonomi feature flags (`queue`, `echo`, `scheduler`, `wasm`, `is-engine`) dan tabel status modul (`Stable` vs `Experimental`) di `README.md`.
  - Menambahkan extractor ringan (`ExtractDb`, `AppSession`, `OptionalUser`) dan trait `RequestLike` di samping `Request`.
  - Menambahkan `DatabasePool::raw_pool()` sebagai escape hatch ke `sqlx::Pool<Any>` mentah.
- **Multi-Node Queue, Scheduler & Reproducible Benchmarks (Phase 4)**:
  - Queue worker DB kini menggunakan klaim atomik (`FOR UPDATE SKIP LOCKED` di Postgres/MySQL, `UPDLOCK, READPAST` di MSSQL, dan optimistic update di SQLite), retry dengan *exponential backoff*, serta tabel `failed_jobs`.
  - Scheduler menambahkan `cron_on_one_server()` berbasis `CacheManager` (Redis/Moka) untuk mencegah eksekusi ganda lintas instance.
  - Menambahkan `benches/README.md`, `benches/run_bench.ps1`, `examples/bench_server.rs`, `examples/bench_load.rs`, dan `examples/bench_axum_plain.rs` untuk benchmark reproducible (termasuk perbandingan lintas framework).
  - Menambahkan `Application::without_default_middleware()` dan `Application::with_default_middleware(bool)` untuk mode API ultra-ringan tanpa overhead middleware bawaan.

---

## [1.0.4] - 2026-11-26

### 🔑 Application Key Generator (`canting key:generate`)
- **CLI Security Tooling**:
  - Perintah baru `canting key:generate` (dan `pakem key:generate`) untuk menghasilkan kunci enkripsi aplikasi 256-bit (CSPRNG) berstandar industri.
  - Format output standar Laravel: `base64:<32-byte-base64>` dan opsi `--cipher hex`.
  - **Flag Fleksibel**:
    - `--show`: Menampilkan kunci enkripsi ke terminal stdout tanpa memodifikasi berkas.
    - `--force`: Guard proteksi jika lingkungan terdeteksi produksi (`APP_ENV=production` atau `APP_ENV=prod`).
    - `--env <path>`: Menargetkan berkas environment kustom (default: `.env`).
    - `--jwt`: Sekaligus membangkitkan dan menyelaraskan `JWT_SECRET` acak baru.
  - **Auto-Generate pada Scaffolding Baru**: Perintah `canting new <nama>` otomatis menyertakan `APP_KEY` unik segar pada berkas `.env` yang dibangkitkan.

### 🛡️ Clean Total Rebranding & Architecture Hardening
- **Pembersihan Bersih Total Identitas Warisan**:
  - Menghapus tuntas seluruh string, alias backward-compatibility, dan fallback migrasi lama di seluruh berkas framework (114+ file) sehingga bersih 100% menjadi namespace murni Pakem Framework.
  - Pembaruan dependensi crates.io yang di-yank: `clipboard-win` (5.4.3), `spin` (0.9.9), `wasmi` (2.0.2), dan `wasmi_core` (2.0.2).

### ⏳ Interactive Rate Limit Queue Interface
- **Enhanced Browser UX**: Tampilan antrean penundaan request HTML responsif dengan visualisasi progress circular ring countdown otomatis sebelum reload.

---

## [1.0.3] - 2026-11-24

### 🛡️ Production Template Shield & Anti-Inspection
- **Proteksi Source Code & Anti-Copas Template di Mode Production**:
  - Direktif Blade baru: `@productionShield` (atau dipicu via builder `View::make(...).shield()` dan env `BLADE_PRODUCTION_SHIELD=true`).
  - Menginjeksikan script dan styling protektif saat mode production aktif:
    - **Anti-Context Menu**: Mematikan klik kanan (`contextmenu`) pada halaman.
    - **Shortcut Interception**: Memblokir tombol pintas Developer Tools dan View Source (`F12`, `Ctrl+Shift+I`, `Ctrl+Shift+J`, `Ctrl+Shift+C`, `Ctrl+U`, `Ctrl+S`).
    - **Anti-Debugger Loop**: Loop `debugger` asinkron dinamis untuk membekukan eksekusi script jika DevTools dipaksa dibuka.
    - **DevTools Resizing Detector**: Mendeteksi pembukaan docked DevTools via kalkulasi selisih `outerWidth - innerWidth` dan `outerHeight - innerHeight`.
    - **CSS Protection**: Mencegah seleksi teks (`user-select: none`) dan drag gambar (`user-drag: none`).
  - **HTML Minification**: Helper minifikasi HTML (`View::make(...).minify()` atau env `BLADE_MINIFY_HTML=true`) untuk memangkas komentar HTML, baris kosong, dan spasi redundan antar tag sehingga struktur template sulit diintip.

### 🎨 Blade Engine & Cloner Compatibility Enhancements (`canting clone:laravel`)
- **Dukungan Parameter `@include` Lengkap**:
  - Mendukung array binding Laravel: `@include('view.name', ['key' => $val, 'title' => 'Judul'])`.
  - Mendukung sintaks `compact()`: `@include('view.name', compact('user', 'status'))`.
  - Sub-context isolation: Variabel parameter di-pass ke sub-view yang di-include tanpa mencemari parent context.
  - Mendukung `@includeIf`, `@includeWhen`, dan `@includeUnless`.
- **Komponen Blade Modern (`<x-... />`)**:
  - Mendukung self-closing component: `<x-alert type="warning" message="Perhatian!" />`.
  - Mendukung block component dengan slot: `<x-card title="Judul">Konten slot utama</x-card>`.
  - Mendukung named slot: `<x-slot:header>Judul Header</x-slot:header>` dan `<x-slot:footer>Tombol Aksi</x-slot:footer>`.
  - Mengakses slot di template via `{{ $slot }}` dan `{{ $slot_header }}`.
- **Asset Bundler Integration**:
  - Direktif `@vite(['resources/css/app.css', 'resources/js/app.js'])` untuk bundle modern.
  - Helper Laravel Mix: `{{ mix('css/app.css') }}`.
- **Ekspansi Helper Fungsi & Sintaks Blade**:
  - `request()->is(...)` dan `request()->routeIs(...)` untuk navigasi aktif.
  - `session('key')` untuk membaca session flash atau state.
  - `auth()->user()`, `auth()->check()`, dan `auth()->id()`.
  - String manipulation: `Str::limit($text, $limit)` dan `Str::slug($text)`.
  - Operator Ternary PHP/Blade: `{{ $isActive ? 'active' : 'inactive' }}`.
- **Pembersihan Syntax pada Cloner (`view_converter.rs`)**:
  - Netralisasi blok `@php ... @endphp` menjadi komentar informatif.
  - Konversi otomatis `@session('status') ... @endsession` menjadi `@if(session('status'))`.
  - Konversi operator PHP null-safe `?->` menjadi operator dot `.` yang didukung engine Blade Pakem.

### 🛡️ AI Governance & Data Protection (Vibe Coding Guidelines)
- **Pencegahan Kebocoran Data Sensitif ke Model AI**:
  - File `.aiignore` dan `.cursorignore` terstandarisasi untuk memblokir AI IDE/Agent dari membaca file rahasia (`.env`, sertifikat, database dump, file token).
  - Peningkatan `.gitignore` untuk menyaring file `.env*`, `*.pem`, `*.key`, `*.sql`, `*.dump`, database SQLite, folder `storage/`, dan direktori AI scratch.
  - Penambahan **Bagian 8: Perlindungan Data, Privasi & AI Governance** pada pedoman `AGENTS.md`.
  - Update `canting new` (`skeleton.rs`) dan `canting ai:context` (`ai_context.rs`) agar setiap proyek baru yang dibuat otomatis menyertakan perlindungan AI governance secara default.

---

## [1.0.2] - 2026-11-22

### 🌐 Universal OpenAPI & Swagger Contract Cloner (`canting clone:api`)
- **Transpiler Kontrak REST API (.NET / Golang / Java / Node) ke Pakem Framework**:
  - Subcommand baru: `canting clone:api <SWAGGER_URL_ATAU_FILE>` (alias: `api:clone`).
  - **Dukungan Dual Format**: Mendukung spesifikasi Swagger 2.0 (`definitions`) dan OpenAPI 3.x (`components.schemas`).
  - **Multi-Source Fetcher**: Menerima file JSON lokal maupun URL HTTP/HTTPS secara langsung.
  - **DTO Model Generator (`schema_parser.rs`)**:
    - Mengonversi skema JSON ke Rust DTO struct `#[derive(Serialize, Deserialize)]`.
    - Menangani tipe data bertipe kuat (`integer`, `int32/int64`, `number/float/double`, `boolean`, `array`, `object`).
    - Menangani field `required` vs `Option<T>` serta pemetaan `#[serde(rename = "...")]`.
    - Mendaftarkan seluruh DTO ke `src/app/dto/mod.rs`.
  - **API Routes & Controller Generator (`endpoint_parser.rs`)**:
    - Memetakan path dan method HTTP ke `routes/api.rs`.
    - Mengelompokkan endpoint berdasarkan Tag/prefix menjadi modul controller (`src/app/controllers/*_controller.rs`).
    - Menghasilkan handler stub yang mengembalikan `PakemResult` dengan format respons JSON seragam.

### 🇮🇩 CodeIgniter 3 & 4 Application Cloner (`canting clone:ci`)
- **Transpiler Proyek CodeIgniter ke Pakem Framework**:
  - Subcommand baru: `canting clone:ci <PATH_PROYEK_CI>` (alias: `ci:clone`).
  - **Dukungan Dual Arsitektur**: Otomatis mendeteksi struktur CodeIgniter 3 (`application/`) maupun CodeIgniter 4 (`app/`).
  - **CI Model Parser (`model_parser.rs`)**:
    - Memindai model CI3 (`extends CI_Model`) dan CI4 (`extends Model` / `CodeIgniter\Model`).
    - Otomatis membersihkan prefix/suffix nama class (`User_model`, `UserModel`, `M_Barang` ➔ `User`, `Barang`).
    - Menguraikan properti `$table`, `$primaryKey`, `$allowedFields`, dan timestamps.
    - Membangkitkan Struct Model Rust `#[derive(PakemModel)]` dan mendaftarkannya ke `src/app/models/mod.rs`.
  - **CI Routes Transpiler (`route_parser.rs`)**:
    - Mendukung routes format CI3 (`$route[...] = '...'`) dan CI4 (`$routes->get(...)`).
    - Otomatis menormalisasi wildcard route CI (`(:num)`, `(:segment)`, `(:any)`) ke standar RESTful parameter (`{id}`, `{slug}`).
    - Menghasilkan file routing `routes/web.rs`.
  - **CI Native PHP View to Blade Pakem Converter (`view_converter.rs`)**:
    - Mengonversi sintaks view PHP native CI (`<?= $var ?>`, `<?php echo ...; ?>`) menjadi tag Blade `{{ $var }}`.
    - Mengonversi struktur kontrol PHP (`<?php if(...): ?>`, `<?php foreach(...): ?>`) menjadi direktif `@if(...)` dan `@foreach(...)`.
    - Mengonversi helper form CI (`form_open('login')`, `form_close()`) menjadi form HTML dengan proteksi bawaan `@csrf`.
  - **CI Controller Generator (`controller_parser.rs`)**:
    - Mengonversi method controller CI3/CI4 menjadi controller Rust yang mematuhi Unified `Request` bundle dan `PakemResult`.

### 🚀 Polyglot Application Logic Cloner (`canting clone:laravel`)
- **Transpiler Proyek Laravel ke Pakem Framework**:
  - Subcommand baru: `canting clone:laravel <PATH_PROYEK_LARAVEL>` (alias: `laravel:clone`).
  - **Eloquent Model Parser (`model_parser.rs`)**:
    - Memindai file PHP di `app/Models/*.php` dan `app/*.php`.
    - Otomatis mengekstrak `$table`, `$primaryKey`, `$fillable`, `$casts`, `$timestamps`, dan `SoftDeletes`.
    - Otomatis mentranspilasikan relasi Eloquent:
      - `hasMany(Comment::class)` ➔ `has_many!(Comment, "post_id");`
      - `belongsTo(User::class)` ➔ `belongs_to!(User, "user_id");`
      - `belongsToMany(Role::class, 'role_user')` ➔ `belongs_to_many!(Role, "role_user", "user_id", "role_id");`
      - `hasOne(Profile::class)` ➔ `has_one!(Profile, "user_id");`
    - Membangkitkan Struct Model Rust `#[derive(PakemModel)]` lengkap dengan anotasi tabel dan auto-update `models/mod.rs`.
  - **Routes Transpiler (`route_parser.rs`)**:
    - Memindai `routes/web.php` dan `routes/api.php`.
    - Mentranspilasikan `Route::get`, `Route::post`, `Route::put`, `Route::patch`, `Route::delete` menjadi route Pakem Rust.
    - Mendukung ekspansi otomatis `Route::resource('posts', PostController::class)` menjadi 7 route RESTful standar (index, create, store, show, edit, update, destroy).
  - **Blade View Converter (`view_converter.rs`)**:
    - Mengonversi template Blade PHP (`resources/views/**/*.blade.php`) menjadi format Pakem (`.blade.rs`).
    - Otomatis menerjemahkan pemanggilan objek PHP `$post->user->name` menjadi `$post.user.name` dan `$loop->iteration` menjadi `$loop.iteration`.
  - **Controller Generator (`controller_parser.rs`)**:
    - Menganalisis method public controller Laravel dan menghasilkan controller Pakem Rust yang mematuhi pedoman `AGENTS.md` (Unified `Request` parameter tunggal, `View::make()`, dan `PakemResult`).
  - Mendukung opsi CLI fleksibel: `--dry-run`, `--models-only`, `--routes-only`, `--views-only`, `--with-controllers`, dan `--output <DIR>`.

### 🛡️ Kriptografi Nusantara: Enhanced Sandi A-N (Layer 0) & Multi-Framework Legacy Auth Migration
- **Enhanced Sandi A-N Hybrid (Layer 0 Pre-Hash Engine)**:
  - Menggabungkan kearifan persandian kepramukaan dan keraton Nusantara dengan teknik manipulasi bit modern Rust.
  - **Arsitektur Hybrid S-Box & Key-Dependent Dynamic Masking**:
    - Substitusi alfabet A-N ($A-M \leftrightarrow N-Z, a-m \leftrightarrow n-z$) dan inversi numerik 0-5 ($0-4 \leftrightarrow 5-9$).
    - *Cucuk Canting Interleaving* (transposisi pasangan indeks genap-ganjil) menghancurkan pola kata dan susunan fonetik natural language.
    - **Key-Dependent Stream Masking**: Bitwise diffusion yang diderivasi langsung dari `APP_KEY` rahasia aplikasi. Tanpa `APP_KEY`, mustahil merekonstruksi atau membalikkan string sandi sekalipun binary atau algoritmanya di-reverse engineer.
    - Envelope versioning: `$an1$` (Classic Sandi A-N) dan `$ank$` (Hybrid Key-Dependent).
    - Kecepatan raw speed: beroperasi dalam hitungan nanodetik tanpa alokasi heap tambahan.
- **Tri-Layer Password Security Stack (`pakem::core::auth::Hash`)**:
  - **Layer 0**: Hybrid Sandi A-N Transformation (`$ank$`).
  - **Layer 1**: HMAC-SHA256 Secret Pepper dengan `APP_KEY` (mengatasi batasan 72-karakter Bcrypt dan rainbow table).
  - **Layer 2**: Bcrypt Slow Memory-Hard Key Derivation Function (Cost: 12).
- **Legacy Auth Migration Adapter (`LegacyAuthAdapter`)**:
  - Mendeteksi dialek hash secara otomatis: Pakem Tri-Layer, Laravel Bcrypt (`$2y$`, `$2a$`, `$2b$`), CodeIgniter 3 (SHA-1), dan MD5 legacy.
  - Metode `Hash::check_with_migration()` mengembalikan `(is_valid, needs_rehash)` untuk melakukan re-hashing transparan ke database saat user sistem lama login tanpa perlu reset password.

### 🎨 Rebranding Bersejarah: Pakem Framework & Canting CLI
- **Transformasi Identitas Resmi (`pakem-rs`)**:
  - Transisi penuh dari nama rintisan *Lumina* menjadi **Pakem Framework** (`pakem` di crates.io).
  - Mengusung filosofi *Convention over Configuration* ("Pakem") yang memadukan keindahan karya batik Pekalongan dan kecepatan murni Rust:  
    > *"Look like Laravel, Run at Rust Speed. Menenun mahakarya perangkat lunak modern dengan ketelitian canting dan kekuatan pakem berkecepatan Rust."*
  - Peluncuran domain resmi: **[https://pakem.my.id](https://pakem.my.id)**.
  - Penyelarasan ekosistem organisasi GitHub **[pakem-rs](https://github.com/pakem-rs)**:
    - `pakem-rs/framework`: Monorepo core framework (`pakem`, `canting`, `pakem_macros`, `pakem-live`).
    - `pakem-rs/pakem`: Starter Application Skeleton resmi (batteries-included).
    - `pakem-rs/docs`: Portal dokumentasi interaktif VitePress ber-domain kustom `pakem.my.id`.
    - `pakem-rs/.github`: Profil organisasi GitHub publik dengan branding visual modern.
- **Rilis & Publikasi Crate Resmi di Crates.io**:
  - `pakem v1.0.1`: Crate core framework utama dengan unified `Request` bundle, zero-ampersand routing, Blade engine, dan multi-database connection pooling.
  - `pakem-framework v1.0.0`: Crate companion / alias re-export.
  - `canting v1.0.0`: Official Artisan-like CLI Toolchain binary (`cargo install canting`).
  - `pakem_macros v1.0.1`: Procedural macro derivation `#[derive(PakemModel)]` dan `#[pakem_form]` yang langsung terhubung ke namespace `::pakem::database::model::Model` (dengan backward-compatible alias `LuminaModel`).
- **Pembaruan Canting CLI Scaffolding & Reverse Engineering**:
  - **Fitur Baru `canting clone:db` (Database Reverse Engineering)**:
    - Menganalisis skema fisik database aktif (SQLite, PostgreSQL, MySQL/MariaDB).
    - Menghasilkan Model Rust lengkap dengan derive `#[derive(PakemModel)]`, kolom bertipe kuat, dan penanganan `Option<T>`.
    - **Smart Relation Inference**: Otomatis mendeteksi relasi Foreign Key menjadi `has_many!`, `belongs_to!`, serta tabel pivot junction menjadi `belongs_to_many!`.
    - Otomatis membangkitkan file migrasi SQLx, model factories, dan RESTful API CRUD controllers.
    - Opsi `--dry-run` untuk pratinjau kode tanpa menulis ke disk.
  - Perintah `canting new <nama>` otomatis mengkloning starter kit `pakem-rs/pakem` atau membuat skeleton offline mandiri yang siap produksi.
  - Terminal REPL Interaktif `canting tinker` dengan prompt `pakem >` dan persistent command history `.pakem_tinker_history`.
  - Generator controller, model, migrasi, dan authentication kini menggunakan namespace `use pakem::prelude::*;`, `PakemResult`, dan `PakemModel`.
- **Desain Logo & Visual Branding Baru**:
  - Pembuatan logo monogram "P" berpadu dengan motif Canting tembaga Pekalongan (cucuk malam cair bergradasi Rust Orange, Batik Crimson, Amber Gold, dan Deep Indigo).
  - Distribusi logo SVG vektor dan PNG resolusi tinggi pada `docs_portal/src/public/`, `resources/images/`, dan `storage/app/public/assets/`.
- **Standarisasi Pedoman Developer & AI Agent (`AGENTS.md`)**:
  - Sinkronisasi aturan baku arsitektur: Unified `Request` parameter tunggal di controller, return type `PakemResult` / `impl IntoResponse`, larangan raw Axum extractors pada application layer, dan macro derivation `PakemModel`.

---

## [1.1.0] - 2026-11-21

### 🤖 AI-First Architecture, Hardware Bridge & Desktop Compilation Engine
- **Universal AI Agent Context Scaffolding (`lumina new` & `skeleton.rs`)**:
  - Auto-generate master AI instructions pada instalasi proyek baru:
    - `AGENTS.md`: Panduan master universal (standar Antigravity, Cline, Windsurf).
    - `.cursorrules`: Instruksi prioritas tinggi untuk Cursor AI Composer.
    - `.github/copilot-instructions.md`: Format resmi workspace prompt untuk GitHub Copilot.
    - `CLAUDE.md`: Standar konvensi kode untuk Anthropic Claude Code CLI.
  - **The Standard CRUD Blueprint**: Resep baku 6 langkah lengkap pembuatan fitur CRUD (Model, Migration, Validator, Controller 7 RESTful actions, Routes, Blade/JSON responses) tanpa halusinasi.
- **CLI AI Context Sync (`lumina make:ai-context` / `lumina ai:init`)**:
  - Sinkronisasi atau update seluruh file instruksi AI pada proyek existing atau hasil `git clone` dengan sekali perintah.
- **Multi-Model AI Skills & Reverse-Engineer Stubs (`lumina make:ai-skill`)**:
  - Generator tool definition universal kompatibel dengan **OpenAI Function Calling**, **Google Gemini Function Declarations**, **Anthropic Claude Tools**, dan **Antigravity/Cursor SKILL.md**.
  - Handler Rust ber-tipe kuat (`src/app/services/ai/`) yang aman dipanggil oleh AI models.
  - **Specialized Reverse-Engineer Skill (`lumina make:ai-skill ReverseEngineer`)**: AI Agent merekayasa balik website/HTML target menjadi komponen Blade Tailwind, komponen reaktif Lumina Live, dan Eloquent models.
- **Lumina Hardware Bridge (`src/core/hardware/` & Client WASM)**:
  - Menghubungkan server web Linux di Cloud ke perangkat keras lokal client:
  - `EscPosBuilder`: Fluent builder struk belanja thermal printer USB/Bluetooth (WebUSB/WebSerial) dengan export Base64.
  - `BarcodeScanEvent`: Parser barcode serial dengan validasi check digit EAN-13.
  - `FingerprintTemplate`: Validasi dan penanganan template sidik jari biometrik via WebHID/WASM.
  - `CameraConfig`: Konfigurasi live camera frame & scanning QR/barcode via WebRTC MediaDevices.
  - `device_bridge_script()`: Pre-bundled client JavaScript (`window.LuminaDevice`) dengan WebSocket dispatcher.
- **Lumina Desktop Compilation Engine (`src/desktop.rs` & `lumina-cli`)**:
  - Mengompilasi aplikasi web Lumina menjadi **Single Standalone Executable Desktop App** (.exe di Windows, Linux binary, macOS .app).
  - Menggunakan engine WebView native sistem tanpa beban Chromium raksasa (< 60MB RAM).
  - CLI commands: `lumina desktop:init`, `lumina desktop:run`, dan `lumina desktop:build --release`.
- **Lumina Native AI Client Facade (`src/core/ai/`)**:
  - Pemanggilan model LLM secara ekspresif ala Laravel: `Ai::gemini()`, `Ai::openai()`, dan `Ai::claude()`.
- **Dokumentasi Resmi VitePress**:
  - Modul 22: *AI-Ready Architecture & Agent Skills*
  - Modul 23: *Lumina Hardware Bridge*
  - Modul 24: *Lumina Desktop Compilation Engine*

---

## [1.0.0] - 2026-11-19

### 👑 Enterprise Masterpiece (LTS Release)
- **Lumina Tinker — Interactive CLI REPL Shell (`src/core/tinker/`)**:
  - Perintah baru di Artisan CLI: `lumina tinker`.
  - Terminal REPL interaktif berbasis `rustyline` dengan persistent command history (`.lumina_tinker_history`).
  - Dynamic Model & Query Evaluator: `Model::all()`, `Model::find(id)`, `Model::count()`, `DB::table(...)`.
  - Eksekusi langsung query Raw SQL dengan kalkulasi waktu eksekusi presisi (*stopwatch timer*).
  - Evaluasi langsung utility & security facades: `Hash::make()`, `Hash::check()`, `AutoSlug::slugify()`, `Uuid::new()`.
  - Framework Introspection: perintah `routes`, `tables` / `models`, `env` (dengan perlindungan masking pada password dan secrets), `clear`, dan `help`.
  - Visualisasi terminal elegan: Tabel ANSI box-drawing (`┌─┬─┐`) dengan auto-alignment lebar kolom dinamis.
- **Dynamic WASM Plugin Registry & Zero-Downtime Hot-Reloading (`src/core/sandbox/`)**:
  - Pemuatan ulang plugin WebAssembly otomatis di memori (*background file watcher*) tanpa restart server host.
  - Swap instance atomic aman konkurensi (`Arc<RwLock<...>>`) tanpa request terputus (*zero-downtime*).
  - Lifecycle Hooks Pipeline: `PluginHook::OnRequest` (`lumina_on_request`), `PluginHook::BeforeSave` (`lumina_before_save`), `PluginHook::AfterResponse` (`lumina_after_response`).
  - Isolasi Memori & Trap Fault-Tolerance mutlak berstandar militer (error pada plugin tidak merusak stabilitas server).
  - Dashboard Metrik Performa Plugin (`lumina plugin:metrics`) dan reload manual (`lumina plugin:reload`).
- **Suite Pengujian Baru**:
  - `tests/tinker_test.rs`: 2 test suite komprehensif untuk evaluasi model, query builder, raw sql, facades, dan formatter.
  - `tests/wasm_hot_reload_test.rs`: 3 test suite komprehensif untuk zero-downtime hot-reloading, lifecycle hooks, dan trap isolation.
  - Total pengujian otomatis lulus mencapai **92 passed (100% success)**.
- **Dokumentasi Resmi**:
  - Modul 20: *Lumina Tinker (Interactive CLI REPL Shell)* di `docs/documentations/20_lumina_tinker.md`.
  - Modul 21: *Dynamic WASM Plugin Registry & Zero-Downtime Hot-Reloading* di `docs/documentations/21_wasm_plugins_hot_reload.md`.
  - Pembaruan seluruh indeks modul resmi dan navigasi sidebar VitePress portal.

---

## [0.9.0] - 2026-11-18

### 🚀 Ditambahkan & Ditingkatkan (Added & Improved)
- **Advanced Eloquent ORM & Model Lifecycle Observers (`src/database/observer.rs`)**:
  - Trait `ModelLifecycle` dengan hook asinkron: `saving`, `saved`, `creating`, `created`, `updating`, `updated`, `deleting`, dan `deleted`.
  - Trait `Observer<T>` untuk pemisahan logika lifecycle ke dedicated observer classes ala Laravel.
  - `AutoSlug`: Otomasi pembuatan slug URL SEO-friendly yang bersih dan unik dengan auto-collision resolver (`-1`, `-2`, dst.).
  - `AutoHash`: Otomasi hashing password Bcrypt idempotent (mencegah double-hash kata sandi).
- **Dedicated Database Seeder Class Runner (`src/database/seeder.rs`)**:
  - Trait `Seeder` untuk pembuatan kelas seeder Rust murni independen.
  - Helper `call_seeder::<S>(pool)` untuk chaining hierarki seeder di dalam `DatabaseSeeder`.
  - `SeederRegistry` untuk pemetaan dinamis dan eksekusi seeder berdasarkan nama class via CLI.
  - Perintah Artisan CLI baru: `lumina make:seeder <Name>` dan `lumina db:seed --class <Name>`.
- **Declarative Enterprise Audit Trail Logging (`src/database/audit.rs`)**:
  - Struct `AuditLog` dengan snapshot JSON `old_values` dan `new_values`.
  - Fluent builder `Audit::record(pool).on(table, id).action(...).diff(old, new).save()` untuk pelacakan mutasi kepatuhan SOC 2 & ISO 27001.
  - Method `Audit::history()` untuk membaca riwayat audit per entitas dan `Audit::latest()` untuk feed audit global.
  - Skema database auto-migration via `Audit::ensure_table(pool)`.
- **Advanced Eloquent Query Builder (`src/database/orm.rs`)**:
  - `.chunk(size, callback)`: streaming data ramah RAM untuk memproses jutaan baris data secara bertahap tanpa OOM.
  - `.update_or_create(values)`: pencarian dan update otomatis atau insert record baru.
  - Implementasi `primary_key(&self) -> i64` otomatis pada derive `LuminaModel`.
- **Suite Pengujian Baru**:
  - `tests/advanced_eloquent_test.rs`: 5 test suite komprehensif untuk lifecycle observers, auto slug, seeder class runner, audit trail, dan query builder chunk / update_or_create.
  - Total pengujian otomatis lulus meningkat menjadi 87 passed (100% success).
- **Dokumentasi Resmi**:
  - Modul 19: *Advanced Eloquent, Model Observers & Seeding* di `docs/documentations/19_advanced_eloquent_model_observers_dan_seeding.md` dan integrasi VitePress portal.

---

## [0.8.0] - 2026-11-18

### 🚀 Ditambahkan & Ditingkatkan (Added & Improved)
- **API-First Suite & Automated OpenAPI v3 Specification (`src/core/openapi/`)**:
  - Dukungan OpenAPI v3.0.3 lengkap dengan serialisasi JSON rapi dan YAML serializer.
  - Fluent Route Decorators pada Lumina `Router`: `.summary()`, `.description()`, `.tag()`, `.tags()`, `.deprecated()`, dan `.operation_id()`.
  - Normalisasi otomatis path parameter Axum (`:id` dan `*slug` dikonversi ke format standar `{id}` dengan inferensi skema tipe data).
  - Pewarisan metadata dan prefix otomatis pada route group (`router.group`, `router.nest`, `router.merge`).
  - Generator koleksi Postman v2.1 instan (`spec.to_postman_collection()`).
- **Built-in Interactive Swagger UI v5**:
  - Router method `.swagger_ui(mount_path, title, version)`.
  - Melayani UI interaktif modern di `GET /docs` dan `GET /docs/swagger`.
  - Melayani endpoint spesifikasi mentah di `GET /docs/openapi.json`.
- **Artisan CLI Toolchain**:
  - `lumina route:openapi`: Pindai route proyek dan ekspor spesifikasi ke `openapi.json` atau `openapi.yaml`.
  - `lumina export:postman`: Ekspor koleksi Postman v2.1 siap pakai untuk integrasi frontend/QA.
- **Fluent HTTP Testing Assertion Kit (`lumina::testing::*`)**:
  - Harness pengujian in-memory `TestApp` terisolasi dengan SQLite memory, Tokio, dan Tower `oneshot` tanpa port collision jaringan TCP.
  - Fluent request builder: `app.req()`, `app.get_req()`, `app.post_req()`, `app.put_req()`, `app.patch_req()`, `app.delete_req()`.
  - Request decorators: `.with_header()`, `.with_token()`, `.with_json()`, `.with_form()`, `.acting_as()`.
  - 20+ Assertion methods fluen ala Laravel:
    - Status: `assert_ok()`, `assert_created()`, `assert_status()`, `assert_unprocessable()`, `assert_unauthorized()`, `assert_forbidden()`, `assert_not_found()`, dll.
    - JSON Dot-Notation: `assert_json_path()`, `assert_json_has()`, `assert_json_missing()`, `assert_json_count()`.
    - Konten & Redireksi: `assert_see()`, `assert_dont_see()`, `assert_header()`, `assert_redirect()`.
  - Database Testing Assertions: `app.assert_database_has()`, `app.assert_database_missing()`, `app.assert_database_count()`.
- **Suite Pengujian Baru**:
  - `tests/openapi_test.rs`: 2 test suite komprehensif untuk OpenAPI spec & Swagger UI.
  - `tests/fluent_testing_kit_test.rs`: 2 test suite komprehensif untuk assertion status, json path, dan database assertions.
  - Total pengujian otomatis lulus meningkat menjadi 82 passed (100% success).
- **Dokumentasi Resmi**:
  - Modul 18: *API-First Suite, Swagger UI & Fluent Testing Kit* di `docs/documentations/18_api_first_openapi_swagger_dan_testing_kit.md` dan integrasi portal VitePress.

---

## [0.7.0] - 2026-11-17

### 🚀 Ditambahkan & Ditingkatkan (Added & Improved)
- **Universal Storage Facade (`Storage`) & Pure-Rust S3 Driver**:
  - Abstraksi multi-disk terpadu via trait `StorageDriver` yang mendukung disk `local`, `public`, dan `s3`.
  - Driver S3 mandiri performa tinggi berbasis REST API dengan implementasi penuh **AWS Signature Version 4 (SigV4)** murni (`hmac` + `sha2` + `hex`).
  - Kompatibel penuh dengan **AWS S3, Cloudflare R2, MinIO, dan RustFS** (mendukung virtual-host addressing dan path-style endpoint).
  - Generator **Presigned Temporary URL** berbatas waktu (*TTL*) instan untuk pengunduhan aman berkas privat.
  - Proteksi anti-*Directory Traversal Attack* (`../`) bawaan pada driver filesystem lokal (`LocalStorage`).
  - Global Facade `Storage::put_file()`, `Storage::get_file()`, `Storage::disk_named("s3")`, serta helper `req.storage().disk("s3")`.
- **Distributed Redis Cache Suite**:
  - Trait multi-driver `CacheDriver` yang mendukung `moka` (in-memory) dan `redis` (terdistribusi antar-pod).
  - Helper `Cache::remember("key", ttl, || async { ... })` dengan serialisasi JSON otomatis via `serde_json`.
  - Inisialisasi otomatis dari environment variable `CACHE_DRIVER=redis` dan `REDIS_URL`.
- **High-Speed Redis Queue Driver**:
  - Antrean tugas asinkron berbasis Redis Lists (`RPUSH` & `LPOP`) dengan persistensi data dan latensi pemrosesan sub-milidetik.
  - Dukungan multi-pod queue worker daemon (`lumina queue:work`).
- **Lumina Echo Redis Pub/Sub WebSocket Broadcaster**:
  - Adapter Redis Pub/Sub untuk clustering WebSocket multi-server di lingkungan Kubernetes atau Docker Swarm.
  - Event broadcast yang dikirim dari satu instance/pod otomatis diteruskan dan diterima oleh client browser di seluruh pod lainnya.
- **Suite Pengujian Live RustFS**:
  - Validasi integrasi live langsung terhadap server Object Storage Rust (`rustfs.exe`) pada port 9000 (`tests/rustfs_live_test.rs`).
- **Modul Dokumentasi Baru**:
  - Modul 17: *Universal Storage & Redis Multi-Driver Suite* di `docs/documentations/17_universal_storage_dan_redis_suite.md` dan integrasi VitePress portal.

---

## [0.6.1] - 2026-11-06

### 🚀 Ditambahkan & Ditingkatkan (Added & Improved)
- **Universal Smart MSSQL Connection Parser**:
  - Auto-normalisasi berbagai varian format string koneksi Microsoft SQL Server secara transparan:
    - Format URL standar (`sqlserver://user:pass@host:port/database` atau `mssql://...`).
    - Format Named Instance Enterprise (`sqlserver://user:pass@host/INSTANCE?database=...`).
    - Format JDBC langsung (`jdbc:sqlserver://host\instance;user=...;password=...;database=...`).
    - Format ADO connection string (`Server=host,port;Database=...;User Id=...;Password=...`).
  - Penanganan cerdas escaping tanda backslash ganda (`\\`) pada file konfigurasi `.env` untuk named instance (misal `192.168.10.29\\SQL2012`).
- **Pre-Warmed Connection Pool Optimization**:
  - Konfigurasi `min_idle(Some(2))` pada Tiberius/bb8 pool untuk mengeliminasi latensi *cold-start* TCP & TDS handshake.
  - Penyesuaian batas `connection_timeout` adaptif 10 detik dan `max_size(15)`.
- **Pengujian Komprehensif Driver MSSQL**:
  - Test suite unit terisolasi `tests/mssql_parser_test.rs` yang memvalidasi 6 varian format koneksi MSSQL.
- **Modernisasi Dokumentasi Model & Scaffolding**:
  - Pembaruan dokumen `04_model_dan_eloquent_orm.md` menyelaraskan seluruh contoh CRUD dan Relasi ke gaya Unified `Request` bundle.
  - Panduan performa lingkungan produksi enterprise (SQL Browser UDP 1434 overhead, optimasi Bcrypt release mode, dan indexing).

---

## [0.6.0] - 2026-11-03

### 🚀 Ditambahkan (Added)
- **Zero-Ampersand Fluent ACID Transactions**:
  - Fasade transaksi `DB::transaction(|tx| async move { ... })` dengan auto-commit saat sukses dan auto-rollback saat terjadi error atau panic.
  - Akses database terikat transaksi via `tx.db()` dan helper `req.tx()`.
- **Smart Declarative Soft Deletes**:
  - Makro derive `#[derive(LuminaModel)]` dengan atribut `#[soft_deletes]` untuk otomasi pengelolaan `deleted_at`.
  - Filter query builder otomatis: `.without_trashed()` (default), `.with_trashed()`, `.only_trashed()`, serta method `.restore()` dan `.force_delete()`.
- **Integrasi Transaksional Aurora Starter Kit**:
  - `AuthController` memanfaatkan transaksi ACID pada alur registrasi pengguna dan audit log.

---

## [0.5.1] - 2026-11-01

### 🚀 Ditambahkan (Added)
- **Enterprise Microsoft SQL Server (MSSQL / Tiberius) Support**:
  - Koneksi TDS native melalui Tiberius dan bb8 connection pool.
  - Auto-translation dialek SQL standar ke sintaks T-SQL (`TOP n`, `@P1`, `@P2`, `ROW_NUMBER() OVER (...)`).
  - Dukungan penuh QueryBuilder dan Model untuk MSSQL (`get`, `first`, `count`, `paginate`).
- **Audit Kompatibilitas Aurora Starter Kit**:
  - Penyesuaian seluruh alur autentikasi dan model Aurora agar sepenuhnya kompatibel dengan database MSSQL.

---

## [0.5.0] - 2026-10-31

### 🚀 Ditambahkan (Added)
- **Lumina Aurora Starter Kit**:
  - Paket lengkap autentikasi modern berbasis Blade UI: Login, Register, Forgot Password, Reset Password, Dasbor Profil, dan Navigasi Responsif.
- **Enterprise Security Hardening**:
  - Token Blacklist instan dengan auto-eviction berbasis cache Moka.
  - HMAC-SHA256 signature verification dengan constant-time comparison anti-timing attacks.
  - Middleware security headers bawaan (CSP, HSTS, X-Content-Type-Options, Referrer-Policy).
- **Portal Dokumentasi Interaktif & Benchmarking**:
  - Portal dokumentasi modern dengan pencarian instan dan grafik perbandingan performa engine.

---

## [0.4.1] - 2026-10-29

### 🚀 Ditambahkan & Ditingkatkan (Added & Improved)
- **Ekstraksi Crate Mandiri `lumina-live`**:
  - Memisahkan runtime reaktif Lumina Live ke crate terpisah (`lumina-live`) dan repositori mandiri (`https://github.com/lumina-java/lumina-live`) agar inti framework tetap ramping dan modular.
  - Menambahkan trait ekstensi `LiveApplicationExt` (`with_live()`, `with_live_component()`).
- **Arsitektur Modular Extensibility pada Inti Framework**:
  - `Application::with_raw_router(router)`: Mendukung penggabungan sub-router Axum dari ekstensi/plugin modular pihak ketiga.
  - `blade::register_global_directive(name, handler)`: Registrasi direktif kustom Blade Engine secara dinamis tanpa mengotori inti engine.
- **Validasi Integrasi End-to-End**:
  - Uji coba aplikasi Todo List reaktif (`apptodolist`) membuktikan interaksi WebSocket & HTTP micro-RPC tanpa ketergantungan frontend eksternal.

---

## [0.4.0] - 2026-10-28

### 🚀 Ditambahkan (Added)
- **Lumina Live — Server-Driven Reactive UI Suite**:
  - Trait `LiveComponent` di Rust dengan lifecycle `mount()`, `view()`, `call_action()`, dan `render_html()`.
  - **Tri-Dialect Runtime Engine**: Pemrosesan simultan 22 direktif interaksi dalam 3 dialek bahasa:
    - 🇮🇩 Dialek Indonesia (`kilat:*`): `kilat:klik`, `kilat:kirim`, `kilat:model`, `kilat:tunggu`, `kilat:target`, `kilat:yakin`, `kilat:pantau`, `kilat:navigasi`, dsb.
    - 🌐 Dialek Universal (`live:*`): `live:click`, `live:submit`, `live:model`, `live:loading`, `live:confirm`, `live:poll`, dsb.
    - 🅰️ Dialek Laravel Legacy (`wire:*`): `wire:click`, `wire:submit`, `wire:model`, `wire:loading`, `wire:confirm`, `wire:poll`, dsb.
  - **Cryptographic Tamper-Proof Snapshot**: Pengamanan state komponen menggunakan signature HMAC-SHA256 (`APP_KEY`) dengan *constant-time comparison* (`subtle::ConstantTimeEq`) anti manipulasi browser DevTools.
  - **Embedded Micro-Runtime (`lumina-live.js`)**: Script vanilla JS mandiri (~6.5 KB) tanpa dependensi eksternal, disajikan langsung dari biner via route `GET /_lumina/live/live.js` dengan HTTP cache headers.
  - **Idiomorph DOM Morpher**: Algoritma diff DOM cerdas yang mempertahankan fokus input, posisi kursor pengetikan, dan scroll bar pengguna saat HTML diperbarui secara reaktif.
  - **Transport Endpoint**: Route HTTP Micro-RPC stateless `POST /_lumina/live/call` untuk eksekusi aksi dan re-rendering berlatensi sub-milidetik.
  - **Integrasi Blade Engine**: Direktif `@kilatScripts`, `@luminaLive`, `@livewireScripts`, serta render tag `@kilat('name')` dan `@live('name')`.
  - **CLI Scaffolding**: Perintah `lumina make:live <Name>` untuk membangkitkan komponen Rust dan template Blade reaktif dalam 1 detik.
  - **Showcase Demo**: Halaman `/live-demo` dengan komponen reaktif `Counter` yang memamerkan interaksi dua arah dan tombol aksi instan.

---

## [0.3.2] - 2026-10-27

### 🚀 Ditambahkan (Added)
- **Pilar 1: Testing DX & CLI View Generator**:
  - Cargo features default disederhanakan menjadi `default = ["postgres", "sqlite"]`, sehingga pengujian aplikasi pengguna berjalan instan tanpa wajib menginstal dependensi database ganda.
  - Perintah CLI baru `lumina make:view <nama>` (e.g. `lumina make:view products.index` atau `auth.profile`) yang otomatis membuat direktori hirarkis dan template `.blade.rs` standar dengan layout `@extends('layouts.app')`.
- **Pilar 2: Blade Real-World Form DX & Helpers**:
  - Direktif validasi form `@error('field') ... @enderror` yang otomatis menyuntikkan variabel lokal `$message`.
  - Helper fungsi Blade `old('field', 'default')` untuk mempertahankan input form saat validasi gagal (*old input repopulation*).
  - Helper fungsi URL: `asset('path')`, `url('path')`, dan `route('name')`.
  - Pemeriksaan error kondisional di Blade: `@if(error('field'))`, `@if(hasError('field'))`, dan `@if(anyErrors)`.
- **Pilar 3: Model Soft-Deletes & Entity Lifecycle**:
  - Penambahan method instance fluen pada seluruh model yang me-derive `LuminaModel`: `.soft_delete(db)`, `.restore(db)`, dan `.force_delete(db)`.
  - Static model helpers: `<Model>::restore_by_id(db, id)` dan `<Model>::force_delete_by_id(db, id)`.
  - Penambahan method `.soft_delete()` pada `QueryBuilder` di samping `.restore()`, `.with_trashed()`, dan `.only_trashed()`.
- **Pilar 4: Lumina Background Queue Suite**:
  - Trait `Job` dan `Dispatchable` untuk eksekusi tugas di latar belakang (background queue).
  - Dispatching fluen dari controller: `SendWelcomeEmail { email }.dispatch(&req).await?` atau `req.dispatch(name, payload)`.
  - `QueueManager::new_with_pool` dengan auto-translation placeholder SQL (`$1` PostgreSQL vs `?` MySQL/SQLite) saat menyimpan antrean ke tabel `jobs`.
  - CLI Generator `lumina make:job <Name>` untuk membangkitkan kelas job terstruktur di `src/app/jobs/` dan meregistrasikannya secara otomatis.
  - CLI Worker Daemon `lumina queue:work` yang memantau antrean database dan mengeksekusi tugas secara terus-menerus (*persistent queue daemon*).

---

## [0.3.1] - 2026-10-26

### 🚀 Ditambahkan (Added)
- **Native Transactional Migration & Seeder CLI Engine**:
  - `lumina migrate`: Runner migrasi SQL nyata multi-database (PostgreSQL, MySQL, SQLite) transaksional dengan batch tracking di tabel `_lumina_migrations`.
  - `lumina migrate:rollback`: Membatalkan batch migrasi terakhir secara transaksional dengan mengeksekusi berkas `*.down.sql` dan membersihkan entri dari database.
  - `lumina migrate:status`: Menampilkan tabel ringkasan status setiap berkas migrasi (`Ran` vs `Pending`, batch, dan tanggal eksekusi).
  - `lumina db:seed`: Eksekusi berkas seeder `database/seeders/*.sql` secara terurut dan transaksional.
  - Resolusi otomatis string koneksi database dari berkas `.env` (`DATABASE_URL` atau variabel granular `DB_CONNECTION`, `DB_HOST`, `DB_PORT`, `DB_DATABASE`, `DB_USERNAME`, `DB_PASSWORD`).
- **One-Command CLI & Project Upgrader (`lumina upgrade` / `lumina update`)**:
  - Perintah baru untuk meng-upgrade binary CLI secara mandiri langsung dari repositori resmi GitHub (`lumina upgrade`).
  - Mendeteksi dan menyinkronkan dependensi `lumina-framework` di `Cargo.toml` proyek aktif secara otomatis.
  - Opsi fleksibel: `--cli-only`, `--project-only`, dan `--local <path>`.
- **Ergonomi Middleware Router Tingkat Lanjut**:
  - `Router::guard(async_fn)` dan `Router::middleware_fn(async_fn)`: Menghubungkan fungsi middleware asinkron secara langsung tanpa kewajiban membungkus `axum::middleware::from_fn(...)`.
  - Re-export `from_fn`, `from_fn_with_state`, dan `Next` langsung di `lumina::prelude::*`.
- **Financial Types, UUID & Native Pool Access**:
  - Re-export `uuid::Uuid`, `rust_decimal::Decimal`, dan makro `dec!` langsung di `lumina::prelude::*`.
  - Dukungan decoding native `Uuid` dan `Decimal` di SQLx pada entitas `LuminaModel`.
  - Akses direct native pool: `req.pg_pool()`, `req.sqlite_pool()`, dan `req.mysql_pool()` untuk kebutuhan query spesifik vendor seperti row locks (`SELECT ... FOR UPDATE`) atau PostgreSQL `LISTEN/NOTIFY`.
- **Two-Layer Security Suite**:
  - `TokenBlacklist`: Engine pembatalan (revocation) token JWT instan berbasis Moka cache dengan auto-eviction TTL 7 hari untuk mengamankan alur logout REST API (`req.revoke_token().await`).
  - Native HMAC-SHA256 signature verification (`verify_hmac_sha256`) dengan perbandingan waktu konstan (*constant-time comparison*) menggunakan trait `subtle::ConstantTimeEq` anti timing-attacks.
  - Perlindungan anti replay attack dan toleransi clock-drift maksimal 300 detik pada middleware `verify_api_signature`.

---

## [0.3.0] - 2026-10-25

### 🚀 Ditambahkan (Added)
- **High-Speed Model Factory & Faker Engine**:
  - Trait `Factory<M>` dan struct `FactoryBuilder` dengan chaining fluen ala Laravel: `.count(n)`, `.state(|m| ...)`, `.make()`, `.make_one()`, dan `.create(db).await`.
  - Generator `Faker` bawaan berkecepatan tinggi tanpa dependensi eksternal (*zero external crates*), dioptimalkan untuk data realistis Indonesia (nama pria/wanita, telepon 08xx, alamat jalan, kota, perusahaan, rupiah, kalimat lorem, email unik).
  - Generator CLI: `lumina make:factory <Name>` yang menghasilkan scaffold factory lengkap dan mendaftarkannya otomatis ke `database/factories/mod.rs`.
- **Lumina Shield Security Audit (`lumina audit`)**:
  - Pemindai otomatis postur keamanan dan hardening konfigurasi aplikasi.
  - Memverifikasi entropi kriptografi `APP_KEY` dan `JWT_SECRET` (>= 32 karakter).
  - Mendeteksi bahaya `APP_DEBUG=true` di lingkungan produksi.
  - Memindai seluruh template Blade untuk memastikan keberadaan proteksi `@csrf` pada seluruh formulir POST.
  - Menghasilkan visual security scoreboard dengan skor (0–100), peringkat mutu (*Grade A+*), dan rekomendasi langkah perbaikan konkret (*Actionable Fixes*).

---

## [0.2.1] - 2026-10-25

### 🚀 Ditambahkan (Added)
- **Sintaks Render View Bebas Ampersand (`&`)**: `ViewBuilder::render` kini mengimplementasikan `std::borrow::Borrow<Request>`, memungkinkan penulisan `View::make("...").with("kunci", nilai).render(req).await` tanpa tanda ampersand (`&`) yang menyulitkan pengetikan dan autocompletion.
- **Pedoman Aturan Kode (`AGENTS.md`)**: Panduan baku kode *Laravel-like elegance* untuk seluruh Controller, Model, View, Service, dan Repository.

### 🔄 Diubah (Changed)
- **Pembaruan Dokumentasi Modular**: Seluruh tutorial controller dan view di `docs/documentations/` diselaraskan ke sintaks fluen terbaru.

---

## [0.2.0] - 2026-10-25

### 🚀 Ditambahkan (Added)
- **Pure Native Blade Engine**: Implementasi penuh engine Blade native Rust independen tanpa ketergantungan runtime Tera. Mendukung layout inheritance (`@extends`, `@section`, `@yield`), perulangan `@foreach` & `$loop`, attribute helpers (`@checked`, `@disabled`, `@selected`), serta custom filter pipelines (`{{ $val | rupiah | uppercase }}`).
- **WebAssembly Native Hybrid Plugin Engine**: Dukungan eksekusi plugin pihak ketiga terisolasi dalam sandbox WASM (`wasmi 2.0`). Termasuk proteksi memory trap, zero-leak ABI memory bridge (`alloc`, `dealloc`, `transform`), serta direktif template `@wasm`.
- **Indonesian Script (.is) Backend Interpreter**: AST interpreter bahasa alami Indonesia (`fungsi`, `jika`, `selama`, `rupiah`, `panjang`, `potong`) yang dieksekusi langsung oleh backend Lumina di Controller (`req.state.script(...)`) dan View (`@eval_is`).
- **CLI Database Generator Flag**: Perintah `lumina new <name> --db sqlite|postgres|mysql|all` untuk mengonfigurasikan dependensi `Cargo.toml` dan template `.env` secara otomatis sesuai database yang dipilih.
- **CLI Plugin Tooling**: Perintah `lumina plugin:new <name>`, `lumina plugin:build <name>`, dan `lumina plugin:list` untuk kemudahan manajemen dan kompilasi plugin WebAssembly target `wasm32-wasip1`.
- **Lumina Telescope Sandbox Metrics**: Tab metrik pemantauan eksekusi sandbox (WASM & Indonesian Script) di dasbor `/lumina/telescope` untuk memantau durasi eksekusi dan isolasi memori secara real-time.
- **Dokumentasi Modular 12 Episode**: Struktur dokumentasi resmi baru di `docs/documentations/` dari Episode 01 (Persyaratan Sistem & Instalasi) hingga Episode 12 (Deployment & DevOps).
- **Aturan Agent & Kode (`AGENTS.md`)**: Pedoman arsitektur dan penulisan kode "Look Like Laravel, Run at Rust Speed" untuk seluruh Controller, Model, View, Service, dan Repository.

### 🔄 Diubah (Changed)
- **Standardisasi Controller Ergonomis**: Seluruh controller distandardisasi menggunakan Unified `Request` Bundle (`req: Request`), `impl IntoResponse` untuk View rendering via `View::make(...)`, dan `LuminaResult` untuk response API JSON.
- **Pembersihan Root & Isolasi Riwayat**: Seluruh riwayat pengujian, tutorial lawas, dan draf catatan kerja dipindahkan ke `docs/history_pekerjaan/` dan disembunyikan dari git via `.gitignore`.

---

## [0.1.0] - 2026-10-18

### 🚀 Rilis Perdana (Initial Release)
- **Core HTTP Engine**: Arsitektur MVC berbasis Tokio dan Axum berkecepatan tinggi dengan konsumsi memori minimal.
- **Human ORM & Macro**: `#[derive(LuminaModel)]` dengan fungsi CRUD otomatis, pagination (`LengthAwarePaginator`), eager loading, query builder fluen, dan soft deletes.
- **Universal Multi-Database Layer**: Dukungan universal untuk PostgreSQL, MySQL, dan SQLite via SQLx dengan auto-migration runner.
- **Smart CLI Toolchain (`lumina`)**: Pembuatan project (`lumina new`), controller (`make:controller`), model (`make:model`), migrasi (`make:migration`), seeder (`db:seed`), dan scaffolding CRUD instan (`make:crud`).
- **Dual Auth Suite**: Autentikasi berbasis Session Web dan JWT API Bearer Token instan (`make:auth`).
- **Real-time Broadcaster (Lumina Echo)**: WebSocket broadcaster dengan otorisasi channel Public, Private, dan Presence.
- **Queue & Scheduler**: Eksekusi antrean tugas asinkron dengan persistensi database serta cron task scheduler.
- **High-Speed Cache & Mailer**: In-memory cache Moka dengan TTL/tagging dan fluent Mailer (SMTP & Log driver).
- **File Storage**: Penanganan upload berkas multipart dan manipulasi gambar otomatis (resize, thumbnail, grayscale).
- **Telescope & Health Checks**: Dasbor pemantauan `/lumina/telescope` dan health check endpoint `/up`.
