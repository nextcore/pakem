# 📚 Kamus Rust & Cheat Sheet: Dari PHP / JS ke Pakem

> 🌐 **Language / Bahasa:** [Bahasa Indonesia](./kamus_dan_cheat_sheet.md) · [English](./en/kamus_dan_cheat_sheet.md)

---

## 1. Kamus "Rust untuk Orang PHP dan JS"

| Rust | Arti | PHP | JavaScript |
| --- | --- | --- | --- |
| `let x = 5;` / `let mut x` | Variabel tetap / boleh berubah | `$x = 5;` | `const` / `let` |
| `&str` / `String` | Teks pinjaman / teks milik sendiri | `string` | `string` |
| `Vec<T>` | Daftar berurutan | `array` | `Array` |
| `Option`: `Some(x)` / `None` | Ada atau kosong (pengganti `null`) | `?T`, `??` | `?.`, `??` |
| `Result`: `Ok(x)` / `Err(e)` | Berhasil atau gagal | exception | `try/catch` |
| `if let Some(x) = a { }` | Jika ada isinya | `isset($a)` | `a != null` |
| `\|x\| x + 1` | Fungsi anonim (*closure*) | `fn($x) => $x + 1` | `x => x + 1` |
| `.iter().filter().map().collect()` | Rantai pemrosesan koleksi | `array_filter`, `array_map` | `.filter().map()` |
| `.clone()` | Salin nilai | Salinan otomatis | `structuredClone` |
| `.into()` | Ubah ke tipe yang diminta | Casting | Tidak ada |
| `format!("{}-{}", a, b)` | Gabung teks | `"{$a}-{$b}"` | `` `${a}-${b}` `` |
| `?` | Hentikan & teruskan error bila gagal | `throw` otomatis | `await` + `throw` |
| `::` | Milik tipe atau modul | `Kelas::fungsi()` | `Kelas.fungsi()` |
| `<T>` | Tipe generik | `@template` | `Array<T>` (TypeScript) |
| `&` | Pinjam nilai (hanya baca) | Referensi | Tidak ada |

---

## 2. Cheat Sheet "Dari PHP / JS ke Pakem"

| PHP / JS | Pakem | Catatan |
| --- | --- | --- |
| Validasi input array (`$rules = [...]` / Zod) | `#[request]` + `#[rules("...")]` pada struct | Gagal validasi otomatis HTTP 422 (API) / redirect flash (web) |
| Query `findOrFail($id)` | Parameter `post: Post` pada `#[get("/{post}")]` | Otomatis 404 jika data tidak ditemukan |
| Query paginasi (`WHERE ... LIMIT/OFFSET`) | `Post::query(db()).where_eq("status", "a").paginate(page, per_page)` | `Page` membatasi `per_page` agar aman dari query raksasa |
| `DateTime::createFromFormat('d/m/Y', $s)` | `date_iso(s)` / `parse_date(s)` | `parse_date` ketat (`Option`), `date_iso` longgar |
| Slugify teks (`strtolower(preg_replace(...))`) | `slug(s)` | Melipat aksen Latin ke ASCII lowercase |
| `number_format($n, 0, ',', '.')` | `thousands(n)` atau `rupiah(n)` | Format Indonesia (`.` ribuan) secara bawaan |
| `PDO::beginTransaction()` / `commit()` | `#[transactional]` pada metode `#[service]` | Mendukung *savepoint* otomatis jika bersarang |
| Routing grup resource REST | `#[controller("/posts")]` | Rute dideklarasikan langsung dengan `#[get]`, `#[post]`, dll. |
| `http_response_code(404); exit;` | Kembalikan `Option` (`None` → 404) atau `AppError::NotFound(...)` | Tidak memakai exception |
| `LIKE '%...%'` banyak kolom + `EXISTS` | `qb.where_search(Search::new(q).columns([...]))` | Escape `%` dan `_` otomatis, mendukung `.related(...)` |
| Tabel `sequences` + `SELECT ... FOR UPDATE` | `Number::format("spj", "{seq:04}/SPJ/{bulan_romawi}/{tahun}").await?` | Atomic upsert per dialek SQLite/PgSQL/MySQL/MSSQL |
| `array_column($rows, 'kode')` | `rows.pluck_str("kode")` | Via `RowsExt` tanpa closure |
