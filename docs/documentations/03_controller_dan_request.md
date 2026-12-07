# 📘 Modul 03: Controller, Service, Request & Validasi

Satu permintaan di Pakem melewati empat lapis. Tiap lapis hanya punya satu tugas, sehingga kode yang Anda tulis pendek dan mudah dibaca.

```text
Request DTO  ──►  Controller  ──►  Service  ──►  Model
(validasi)        (tipis)          (logika)      (database)
```

| Lapis | Tugas | Letak berkas |
| --- | --- | --- |
| **Request DTO** | Mendefinisikan dan memvalidasi input | `src/app/requests/` |
| **Controller** | Menerima request, memanggil service, mengembalikan respons | `src/app/controllers/` |
| **Service** | Menyimpan logika bisnis | `src/app/services/` |
| **Model** | Membaca dan menulis database | `src/app/models/` |

---

## 1. Lima aturan agar kode tetap mudah

1. **Semua handler mengembalikan `PakemResult`.** Dengan begitu tanda `?` bisa dipakai di mana saja.
2. **Gunakan `?` untuk setiap kemungkinan gagal.** Jangan tulis `unwrap()` atau `expect()`.
3. **Controller maksimal sekitar 10 baris.** Kalau lebih panjang, pindahkan ke service.
4. **Logika bisnis ada di service**, bukan di controller.
5. **Validasi ada di struct Request**, bukan di dalam controller.

---

## 2. Membuat berkas 🆕

```bash
canting make:crud Post
```

Perintah ini membuat empat berkas sekaligus: model, request (create dan update), service, dan controller, lengkap dengan komentar singkat. Bisa juga dibuat satu per satu:

```bash
canting make:request CreatePostRequest
canting make:service PostService
canting make:controller PostController
```

---

## 3. Request DTO dan validasi

Request DTO adalah struct biasa yang menjelaskan bentuk input dan aturannya.

```rust
// src/app/requests/post_request.rs
use serde::{Deserialize, Serialize};
use validator::Validate;

#[derive(Debug, Deserialize, Serialize, Validate, Clone)]
pub struct CreatePostRequest {
    #[validate(length(min = 5, message = "Judul postingan minimal 5 karakter"))]
    pub title: String,

    #[validate(length(min = 20, message = "Konten artikel minimal 20 karakter"))]
    pub content: String,
}

#[derive(Debug, Deserialize, Serialize, Validate, Clone)]
pub struct UpdatePostRequest {
    #[validate(length(min = 5, message = "Judul postingan minimal 5 karakter"))]
    pub title: String,

    #[validate(length(min = 20, message = "Konten artikel minimal 20 karakter"))]
    pub content: String,
}
```

Arti keempat `derive` di atas: `Deserialize` membaca input, `Validate` memeriksa aturan, sedangkan `Serialize` dan `Clone` dipakai untuk menyimpan input lama ke session saat validasi form gagal. `canting make:request` sudah menuliskannya untuk Anda.

### Aturan validasi yang sering dipakai

| Aturan | Contoh |
| --- | --- |
| Panjang teks | `#[validate(length(min = 3, max = 50))]` |
| Email | `#[validate(email(message = "Email tidak valid"))]` |
| URL | `#[validate(url)]` |
| Rentang angka | `#[validate(range(min = 1, max = 100))]` |
| Harus sama dengan field lain | `#[validate(must_match(other = "password"))]` |
| Aturan sendiri | `#[validate(custom(function = "validasi_nik"))]` |

Contoh aturan sendiri:

```rust
fn validasi_nik(nik: &str) -> Result<(), validator::ValidationError> {
    if nik.len() == 16 && nik.chars().all(|c| c.is_ascii_digit()) {
        return Ok(());
    }
    let mut e = validator::ValidationError::new("nik");
    e.message = Some("NIK harus 16 digit angka".into());
    Err(e)
}
```

> 💡 Aturan yang butuh database (misalnya email harus unik) diperiksa di service, bukan di Request DTO.

---

## 4. Service

Service adalah struct biasa yang memegang akses database. Di sinilah logika bisnis ditulis.

```rust
// src/app/services/post_service.rs
use std::sync::Arc;
use pakem::prelude::*;
use pakem::database::connection::DatabasePool;
use pakem::database::orm::LengthAwarePaginator;
use crate::app::models::post::Post;
use crate::app::requests::post_request::{CreatePostRequest, UpdatePostRequest};

pub struct PostService {
    db: Arc<DatabasePool>,
}

impl PostService {
    pub fn new(db: Arc<DatabasePool>) -> Self {
        Self { db }
    }

    pub async fn daftar(&self, page: usize, per_page: usize) -> PakemResult<LengthAwarePaginator<Post>> {
        Ok(Post::paginate(&self.db, page, per_page).await?)
    }

    pub async fn cari(&self, id: i64) -> PakemResult<Post> {
        Post::find(&self.db, id).await?.or_404("Postingan") // 🆕
    }

    pub async fn terbitkan(&self, data: CreatePostRequest, user_id: i64) -> PakemResult<Post> {
        let post = Post {
            title: data.title,
            content: data.content,
            user_id,
            ..Default::default()
        };
        Ok(Post::create(&self.db, post).await?) // 🆕
    }

    pub async fn perbarui(&self, id: i64, data: UpdatePostRequest) -> PakemResult<Post> {
        let mut post = self.cari(id).await?;
        post.title = data.title;
        post.content = data.content;
        post.save(&self.db).await?;
        Ok(post)
    }

    pub async fn hapus(&self, id: i64) -> PakemResult<()> {
        self.cari(id).await?; // 404 bila tidak ada
        Post::destroy(&self.db, id).await?;
        Ok(())
    }
}
```

Beberapa hal yang perlu diketahui:

- `Arc<DatabasePool>` adalah pegangan bersama ke koneksi database. Murah disalin, jadi tidak perlu dipikirkan lebih jauh.
- `&self.db` berarti "pinjam, jangan ambil". Ini satu-satunya tanda `&` yang tersisa, dan generator yang menuliskannya.
- `.or_404("Postingan")` mengubah "data tidak ditemukan" menjadi respons 404 `Postingan tidak ditemukan`.
- Error database otomatis menjadi respons 500 lewat `?`.

---

## 5. Controller halaman web

Controller memanggil service, lalu mengembalikan halaman.

```rust
// src/app/controllers/dashboard_controller.rs
use pakem::prelude::*;
use crate::app::models::user::User;

pub struct DashboardController;

impl DashboardController {
    /// GET /dashboard
    pub async fn index(req: Request) -> PakemResult {
        let user = req.user_or_fail()?; // 🆕 401 bila belum login
        let users = User::query(req.db()).with("posts").get().await?; // eager loading: 2 query, bukan N+1

        req.view("dashboard.index")
            .with("title", "Dashboard — Pakem")
            .with("user", user)
            .with("users", users)
            .render() // 🆕
            .await
    }
}
```

Template membaca data user langsung dari `user`, jadi tidak perlu mengirim `email`, `role`, dan `user_id` satu per satu.

### Form HTML dengan `ValidatedForm<T>`

```rust
// src/app/controllers/post_controller.rs
use pakem::prelude::*;
use crate::app::requests::post_request::CreatePostRequest;
use crate::app::services::post_service::PostService;

pub struct PostController;

impl PostController {
    /// POST /posts
    pub async fn store(
        req: Request,
        ValidatedForm(form): ValidatedForm<CreatePostRequest>,
    ) -> PakemResult {
        let user = req.user_or_fail()?; // 🆕
        PostService::new(req.db_arc()).terbitkan(form, user.id()).await?;

        req.redirect("/posts")
            .with_success("Postingan berhasil diterbitkan!")
            .go() // 🆕
            .await
    }
}
```

Jika validasi **gagal**, Pakem otomatis mengembalikan user ke halaman form (`Referer`), menyimpan pesan error ke session flash `_errors`, dan menyimpan input lama ke `_old` agar form tidak kosong lagi. Controller tidak perlu menulis apa pun untuk kasus ini.

> ⚠️ `ValidatedForm(form)` di daftar parameter adalah cara Rust membuka "bungkus" tipe. Salin saja polanya.

---

## 6. Controller API (JSON)

```rust
// src/app/controllers/api_post_controller.rs
use pakem::prelude::*;
use crate::app::requests::post_request::{CreatePostRequest, UpdatePostRequest};
use crate::app::services::post_service::PostService;

pub struct ApiPostController;

impl ApiPostController {
    /// GET /api/posts
    pub async fn index(req: Request) -> PakemResult {
        let (page, per_page) = req.pagination();
        let data = PostService::new(req.db_arc()).daftar(page, per_page).await?;
        req.paginate(data)
    }

    /// GET /api/posts/:id
    pub async fn show(req: Request) -> PakemResult {
        let post = PostService::new(req.db_arc()).cari(req.id_or_fail()?).await?;
        req.ok(post)
    }

    /// POST /api/posts
    pub async fn store(
        req: Request,
        ValidatedJson(payload): ValidatedJson<CreatePostRequest>,
    ) -> PakemResult {
        let user = req.user_or_fail()?;
        let post = PostService::new(req.db_arc()).terbitkan(payload, user.id()).await?;
        req.created_with(post, "Postingan berhasil diterbitkan")
    }

    /// PUT /api/posts/:id
    pub async fn update(
        req: Request,
        ValidatedJson(payload): ValidatedJson<UpdatePostRequest>,
    ) -> PakemResult {
        let post = PostService::new(req.db_arc()).perbarui(req.id_or_fail()?, payload).await?;
        req.success(post, "Postingan berhasil diperbarui")
    }

    /// DELETE /api/posts/:id
    pub async fn destroy(req: Request) -> PakemResult {
        req.authorize("posts.delete")?; // 403 bila tidak punya izin
        let id = req.id_or_fail()?;
        PostService::new(req.db_arc()).hapus(id).await?;
        req.success(serde_json::json!({ "id": id }), "Postingan berhasil dihapus")
    }
}
```

Setiap aksi hanya dua sampai empat baris. Semua kegagalan (tidak ditemukan, belum login, tidak punya izin, validasi, database) ditangani lewat `?`.

---

## 7. Anatomi `Request`

| Method | Fungsi | Contoh |
| --- | --- | --- |
| `req.db()` | Pool database untuk model | `User::all(req.db()).await?` |
| `req.db_arc()` | Pegangan database untuk service | `PostService::new(req.db_arc())` |
| `req.user_or_fail()?` 🆕 | User yang login, atau 401 | `let user = req.user_or_fail()?;` |
| `req.user()` | `Option` user, tanpa error | `if let Some(u) = req.user() { ... }` |
| `req.authorize("izin")?` | 403 bila tidak punya izin | `req.authorize("posts.delete")?;` |
| `req.can("izin")` | Cek izin tanpa error | `if req.can("posts.edit") { ... }` |
| `req.id_or_fail()?` | Parameter `:id` sebagai `i64` (400 bila bukan angka) | `let id = req.id_or_fail()?;` |
| `req.param("slug")` | Path parameter lain | `req.param("slug")` |
| `req.query_val("q")` | Query string | `?q=budi` |
| `req.pagination()` | `(page, per_page)` dari URL | `let (page, per_page) = req.pagination();` |
| `req.view("nama")` | Memulai render halaman | `req.view("home").render().await` |
| `req.redirect("/x")` | Redirect | `req.redirect("/login").go().await` |
| `req.back()` | Kembali ke halaman asal | `req.back().go().await` |
| `req.storage()` | Penyimpanan berkas | `req.storage().put(path, &data)` |

### Respons JSON

| Helper | Hasil |
| --- | --- |
| `req.ok(data)` | 200 `{ "success": true, "data": ... }` |
| `req.success(data, "Pesan")` | 200 dengan `message` |
| `req.created_with(data, "Pesan")` | 201 dengan `message` |
| `req.paginate(paginator)` | 200 dengan `meta` halaman |
| `req.no_content()` | 204 tanpa isi |

---

## 8. Kalau ada yang gagal

Anda tidak perlu menulis penanganan error. Cukup `?`, dan Pakem mengubahnya menjadi respons yang tepat:

| Kejadian | Cara memicunya | Hasil |
| --- | --- | --- |
| Data tidak ditemukan | `.or_404("Postingan")?` | 404 `{ "success": false, "error": "Postingan tidak ditemukan" }` |
| Belum login | `req.user_or_fail()?` | 401 |
| Tidak punya izin | `req.authorize("izin")?` | 403 |
| ID bukan angka | `req.id_or_fail()?` | 400 |
| Validasi gagal (API) | `ValidatedJson<T>` | 422 beserta daftar pesan per field |
| Error database | `?` pada query | 500, detail hanya di log server |

---

## 9. Rust dalam 10 kata

Hampir semua kode di atas hanya memakai sepuluh hal ini.

| Kata | Artinya | Contoh dari Pakem |
| --- | --- | --- |
| `struct` | Wadah data | `pub struct PostService { ... }` |
| `impl` | Tempat menulis fungsi milik struct | `impl PostService { ... }` |
| `async` | Fungsi yang boleh menunggu (database, jaringan) | `pub async fn cari(...)` |
| `.await` | Tunggu sampai selesai | `Post::find(...).await` |
| `?` | Kalau gagal, hentikan dan kembalikan error | `Post::create(...).await?` |
| `Option` | Ada nilainya (`Some`) atau tidak ada (`None`) | `Post::find(...)` |
| `Result` | Berhasil (`Ok`) atau gagal (`Err`) | `PakemResult<Post>` |
| `Vec` | Daftar | `Vec<Post>` |
| `String` | Teks | `pub title: String` |
| `&` | Pinjam, jangan ambil | `&self.db` |

---

## 10. Jangan lakukan ini

| Hindari | Masalahnya | Gantinya |
| --- | --- | --- |
| `.unwrap()` / `.expect("...")` | Server panic kalau gagal | `?` |
| `.unwrap_or_default()` pada hasil query | Error database terlihat seperti data kosong | `?` |
| `.unwrap_or(1)` untuk user | Tamu menulis sebagai user 1 | `req.user_or_fail()?` |
| Logika bisnis di controller | Sulit diuji dan dipakai ulang | Pindah ke service |

---

## 11. Upload berkas

Bagian ini memakai `Multipart` dari Axum langsung. Itu normal untuk kasus khusus seperti upload.

```rust
use pakem::prelude::*;
use axum::extract::Multipart;

pub async fn upload_avatar(req: Request, mut multipart: Multipart) -> PakemResult {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?
    {
        if field.name().unwrap_or("") == "avatar" {
            let file_name = field.file_name().unwrap_or("avatar.jpg").to_string();
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(e.to_string()))?;

            let target_path = format!("avatars/{}", file_name);
            req.storage()
                .put(&target_path, &data)
                .map_err(|e| AppError::InternalError(format!("Gagal upload: {}", e)))?;

            return req.success(
                serde_json::json!({ "path": target_path }),
                "Avatar berhasil diunggah",
            );
        }
    }

    req.bad_request("Field avatar tidak ditemukan dalam form")
}
```

> ⚠️ Tambahkan pemeriksaan jenis dan ukuran berkas sebelum dipakai di produksi, dan jangan mempercayai `file_name` dari user apa adanya.

---

## 12. Naik ke Rust biasa

Jalan pintas Pakem selalu bisa diganti dengan versi lengkapnya kalau kebutuhan Anda sudah di luar helper yang tersedia.

| Level | Contoh | Cocok untuk |
| --- | --- | --- |
| 1. Helper `req.*` | `req.id_or_fail()?` | CRUD cepat |
| 2. Model dan service | `Post::find(&self.db, id)` | Aplikasi biasa |
| 3. Rust dan Axum langsung | `Path<i64>`, `Json<T>`, `req.pg_pool()` | Kasus khusus |

---

### Navigasi Modul

- **Sebelumnya**: [Modul 02: Routing & Middleware](02_routing_dan_middleware.md)
- **Berikutnya**: [Modul 04: Model & Eloquent ORM](04_model_dan_eloquent_orm.md) ➔
- **Kembali ke**: [Daftar Isi Dokumentasi](README.md)
