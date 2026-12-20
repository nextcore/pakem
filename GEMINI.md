## Pakem Phase 10b Skill Routing

- Gunakan skill `pakem-phase10b` untuk semua tugas Phase 10b.
- Baca `SKILL.md` lalu HANYA 1 file di `references/wave-<N>-*.md` sesuai wave yang diminta.
- Jangan jalankan `cargo test --workspace --all-features` sebelum wave selesai; pakai scoped `-p <crate>`.

## Pakem Five Cores Skill Routing

- Gunakan skill `pakem-five-cores` untuk semua pekerjaan Diagnostic, Analyzer 3-color DFS, Manifest SlotMeta, Arena AST Component Slot, dan `pakem::flow`.
- Baca `.agents/skills/pakem-five-cores/SKILL.md` lalu muat HANYA 1 file `references/0N-*.md` sesuai langkah aktif.
- Wajib jalankan grep simbol lokal sebelum edit karena struktur hasil Phase 10b Waves 1-4 bisa berbeda antar crate.
- Jalankan verifikasi scoped (`cargo check/clippy/test -p <crate>`) selama iterasi; hindari `--workspace --all-features` sampai langkah selesai.
- Jangan menambahkan crate DSL runtime eksternal untuk `.zl`; semua pola diimplementasikan native di workspace Pakem.
