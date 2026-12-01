# 📊 Benchmark Resmi Pakem Framework (Spec `the-benchmarker/web-frameworks`)

Benchmark ini mengikuti spesifikasi standar [`the-benchmarker/web-frameworks`](https://github.com/the-benchmarker/web-frameworks) pada port `3000`:
- `GET /` ➔ `200 OK` (empty body)
- `GET /user/{id}` ➔ `200 OK` (mengembalikan `{id}`)
- `POST /user` ➔ `200 OK` (empty body)

---

## Hasil Pengukuran Jujur (Lokal, `--release`, `c=64`, `5s/endpoint`, `err=0`)

| Framework / Mode | `GET /` (RPS) | `GET /user/42` (RPS) | `POST /user` (RPS) | p50 Latency | p99 Latency |
| :--- | ---: | ---: | ---: | :---: | :---: |
| **Axum 0.8 (Raw)** | **115,157.8** | **105,237.2** | **108,919.1** | 0.53–0.58 ms | 1.03–1.21 ms |
| **Pakem 1.2.0 (Minimal / `.without_default_middleware()`)** | **107,015.4** *(92.9%)* | **103,960.3** *(98.8%)* | **104,663.0** *(96.1%)* | 0.57–0.59 ms | 1.11–1.14 ms |
| **Pakem 1.2.0 (Full-Stack Default)** | 10,358.9 | 12,326.8 | 12,131.3 | 5.08–5.48 ms | 10.14–17.05 ms |

> **Catatan Kejujuran:**
> - **Apples-to-Apples (`Minimal`)**: Dengan `.without_default_middleware()`, **Pakem 1.2.0** mencapai **103.9k–107.0k RPS** (`92.9%–98.8%` dari Axum 0.8 polos) dengan p99 latency `1.11–1.14 ms`.
> - **Full-Stack Default**: Dalam mode *batteries-included* (Session SQLite, CSRF, rate limiter, compression, security headers), throughput berada di **10.3k–12.3k RPS** karena setiap request melewati seluruh lapisan middleware keamanan & sesi secara otomatis.
> - **CI Benchmark Otomatis**: Workflow GitHub Actions tersedia di [`.github/workflows/benchmark.yml`](workflows/benchmark.yml) menggunakan `oha` pada `ubuntu-latest`.

---

## Cara Reproduksi

```bash
# Terminal 1 (Server Pakem Minimal)
cargo run --release --example bench_web_frameworks

# Atau Server Axum 0.8 Polos
cargo run --release --example bench_web_frameworks -- --axum-raw

# Terminal 2 (Load Generator: concurrency 64, durasi 5 detik)
cargo run --release --example bench_web_frameworks_load -- 64 5
```
