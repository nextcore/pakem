# Buku Klaim (`docs/claims.md`)

Seluruh klaim terukur di situs dokumentasi (`pakem-rs/docs`, `pakem.my.id`) dicatat di sini beserta lokasi, bukti, versi, dan status verifikasinya.

**Aturan:** tidak ada angka tanpa bukti. Klaim berstatus `belum terverifikasi` wajib diukur ulang di Benchmark v2 (WP2) atau dihapus/dilunakkan.

**Sumber Kebenaran Dokumentasi:**
- Repo situs: `https://github.com/pakem-rs/docs.git` (`..\docs`, VitePress `^1.1.4`, Vue `^3.5.0`, deploy via `.github/workflows/deploy.yml`).
- Acuan versi ekosistem: [`compat.toml`](../compat.toml) (`pakem 1.13.0`, `pakem-orm 0.8.0`, `pakem-derive 1.6.0`, `pakem-blade 1.5.0`, `canting 1.9.0`, `pakem-live 1.0.6`, `indonesian-script 0.1.2`, MSRV `1.85`, edition `2024`).

| # | Klaim | Lokasi (`pakem-rs/docs`) | Bukti / Catatan | Status |
|---|---|---|---|---|
| 0 | `68,980.1 RPS` (`GET /`), `66,605.9 RPS` (`GET /user/42`), `69,046.8 RPS` (`POST /user`) pada `serve_minimal` (`bench_web_frameworks_load`, `p50/p90/p99`) | `src/16_benchmark_dan_performance_whitepaper.md` | **Pakem `v1.13.0`**, Windows 11 Pro, i5-10400F (12 logical), 15.9 GB RAM, `rustc 1.99.1`, `--release`, `c=64`, `5s/endpoint`, `err=0` (1 kali jalan lokal) | `terverifikasi (Windows lokal)` |
| 0b | Side-by-side port `8080` (`bench_load`): `/plaintext` `63,681.1` vs Axum `65,494.9`; `/json` `64,365.6` vs Axum `66,840.7`; `/db-users` `44,001.3` vs Axum `38,183.9` | `src/16_benchmark_dan_performance_whitepaper.md` | **Pakem `v1.13.0`** vs **Axum 0.8 polos**, mesin & load generator sama (`bench_load.exe 64 5`), `err=0` (1 kali jalan lokal) | `terverifikasi (Windows lokal)` |
| 1 | `118.6k–124.6k RPS` (`Router::serve_minimal()`) dan `10.3k–12.3k RPS` (full-stack default) | `src/16_benchmark_dan_performance_whitepaper.md:10-20` | Uji `examples/bench_web_frameworks.rs`, `c=64`, `5 detik/endpoint`; belum ada spesifikasi mesin & ulangan ≥ 10 | `usang (baseline v1.2.1)` |
| 2 | `61.390 RPS` (`/plaintext`), `34.090 RPS` (`/db-users` SQLite), `7.365 RPS` (full-stack default) | `src/index.md:31,124`, `src/en/index.md:31`, `src/README.md:30,51`, `src/public/llms.txt:34`, `src/stabilitas_dan_keamanan.md:50`, `src/en/stability_and_security.md:50` | Baseline awal `v1.0.5` pada Windows lokal **sebelum beban ORM penuh** — tidak sinkron dengan Modul 16 | `usang (baseline v1.0.5)` |
| 3 | Memori server `< 30 MB RAM`, container `~25–45 MB` | `src/12_deployment_dan_devops.md:3,37` | Belum ada perintah reproduksi atau spesifikasi OS/workload | `belum terverifikasi` |
| 4 | `Sub-30MB Server RAM`, latensi `< 0.5ms`, RAM `~18MB`, zero bundle JS `5MB` | `src/14_pakem_aurora_starter_kit.md:25,30,136` | Belum ada bukti pengukuran pada v1.12+/v1.13 | `belum terverifikasi` |
| 5 | Desktop binary `~10–15MB`, RAM `< 60MB` | `src/24_pakem_desktop_engine.md:11-12` | Belum ada pengukuran rilis lintas OS | `belum terverifikasi` |
| 6 | "Migrasi ... dalam hitungan detik" | `src/25_polyglot_system_cloning.md:4` | Klaim pemasaran tanpa skema acuan | `belum terverifikasi` |
| 7 | Latensi sub-milidetik / mikrodetik | `src/13_pakem_live_server_driven_ui.md:3`, `src/17_universal_storage_dan_redis_suite.md:11,138`, `src/11_observabilitas_dan_telescope.md:39` | Tidak menyebutkan kondisi beban & p50/p99 | `belum terverifikasi` |
