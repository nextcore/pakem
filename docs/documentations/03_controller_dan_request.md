# 📘 Modul 03: Controller Bersih, Request, Service & Piagam Kesederhanaan

> 🌐 **Language / Bahasa:** [Bahasa Indonesia](./03_controller_dan_request.md) · [English](./en/03_controller_dan_request.md)

Di **Pakem Phase 9**, Anda menulis kode aplikasi hanya dengan `struct`, `impl`, `async fn`, `.await`, nama tipe, dan nama method. Semua kerumitan Rust—generic `<>`, referensi `&`, closure `|x|`, lifetime `'a`, trait bound, turbofish `::<T>`, hingga lapisan extractor Axum—ditangani otomatis di *core* framework.

```text
Request DTO  ──►  Controller  ──►  Service  ──►  Repository  ──►  Model
(#[request])      (#[controller])  (#[service])  (#[repository])  (PakemModel)
```

| Lapis | Tugas Utama | Letak Berkas |
| --- | --- | --- |
| **Request & Filter** | Validasi input deklaratif (`#[rules]`) & filter kueri URL (`#[filter]`) | `src/app/requests/`, `src/app/filters/` |
| **Controller** | Menerima rute & parameter bersih, memanggil service, mengembalikan `Reply` | `src/app/controllers/` |
| **Service** | Logika bisnis, transaksi otomatis (`#[transactional]`), dan audit (`#[audit]`) | `src/app/services/` |
| **Repository** | Kueri terstruktur dengan daftar putih kolom & paginasi | `src/app/repositories/` |
| **Middleware & Provider** | Cegatan rute (`#[middleware]`) & inisialisasi aplikasi (`#[provider]`) | `src/app/middleware/`, `src/app/providers/` |

---

## 1. Rust dalam 10 Kata (Untuk Pengguna Baru)

Anda tidak perlu menguasai seluruh buku Rust untuk mulai produktif di Pakem. Cukup kenali 10 kata kunci ini:

1. `struct` — cetakan data (seperti *class* tanpa method).
2. `impl` — blok tempat menulis fungsi milik sebuah `struct`.
3. `pub` — bisa dipanggil dari berkas lain.
4. `fn` — deklarasi fungsi.
5. `async` — fungsi bisa menunggu proses I/O (database/jaringan).
6. `.await` — menunggu hasil proses `async` sampai selesai.
7. `let` — membuat variabel baru.
8. `String` / `i64` / `bool` — tipe teks, angka bulat, dan benar/salah.
9. `Option` — nilai yang boleh kosong (`Some(x)` atau `None`).
10. `use` — mengimpor alat; di kode aplikasi cukup 1 baris `use crate::app::prelude::*;`.

---

## 2. Scaffolding Kilat dengan `canting`

```bash
canting make:crud Post
```

Atau buat per komponen:

```bash
canting make:request CreatePost
canting make:filter PostFilter
canting make:service PostService
canting make:controller PostController
canting make:middleware AuthMiddleware
```

Semua hasil generator sudah mematuhi **Piagam Kesederhanaan Pakem** dan lolos `canting lint` tanpa peringatan.

---

## 3. Clean Controller (`#[controller]`)

Controller ditulis sebagai `impl` biasa dengan atribut rute (`#[get]`, `#[post]`, `#[put]`, `#[delete]`, `#[patch]`) dan tipe kembalian `Reply`:

```rust
// src/app/controllers/post_controller.rs
use crate::app::prelude::*;

/// Mengelola endpoint artikel.
#[controller("/posts")]
impl PostController {
    /// Daftar artikel berfilter dan berpaginasi.
    #[get("/")]
    pub async fn index(filter: PostFilter) -> Reply {
        PostRepository::search(filter).await
    }

    /// Menampilkan satu artikel berdasarkan parameter `{post}` (otomatis 404 bila tidak ada).
    #[get("/{post}")]
    pub async fn show(post: Post) -> Reply {
        post
    }

    /// Menyimpan artikel baru dengan status HTTP 201 dan otorisasi.
    #[post("/", status = 201)]
    #[authorize("posts.create")]
    pub async fn store(form: CreatePost) -> Reply {
        PostService::publish(form).await
    }

    /// Menghapus artikel dengan pemeriksaan izin sebelum query binding.
    #[delete("/{post}")]
    #[authorize("posts.delete")]
    pub async fn destroy(post: Post) -> Reply {
        PostService::remove(post).await
    }
}
```

### Cara Kerja di Balik Layar
- **Konteks Ambient (`Ctx`)**: Anda dapat mengakses `db()`, `user()`, `view(...)`, `redirect(...)`, `back()`, dan `flash(...)` langsung tanpa meneruskan `req` atau `&db`.
- **Route-Model Binding**: Parameter `post: Post` otomatis dicari ke database berdasarkan `{post}` di path. Jika tidak ditemukan, framework langsung mengembalikan HTTP 404.
- **Otorisasi Berlapis**: `#[authorize("posts.delete")]` dievaluasi **sebelum** query route-model binding sehingga tidak membocorkan apakah ID ada/tidak kepada pengguna tanpa izin (HTTP 403). Untuk pengecekan berbasis resource setelah binding, gunakan `#[can("update", post)]`.
- **Satu Ekspresi Akhir**: Tidak perlu menulis `return` atau membungkus `Ok(...)`; tipe apa pun yang mengimplementasikan `IntoReply` (`String`, `Model`, `Page<T>`, `Resource`, `Redirect`, `View`, `Result<T, E>`) otomatis dikonversi menjadi respons HTTP.

---

## 4. Validasi Deklaratif (`#[request]` & `#[rules]`)

Gunakan `#[request]` dengan atribut `#[rules("...")]` bergaya Laravel:

```rust
// src/app/requests/post_request.rs
use crate::app::prelude::*;

/// Input pembuatan artikel baru.
#[request]
#[authorize("posts.create")]
pub struct CreatePost {
    #[rules("required|min:5|max:100")]
    pub title: String,

    #[rules("required|min:20")]
    pub content: String,

    #[rules("nullable|exists:categories,id")]
    pub category_id: Option<i64>,
}
```

| Aturan | Keterangan |
| --- | --- |
| `required` | Wajib diisi dan tidak kosong |
| `nullable` | Boleh `None` / kosong |
| `min:N` / `max:N` | Panjang minimum/maksimum string atau nilai angka |
| `email` / `url` | Format email atau URL valid |
| `confirmed` | Harus cocok dengan `<field>_confirmation` |
| `in:a,b,c` | Harus salah satu dari daftar nilai |
| `unique:tabel,kolom` | Memeriksa keunikan di database (async) |
| `exists:tabel,kolom` | Memeriksa keberadaan foreign key di database (async) |

Jika validasi gagal:
- Permintaan API/JSON otomatis menerima **HTTP 422** berformat JSON dengan pesan berbahasa Indonesia.
- Permintaan form HTML otomatis me-redirect kembali dengan *flash error* dan input lama (*old input*).

---

## 5. Filter URL, Paginasi & Resource (`#[filter]`, `Page`, `Resource`)

```rust
// src/app/filters/post_filter.rs
use crate::app::prelude::*;

/// Filter daftar artikel dari parameter query URL.
#[filter]
pub struct PostFilter {
    #[filter(op = "like", column = "title")]
    pub search: Option<String>,

    #[filter(op = "eq", column = "category_id")]
    pub category_id: Option<i64>,

    #[filter(sort, allowed = ["created_at", "title"])]
    pub sort: Option<String>,
}
```

Semua kolom yang diizinkan masuk ke daftar putih (*whitelist*) secara eksplisit sehingga aman dari injeksi nama kolom SQL. Gunakan `Page<T>` untuk paginasi otomatis (`page` & `per_page`) dan `#[derive(Resource)]` untuk membentuk payload JSON respons yang rapi.

---

## 6. Service, Repository, Transaksi & Audit (`#[service]`, `#[repository]`)

```rust
// src/app/services/post_service.rs
use crate::app::prelude::*;

/// Layanan bisnis penerbitan artikel.
#[service]
impl PostService {
    /// Menerbitkan artikel dalam transaksi database dan mencatat jejak audit.
    #[transactional]
    #[audit("post.publish")]
    pub async fn publish(form: CreatePost) -> Reply {
        PostRepository::insert(form).await
    }
}
```

- `#[transactional]`: Otomatis memulai transaksi, `commit` jika `Ok`, `rollback` jika `Err` atau panic, serta mendukung *savepoint* bila dipanggil bersarang.
- `#[audit("aksi")]`: Mencatat aktor (`user()`), IP, aksi, dan waktu setelah operasi sukses. Field sensitif dapat ditandai agar tidak tercatat.
- Pemisahan arah dependensi: Service boleh memanggil Repository, tetapi Repository tidak boleh memanggil Service (ditegakkan oleh `canting lint` rule `L011`).

---

## 7. Middleware & Provider Berbasis Fungsi

```rust
// src/app/middleware/request_logger.rs
use crate::app::prelude::*;

/// Mencatat waktu pemrosesan setiap request.
#[middleware]
pub async fn request_logger(next: Next) -> Reply {
    next.run().await
}
```

```rust
// src/app/providers/app_provider.rs
use crate::app::prelude::*;

/// Mendaftarkan service dan konfigurasi awal saat boot.
#[provider]
pub async fn register_app() {
    // Inisialisasi aplikasi
}
```

---

## 8. Tooling Penjaga Kesederhanaan (`canting lint` & `canting check`)

### `canting lint`
Memeriksa berkas aplikasi terhadap 11 aturan **Piagam Kesederhanaan Pakem** (`L001`–`L011`), di antaranya melarang generic `<>` di kode aplikasi (`L001`), `&` referensi manual (`L002`), closure di controller/service/repository (`L003`), `.unwrap()`/`expect()` (`L004`), `return` di controller (`L005`), `tokio::spawn` langsung (`L006`), `format!` SQL (`L007`), kurangnya komentar doc publik (`L008`), lebih dari satu `?` (`L009`), `use` tambahan selain `prelude::*` (`L010`), dan pelanggaran arah dependensi repository->service (`L011`).

Jika ada kasus khusus yang memang disengaja, tambahkan komentar pengecualian:
```rust
// pakem:izinkan(L002) butuh referensi untuk API eksternal
```
Atau atur tingkat keparahan (`error`, `warn`, `info`, `off`) di `canting.toml` pada bagian `[lint]`.

### `canting check`
Membungkus `cargo check` dan menerjemahkan error compiler Rust (`E0382`, `E0308`, `E0277`, `E0599`, `E0425`, `E0433`, `E0499`, `E0502`, `E0106`) ke dalam penjelasan berbahasa Indonesia yang mudah dipahami beserta saran perbaikannya.

---

## 9. Naik ke Rust Biasa (Tangga 3 Tingkat)

Pakem tidak mengunci Anda di dalam macro. Kapan pun sebuah handler membutuhkan kendali penuh, Anda dapat naik tingkat secara bertahap:

| Tingkat | Kapan Dipakai | Contoh Gaya Kode |
| --- | --- | --- |
| **Tingkat 1: Macro Bersih (Phase 9)** | 90% endpoint CRUD, validasi, otorisasi, filter | `#[controller("/posts")]` + `#[get("/")] pub async fn index(filter: PostFilter) -> Reply` |
| **Tingkat 2: Rust dengan Helper (`Request` / `PakemResult`)** | Handler yang butuh akses header/multipart/query dinamis penuh | `pub async fn index(req: Request) -> PakemResult { req.view("posts.index").render().await }` |
| **Tingkat 3: Axum & SQLx Langsung (`core/` / `FromContext`)** | Optimasi tingkat rendah, streaming khusus, atau protokol kustom | Extractor Axum langsung atau `DB::raw(db(), sql, binds)` |

> `#[controller]` tetap mengizinkan `req: Request` sebagai parameter handler jika suatu endpoint membutuhkan jalan keluar (*escape hatch*) ke Tingkat 2.

---

## 10. Panduan Migrasi dari Phase 5 ke Phase 9

Gaya Phase 5 (`req: Request -> PakemResult`, `ValidatedForm<T>`, `ValidatedJson<T>`) **tetap didukung penuh** dan tidak dihapus. Anda bisa bermigrasi modul demi modul secara bertahap:

1. **Ubah `use` di controller/request/service** menjadi satu baris:
   ```rust
   use crate::app::prelude::*;
   ```
2. **Ganti struct `ValidatedForm` / `Validator` manual** menjadi `#[request]` + `#[rules("...")]`.
3. **Tambahkan `#[controller("/prefix")]`** pada `impl NamaController` dan pindahkan definisi route dari file routes ke atribut `#[get]`, `#[post]`, `#[put]`, `#[delete]`.
4. **Ganti parameter `req: Request` menjadi parameter langsung**:
   - `let form: CreatePost = ...` ➔ `form: CreatePost`
   - `let id = req.id_or_fail()?; let post = Post::find(req.db(), id).await?.or_404("Post")?;` ➔ `post: Post` pada `#[get("/{post}")]`
   - Return `PakemResult` ➔ `Reply` (kembalikan ekspresi langsung tanpa `Ok(...)`).
5. **Jalankan pemeriksaan**:
   ```bash
   canting lint
   canting check
   ```

---

## 11. Helper Bawaan, Buku Resep & Kamus

Untuk tugas harian di controller dan service (format Rupiah, `terbilang`, `parse_date` / `date_iso`, `RowsExt`, `Number`, `Search`), gunakan helper bawaan dari `pakem::prelude::*`:
- 📖 [Buku Resep Pakem (PHP / JS / Pakem)](./recipes.md)
- 📚 [Kamus Rust & Cheat Sheet: Dari PHP / JS ke Pakem](./kamus_dan_cheat_sheet.md)
