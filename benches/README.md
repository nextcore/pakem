# 📊 Pakem Framework — Reproducible Benchmark Suite

Direktori ini menyediakan benchmark **Pakem Framework** dalam dua kategori:
1. **Spec [`the-benchmarker/web-frameworks`](https://github.com/the-benchmarker/web-frameworks)** (`GET /`, `GET /user/{id}`, `POST /user` di port `3000` — terintegrasi juga di [`.github/workflows/benchmark.yml`](../.github/workflows/benchmark.yml) dan [`.github/BENCHMARKS.md`](../.github/BENCHMARKS.md)).
2. **DB-bound & Full-Stack Reference** (`/plaintext`, `/json`, `/db-users`).

---

## 🌐 1. Hasil Spec `the-benchmarker/web-frameworks` (`c=64`, `5s`, `err=0`)

Diukur ulang pada mesin yang sama (`Pakem 1.3.0` setelah tuning middleware hot-path: cached env config, sharded rate-limiter 64-shard, zero-alloc WAF & security headers, non-blocking production logger):

| Framework / Mode | `GET /` (RPS) | `GET /user/42` (RPS) | `POST /user` (RPS) | p50 Latency | p99 Latency |
| :--- | ---: | ---: | ---: | :---: | :---: |
| **Axum 0.8 (Raw)** | **72,127.6** | **67,413.8** | **70,955.3** | 0.85–0.91 ms | 1.67–1.82 ms |
| **Pakem 1.3.0 (Minimal / `.without_default_middleware()`)** | **68,445.8** | **64,799.8** | **72,061.6** | 0.86–0.93 ms | 1.59–2.13 ms |
| **Pakem 1.3.0 (Full-Stack Default)** | **36,394.5** | **35,600.3** | **36,419.6** | 1.71–1.75 ms | 3.37–3.54 ms |

> [!TIP]
> **Peningkatan Full-Stack Default:** Sebelum tuning, Full-Stack Default tercatat di **6,730–6,948 RPS** (p50 `9.01–9.31 ms`, p99 `17.91–19.43 ms`). Setelah optimasi hot-path middleware pada `Pakem 1.3.0`, throughput Full-Stack melonjak **5.1x–5.4x** ke **35,600–36,419 RPS** dengan p99 turun menjadi **3.37–3.54 ms** (semua lapisan keamanan seperti WAF, CSRF, Session, Rate Limiter, Security Headers, i18n, dan Compression tetap aktif).

```bash
cargo run --release --example bench_web_frameworks
cargo run --release --example bench_web_frameworks_load -- 64 5
```

---

## 🛠️ 2. Cara Menjalankan DB-Bound Reference Suite

1. Jalankan server benchmark dalam mode `--release`:
   ```bash
   cargo run --release --example bench_server
   ```
2. Di terminal terpisah, jalankan skrip benchmark (membutuhkan [`oha`](https://github.com/hatoo/oha), `wrk`, atau `cargo run --release --example bench_load`):
   ```powershell
   .\benches\run_bench.ps1
   ```
   Atau langsung dengan `oha`:
   ```bash
   oha -z 15s -c 128 http://127.0.0.1:8080/plaintext
   oha -z 15s -c 128 http://127.0.0.1:8080/json
   oha -z 15s -c 128 http://127.0.0.1:8080/db-users
   ```

---

## 📋 Hasil Benchmark Terukur (Uji Ulang Serentak di Mesin Lokal)

Semua 4 framework diuji ulang secara berurutan pada mesin yang sama menggunakan `examples/bench_load.rs` (`reqwest` HTTP/1.1 keep-alive, `64` koneksi konkuren × `5s` per endpoint, `err=0`):

- **Arsitektur / Core / OS**: `AMD64` · `12 logical cores` · `Microsoft Windows NT 10.0.26300.0`
- **Rustc & Build**: `rustc 1.99.1 (58cf8f9c3 2026-10-13)` · `--release`
- **Pakem Config**: `APP_ENV=production`, `RATE_LIMIT_MAX=10000000` (full middleware stack aktif)

| Framework | `/plaintext` (RPS) | `/json` (RPS) | `/db-users` (RPS) | p50 Latency | p99 Latency |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Axum 0.8 (polos)** | **71,700.9 RPS** | **70,605.7 RPS** | **34,463.9 RPS** | 0.86–1.80 ms | 1.62–3.02 ms |
| **Actix-web 4.20.0** | **67,219.5 RPS** | **66,934.5 RPS** | **30,251.6 RPS** | 0.92–2.06 ms | 1.92–3.23 ms |
| **Pakem 1.3.0 (Minimal / `.without_default_middleware()`)** | **65,176.7 RPS** | **65,463.5 RPS** | **47,760.6 RPS** | 0.95–1.29 ms | 1.74–2.62 ms |
| **Pakem 1.0.5 (Minimal / `.without_default_middleware()`)** | **61,390.5 RPS** | **60,488.2 RPS** | **34,090.1 RPS** | 1.00–1.85 ms | 2.00–2.32 ms |
| **Pakem 1.0.5 (Full Stack Default)** | **5,207.8 RPS** *(Request)* | **7,573.6 RPS** *(Request)* | **7,364.9 RPS** *(ExtractDb)* | 8.20–9.94 ms | 13.90–35.08 ms |

> [!NOTE]
> **Kesimpulan Jujur dari Data:**
> 1. **Apples-to-Apples (`without_default_middleware()`)**: Saat middleware bawaan dimatikan, **Pakem** mencapai **61,390 RPS** (`/plaintext`), **60,488 RPS** (`/json`), dan **34,090 RPS** (`/db-users`, p99 **2.32 ms**) — setara **98.9%** performa Axum 0.8 polos di endpoint DB dan **melampaui Actix-web** (`30,251 RPS`) di `/db-users`.
> 2. **Full Stack Default**: Dalam mode *batteries-included* (Session SQLite, CSRF, rate limiter, i18n, compression, security headers), seluruh lapisan keamanan & sesi aktif secara otomatis pada setiap request.
