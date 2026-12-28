# ADR 0001: Posisi Produk & Sumber Kebenaran Dokumentasi Pakem

- **Tanggal:** 2026-12-29
- **Status:** Diterima

## Konteks

Hasil orientasi WP0 menemukan dua hal utama:
1. Angka kinerja di situs `pakem.my.id` terbelah antara baseline lama `v1.0.5` (`61.390 RPS` / `7.365 RPS`) di beranda/README/llms.txt dan angka `118.6k–124.6k RPS` di Modul 16 tanpa spesifikasi mesin.
2. Repo `pakem-rs/docs` (`..\docs`) adalah situs VitePress resmi yang di-deploy lewat `.github/workflows/deploy.yml`, sementara `framework/docs/` menyimpan catatan teknis, maturity, dan keputusan arsitektur.

## Keputusan

1. **Sumber Kebenaran Tunggal Situs:** `https://github.com/pakem-rs/docs.git` (`..\docs`) adalah satu-satunya sumber halaman publik `pakem.my.id`. Dokumen di `framework/docs/` hanya untuk catatan internal framework (`claims.md`, `maturity.md`, `decisions/`).
2. **Acuan Versi Tunggal:** `framework/compat.toml` adalah satu-satunya sumber versi ekosistem untuk situs, README, dan generator `canting`.
3. **Posisi Produk Jujur:** Pakem diposisikan sebagai **web framework fullstack native Rust yang produktif, aman, dan hemat sumber daya (single-binary)** — bukan mengejar klaim "tercepat di dunia" tanpa metodologi berulang.
4. **Disiplin Angka:** Semua angka benchmark di situs nantinya berasal dari satu berkas hasil terukur (`benches/results/latest.json`) dengan spesifikasi mesin, versi, tanggal, dan perintah reproduksi.
