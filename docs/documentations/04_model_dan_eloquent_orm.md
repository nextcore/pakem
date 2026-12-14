# 📘 Modul 04: Model & Eloquent ORM

Pakem menghadirkan **Human ORM** murni bergaya Laravel Eloquent di atas Rust. Menggabungkan kemudahan sintaks *Active Record* dengan kecepatan *zero-cost abstraction* dan *type-safety* Rust.

---

## 1. Membuat Model & Migrasi (`canting make:model`)

```bash

canting make:model Product

```

Perintah ini akan secara otomatis:

1. Membuat file model di `src/app/models/product.rs`.

2. Membuat file migrasi SQL baru di `database/migrations/<timestamp>_create_products_table.sql`.

3. Mendaftarkan modul ke `src/app/models/mod.rs`.

---

## 2. Menjalankan Migrasi Database

Pakem memiliki migration runner otomatis yang mendukung **SQLite, PostgreSQL, MySQL, dan Microsoft SQL Server (MSSQL)**:

```bash

# Menjalankan seluruh migrasi yang tertunda

canting migrate

# Memeriksa status migrasi yang telah diterapkan

canting migrate:status

# Membatalkan (rollback) migrasi terakhir

canting migrate:rollback

```

Contoh file migrasi SQL (`database/migrations/20261025_create_products_table.sql`):

```sql

CREATE TABLE IF NOT EXISTS products (

    id INTEGER PRIMARY KEY AUTOINCREMENT,

    name VARCHAR(255) NOT NULL,

    price REAL NOT NULL,

    stock INTEGER NOT NULL DEFAULT 0,

    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,

    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP

);

```

---

## 3. Definisi Model dengan Makro `PakemModel`

Model di Pakem didefinisikan menggunakan derive macro `#[derive(PakemModel)]` yang sangat bersih dan ekspresif:

```rust
use pakem::prelude::*;

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]
#[table("products")]
pub struct Product {
    pub id: i64,
    pub name: String,
    pub price: f64,
    pub stock: i32,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub deleted_at: Option<String>, // ✨ Otomatis mengaktifkan Smart Soft Deletes!
}
```

> [!NOTE]
> Semua entitas model di Pakem menggunakan atribut deklaratif `#[table("nama_tabel")]`. Cukup dengan menyertakan field `deleted_at: Option<String>`, model otomatis mendukung fitur **Smart Soft Deletes** tanpa perlu konfigurasi tambahan.

---

## 4. Operasi CRUD Modern & Bersih (Unified Request)

Seluruh controller di Pakem menggunakan satu parameter tunggal `req: Request` (Unified Request Bundle). Akses database dilakukan secara natural melalui `req.db()` tanpa extractor mentah Axum dan tanpa tanda ampersand `&` yang merepotkan:

### A. Create (Menambah Data Baru)
```rust
// Cara 1: Menggunakan instance Model
let mut product = Product {
    name: "Laptop Gaming Ultra".to_string(),
    price: 15_000_000.0,
    stock: 10,
    ..Default::default()
};

let product_id = product.save(req.db()).await?;
println!("Produk berhasil disimpan dengan ID: {}", product_id);

// Cara 2: Langsung via Fluent Query Builder (Cepat & Praktis)
Product::query(req.db())
    .insert([
        ("name", "Laptop Gaming Ultra"),
        ("price", "15000000"),
        ("stock", "10"),
    ])
    .await?;
```

### B. Read (Mencari Data Berdasarkan ID)
```rust
// Cara 1: Menggunakan find_or_fail (Sangat elegan, langsung dapat Model atau otomatis 404 jika tidak ditemukan)
let product = Product::find_or_fail(req.db(), 1).await?;
println!("Ditemukan: {} — Rp {}", product.name, product.price);

// Cara 2: Menggunakan find (Mengembalikan Option<Product>)
if let Some(product) = Product::find(req.db(), 1).await? {
    println!("Ditemukan: {} — Rp {}", product.name, product.price);
}

// Cara 3: Mengambil semua data aktif sekaligus (Laravel: all())
let all_products = Product::all(req.db()).await?;
```

### C. Update (Memperbarui Data)
```rust
// Cara 1: Cari objek, ubah nilainya, lalu simpan kembali
let mut product = Product::find_or_fail(req.db(), 1).await?;
product.price = 14_500_000.0;
product.stock -= 1;
product.save(req.db()).await?;

// Cara 2: Update langsung via Fluent Query Builder (Tanpa perlu fetch terlebih dahulu)
Product::query(req.db())
    .where_eq("id", 1)
    .update([
        ("price", "14500000"),
        ("stock", "9"),
    ])
    .await?;
```

### D. Delete (Menghapus Data)
```rust
// Cara 1: Hapus berdasarkan ID (Laravel: destroy(id))
Product::destroy(req.db(), 1).await?;

// Cara 2: Hapus via Query Builder (Otomatis Soft Delete jika model memiliki deleted_at)
Product::query(req.db()).where_eq("id", 1).delete().await?;

// Cara 3: Hapus fisik permanen dari tabel (Force Delete)
Product::query(req.db()).where_eq("id", 1).force_delete().await?;
```

---

## 5. Eloquent Fluent Query Builder

Query builder Pakem dirancang chainable, lurus, dan ekspresif. Database pool dioper di awal via `Product::query(req.db())`, sehingga metode eksekusi akhir (`.get()`, `.first()`, `.paginate()`) bebas dari argumen tambahan:

```rust
// Ambil semua produk dengan harga > 5 juta, stok > 0, urutkan termurah, ambil 10 teratas
let products = Product::query(req.db())
    .where_gt("price", 5_000_000.0)
    .where_gt("stock", 0)
    .order_by("price", "ASC")
    .limit(10)
    .get()
    .await?;

// Ambil record pertama yang cocok
let top_product = Product::query(req.db())
    .where_eq("category", "electronics")
    .order_by("sales", "DESC")
    .first()
    .await?;

// Pagination otomatis (Laravel Style)
let (page, per_page) = req.pagination(); // Otomatis membaca query params ?page=1&per_page=15
let paginator = Product::query(req.db())
    .where_gt("stock", 0)
    .paginate(page, per_page)
    .await?;

// Pada Controller RESTful API, paginator dapat langsung dikembalikan:
// req.paginate(paginator)
```

---

## 6. Relasi Model (One-Line Relationships & Eager Loading)

Pakem menghadirkan sintaks relasi **1-baris deklaratif** di dalam blok `impl Model`. Tidak ada lagi boilerplate fungsi relasi yang panjang dan rumit:

### A. Definisi Relasi pada Model
```rust
// 1. Model User: Memiliki banyak Post dan satu Profile
impl User {
    has_many!(posts: Post, "user_id");
    has_one!(profile: Profile, "user_id");
}

// 2. Model Post: Milik User dan memiliki banyak Tag (Many-to-Many via pivot)
impl Post {
    belongs_to!(author: User, user_id);
    belongs_to_many!(tags: Tag, "post_tag", "post_id", "tag_id");
}
```

### B. Mengakses Relasi di Controller
Setelah didefinisikan, method relasi langsung tersedia dan dapat dipanggil dengan `req.db()`:
```rust
// Mengambil semua artikel milik user
let posts = user.posts(req.db()).await?;

// Mengambil profil user
let profile = user.profile(req.db()).await?;

// Mengambil pembuat artikel (author)
let author = post.author(req.db()).await?;

// Mengambil tag-tag artikel
let tags = post.tags(req.db()).await?;
```

### C. Pencegahan Masalah N+1 Query (Eager Loading)
Selalu gunakan eager loading `.with("relation_name")` saat mengambil data relasi untuk koleksi:
```rust
// Mengambil seluruh post beserta data user penulisnya dalam 1 query optimal
let posts_with_authors = Post::query(req.db())
    .with("user")
    .get()
    .await?;
```

---

## 7. Model Factory & Faker Engine (`canting make:factory`)

Pakem menyediakan sistem pembuatan data tiruan (*mock / seeding*) otomatis berkecepatan tinggi ala Laravel Factory dengan lokalisasi data Indonesia:

### A. Membuat Factory Baru via CLI

```bash

canting make:factory UserFactory

```

File `database/factories/user_factory.rs` akan dibuat secara otomatis:

```rust

use pakem::prelude::*;

use crate::app::models::user::User;

pub struct UserFactory;

impl UserFactory {

    pub fn new() -> Self {

        Self

    }

}

impl Factory<User> for UserFactory {

    fn definition(&self) -> User {

        User {

            name: Faker::name(),

            email: Faker::unique_email(),

            phone: Faker::phone(),

            created_at: Some(Faker::datetime_recent()),

            updated_at: Some(Faker::datetime_recent()),

            ..Default::default()

        }

    }

}

impl HasFactory<UserFactory> for User {

    fn factory() -> UserFactory {

        UserFactory::new()

    }

}

```

### B. Penggunaan di Seeder atau Unit Test

```rust

// 1. Buat 100 User baru langsung masuk ke database

let users = User::factory().count(100).create(req.db()).await?;

// 2. Modifikasi atribut dengan State Modifier

let admins = User::factory()

    .count(5)

    .state(|u| {

        u.role = "admin".to_string();

    })

    .create(req.db())

    .await?;

// 3. Buat objek in-memory tanpa menyentuh database

let mock_user = User::factory().make_one();

```

---

## 8. Dukungan Multi-Database & Microsoft SQL Server (MSSQL)

Pakem Framework dirancang untuk bekerja secara seragam di berbagai engine database modern:

- **SQLite**: Pilihan ideal untuk pengembangan lokal (*Zero-Config*).

- **PostgreSQL**: Direkomendasikan untuk aplikasi skala besar dengan query kompleks dan konkurensi tinggi.

- **MySQL / MariaDB**: Standar industri aplikasi web modern.

- **Microsoft SQL Server (MSSQL)**: Solusi database enterprise dengan protokol biner TDS pure-Rust (**Tiberius + bb8 pool**).

### A. Fitur Driver Microsoft SQL Server (MSSQL)

Pakem mengintegrasikan driver TDS murni tanpa memerlukan instalasi driver C/ODBC tambahan:

1. **Auto-Translation Dialek T-SQL**:

   - Primary Key: `INTEGER PRIMARY KEY AUTOINCREMENT` $

ightarrow$ `INT IDENTITY(1,1) PRIMARY KEY`.

   - Tipe Waktu: `DATETIME` $

ightarrow$ `DATETIME2 DEFAULT CURRENT_TIMESTAMP`.

   - Teks Panjang: `TEXT` $

ightarrow$ `NVARCHAR(MAX)`.

   - Boolean: `BOOLEAN` $

ightarrow$ `BIT`.

   - DDL Bersyarat: `CREATE TABLE IF NOT EXISTS` $

ightarrow$ `IF NOT EXISTS (SELECT * FROM sys.tables WHERE name = '...') CREATE TABLE (...)`.

2. **Paginasi ANSI/T-SQL Otomatis**:

   Method `.paginate(page, per_page)` dan `.limit().offset()` otomatis dikompilasi ke sintaks:

   ```sql

   ORDER BY id OFFSET 20 ROWS FETCH NEXT 10 ROWS ONLY

   ```

3. **Eksekusi ORM Fluen**:

   Seluruh operasi model berjalan identik dengan database lainnya:

   ```rust

   // Query model di MSSQL sama persis dan sepenuhnya teroptimasi

   let users = User::query(req.db())

       .where_eq("role", "admin")

       .order_by("created_at", "DESC")

       .get()

       .await?;

   ```

4. **Native Direct Access**:

   Jika Anda membutuhkan akses langsung ke client TDS Tiberius untuk query raw atau *stored procedure*:

   ```rust

   if let Some(pool) = req.db().mssql() {

       let mut conn = pool.get().await?;

       let stream = conn.query("EXEC sp_my_procedure @P1", &[&user_id]).await?;

   }

   ```

### B. Format Koneksi MSSQL (`.env` Tanpa `DATABASE_URL` & Universal Smart Parser)

1. **Format `.env` Terpisah Tanpa `DATABASE_URL` (Direkomendasikan — Gaya Laravel)**:
   Anda tidak perlu menulis `DATABASE_URL` panjang. Pakem otomatis merakit string JDBC dari variabel `DB_*` berikut (termasuk `DB_TRUST_CERT` dan `DB_ENCRYPT`):
   ```env
   DB_CONNECTION=mssql
   DB_HOST=192.168.0.205
   DB_PORT=49257
   DB_DATABASE=DBSIMRS
   DB_USERNAME=sa
   DB_PASSWORD=rahasia
   DB_TRUST_CERT=true
   # Opsional: gunakan DANGER_PLAINTEXT untuk SQL Server internal/lama tanpa TLS
   DB_ENCRYPT=DANGER_PLAINTEXT
   ```

2. **Format JDBC Eksplisit — IP:Port Langsung (Opsional)**:
   ```env
   DATABASE_URL="jdbc:sqlserver://192.168.10.29:1433;user=sa;password=123;database=DBSIMRS;trustServerCertificate=true"
   ```
   > [!TIP]
   > Menentukan port secara langsung (misal `:1433` atau `:49257`) akan membypass pencarian UDP SQL Server Browser (port 1434), membuat koneksi langsung terbuka secara instan (< 1ms).

3. **Format JDBC — Named Instance**:
   Jika SQL Server Anda menggunakan Named Instance (misal `\SQL2012`), **wajib menggunakan double-backslash (`\\`)** agar tidak ter-escape oleh parser `.env`:
   ```env
   DATABASE_URL="jdbc:sqlserver://192.168.10.29\\SQL2012;user=sa;password=123;database=DBSIMRS;trustServerCertificate=true"
   ```

4. **Format URL Standard (Otomatis Dikonversi oleh Pakem)**:
   ```env
   DATABASE_URL="sqlserver://sa:YourPassword123@localhost:1433?database=pakem_db&trustServerCertificate=true"
   ```

5. **Format ADO Connection String**:
   ```env
   DATABASE_URL="Server=192.168.10.29,1433;Database=DBSIMRS;User Id=sa;Password=123;TrustServerCertificate=true;"
   ```

### C. Tips Performa MSSQL di Lingkungan Produksi (Hospital & Enterprise)

1. **Gunakan Mode Release saat Menjalankan Aplikasi**:
   Jalankan dengan `cargo run --release`. Pada mode debug standar Rust, verifikasi Bcrypt password memakan waktu ~300ms–600ms CPU. Pada mode release, proses tersebut teroptimasi penuh menjadi hanya **~15ms–25ms**.
2. **Koneksi Pool Pre-Warmed Otomatis**:
   Pakem secara default menginisialisasi minimal 2 koneksi aktif (`min_idle = 2`) di memori, sehingga request login pertama tidak perlu menanggung latensi handshake TCP dan autentikasi TLS TDS.
3. **Pastikan Kolom Pencarian Login Memiliki Index**:
   Pada tabel pengguna SIMRS yang besar, pastikan kolom `email` atau `username` memiliki index di SQL Server (`CREATE NONCLUSTERED INDEX IX_users_email ON users(email);`) agar proses lookup login instan tanpa table scan.

---

## 9. Transaksi Database ACID Fluen (Zero-Ampersand, Zero-Pipes, Zero-Generics)

Pakem menghadirkan sistem transaksi database ACID yang dirancang khusus untuk kenyamanan developer:

- ❌ **Tanpa Tanda Ampersand `&tx`**: Tidak perlu meminjam (*borrowing*) transaksi secara rumit antar pemanggilan.

- ❌ **Tanpa Tanda Pipa `|`**: Bebas dari pengetikan simbol pipa yang sulit dijangkau jari pada keyboard.

- ❌ **Tanpa Anotasi Turbofish `<>`**: Ekstraksi baris data berlangsung mulus dan transparan ke format JSON/nilai tanpa generic rumit yang membingungkan developer baru.

Pakem menyediakan dua gaya penulisan transaksi yang sama-sama elegan dan bebas Anda pilih:

### A. Gaya 1: Direct Transaction Handle (`tx.table(...)`)

Sangat cocok untuk transaksi langsung di dalam fungsi, service layer, atau controller:

```rust

// 1. Mulai transaksi dari Request atau DatabasePool

let tx = req.begin().await?;

// 2. Lakukan operasi secara berantai tanpa tanda ampersand '&'

tx.table("accounts")

    .where_eq("id", 1)

    .decrement("balance", 50000)

    .await?;

tx.table("accounts")

    .where_eq("id", 2)

    .increment("balance", 50000)

    .await?;

// 3. Simpan perubahan secara permanen

tx.commit().await?;

```

### B. Gaya 2: Contextual Request (`req.table(...)`)

Sangat intuitif bagi developer Laravel, di mana context request secara otomatis memelihara transaksi aktif:

```rust

// 1. Buka transaksi pada level Request

req.begin().await?;

// 2. Operasi tabel langsung melalui req

req.table("accounts").await?.where_eq("id", 1).decrement("balance", 50000).await?;

req.table("accounts").await?.where_eq("id", 2).increment("balance", 50000).await?;

// 3. Selesaikan transaksi

req.commit().await?;

```

### C. Facade `DB`

Anda juga dapat menggunakan facade `DB` yang familiar:

```rust

use pakem::prelude::*;

// Menggunakan DB::begin

let tx = DB::begin(req.db()).await?;

tx.table("wallets").where_eq("id", 1).decrement("balance", 10000).await?;

tx.commit().await?;

// Atau blok eksekusi otomatis (Auto-Commit saat Ok, Auto-Rollback saat Err)

DB::transaction(req.db(), |tx| async move {

    tx.table("wallets").where_eq("id", 1).decrement("balance", 10000).await?;

    tx.table("wallets").where_eq("id", 2).increment("balance", 10000).await?;

    Ok::<(), sqlx::Error>(())

}).await?;

```

### D. Fitur Transaksi Lanjutan:

1. **Auto-Rollback on Drop**: Jika sebuah transaksi keluar dari scope fungsi tanpa pernah memanggil `.commit().await?` (misalnya karena `?` return error lebih awal), Pakem secara otomatis membatalkan (*rollback*) seluruh perubahan di background secara non-blocking!

2. **Savepoint & Partial Rollback**:

   ```rust

   let tx = req.begin().await?;

   tx.table("orders").insert([("status", "pending")]).await?;

   // Tandai titik simpan

   tx.savepoint("step_1").await?;

   // Lakukan operasi eksperimental

   tx.table("logs").insert([("action", "test")]).await?;

   // Batalkan hanya perubahan setelah savepoint

   tx.rollback_to("step_1").await?;

   tx.commit().await?;

   ```

---

## 10. Smart Declarative Soft Deletes

Pakem menyematkan dukungan **Soft Deletes** cerdas yang terintegrasi langsung dengan derive macro `#[derive(PakemModel)]`:

### A. Deklarasi Model

Cukup tambahkan field `deleted_at: Option<String>` pada struct Model Anda:

```rust

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]

#[table("products")]

pub struct Product {

    pub id: i64,

    pub name: String,

    pub price: f64,

    pub created_at: Option<String>,

    pub updated_at: Option<String>,

    pub deleted_at: Option<String>, // ✨ Otomatis mengaktifkan Soft Deletes!

}

```

> [!TIP]

> **Anti-Crash Safety**: Model yang *tidak* memiliki field `deleted_at` secara cerdas tidak akan menyisipkan klausa `WHERE deleted_at IS NULL` yang invalid, sehingga mencegah query SQL error pada tabel warisan (*legacy*).

### B. Querying dengan Filter Otomatis

Secara default, query Model atau TableQueryBuilder hanya mengambil data aktif:

```rust

// Hanya mengambil produk yang belum terhapus (deleted_at IS NULL)

let active_products = Product::query(req.db()).get().await?;

// Sertakan data yang terhapus sementara

let all_products = Product::query(req.db()).with_trashed().get().await?;

// Ambil HANYA data yang terhapus (Trash Box)

let trashed = Product::query(req.db()).only_trashed().get().await?;

```

### C. Operasi Soft Delete, Restore, dan Force Delete

```rust

// 1. Soft Delete (Mengisi deleted_at dengan waktu saat ini)

Product::query(req.db()).where_eq("id", 1).delete().await?;

// 2. Restore (Mengembalikan deleted_at menjadi NULL)

Product::query(req.db()).where_eq("id", 1).restore().await?;

// 3. Force Delete (Menghapus baris fisik secara permanen dari tabel)

Product::query(req.db()).where_eq("id", 1).force_delete().await?;

```

---

## 14. JOIN, Grup Kondisi, Subquery & `Row` Ergonomis (Phase 6)

### A. Fluent JOIN pada `QueryBuilder` & `TableQueryBuilder`

Pakem ORM mendukung `join`, `left_join`, `right_join`, `cross_join`, `join_op`, `on`, `or_on`, `on_value`, dan `join_not_deleted()` dengan auto-qualify kolom tabel utama agar tidak ambigu:

```rust
let rows = req.table("users AS u").await?
    .select("u.id, u.name, p.title AS post_title")
    .join("posts AS p", "p.user_id", "u.id")
    .on_value("p.status", "=", "published")
    .join_not_deleted()
    .left_join("profiles AS pr", "pr.user_id", "u.id")
    .where_eq("status", "active")
    .order_by_desc("id")
    .limit(20)
    .get()
    .await?;
```

> [!NOTE]
> `paginate()` pada query dengan `JOIN` otomatis menghitung `COUNT(DISTINCT <tabel>.id)` agar total halaman tidak membengkak. Untuk mutasi (`update`/`delete`), gunakan subquery `where_in_query` sebagai pengganti `JOIN`.

### B. Grup Kondisi, Pencarian Aman & `cursor_paginate`

```rust
let hasil = Post::query(req.db())
    .where_eq("status", "published")
    .where_group(|q| q.contains("title", "100%").or_contains("status", "pub"))
    .when_some(req.query_val("sort"), |q, s| q.sort_by(&s, "DESC", &["created_at", "views"]))
    .cursor_paginate("id", None, 20)
    .await?;
```

- `contains`, `starts_with`, `ends_with`, dan `search(&["title", "body"], kata)` otomatis meng-escape karakter `%`, `_`, dan `\`.
- `where_exists`, `where_in_query`, `where_has_where`, `has_count`, `scope`, `sole`, `sum_i64`, `sum_decimal`, dan `lock_for_update` tersedia langsung pada `QueryBuilder`.

### C. Pengambilan Data Ringkas dengan `Row` & `pakem::serde`

`TableQueryBuilder` mengembalikan `Row` (yang melakukan `Deref` ke `serde_json::Value` sehingga `row.get("x")` tetap kompatibel):

```rust
// Ambil per kolom dengan error yang jelas jika kolom hilang / salah tipe
let user = req.table("users").await?.where_eq("id", id).first_or_404("User").await?;
let nama = user.string("name")?;
let kode = user.text("kode_pegawai")?; // otomatis .trim() untuk CHAR(n)

// Ambil satu nilai langsung
let email = req.table("users").await?.where_eq("id", id)
    .value_string("email").await?.or_404("User")?;

// Atau langsung ke struct DTO dengan helper serde
#[derive(Deserialize)]
struct UserPegawai {
    id: i64,
    name: String,
    #[serde(deserialize_with = "pakem::serde::trim")]
    kode_pegawai: String,
}

let dto: UserPegawai = req.table("users AS u").await?
    .select("u.id, u.name, pr.kode_pegawai")
    .join("profiles AS pr", "pr.user_id", "u.id")
    .where_eq("u.id", id)
    .first_as().await?.or_404("User")?;
```

---

## 15. Native MSSQL, BLOB/Lazy, `Expr`/`Ident`, `DB::raw`, T-SQL, & Helper Gambar (Phase 7)

### A. `Model::native(req.db())` & Typed Columns (`Column::cast`)

Selain `Model::query(req.db())`, tersedia jalur eksekusi **Full Native Pool** (`MySqlPool`, `PgPool`, `SqlitePool`, `tokio-postgres` via `pg-fast`, dan **MSSQL `bb8-tiberius`** pure-Rust TDS 7.3+) pada `Model::query(req.db())` maupun `Model::native(req.db())` dengan dekode lenient untuk `u64`, `u32`, `Decimal`, `NaiveDate`, `NaiveDateTime`, `DateTime<Utc>`, `serde_json::Value`, `Vec<u8>`, serta kolom MySQL `DATE`/`TIME`/`DATETIME`/`TIMESTAMP`/`BIGINT UNSIGNED` tanpa error `sqlx::Any`:

```rust
let pegawai = Pegawai::native(req.db())
    .where_col(Pegawai::KD_PEGAWAI.cast("VARCHAR(50)").eq(kode))
    .order_col(Pegawai::ID.desc())
    .first()
    .await?;
```

- **Kolom Bertipe**: `eq`, `ne`, `gt`, `gte`, `lt`, `lte`, `like`, `is_null`, `is_not_null`, `asc`, `desc`, dan `cast("VARCHAR(50)")` (divalidasi terhadap whitelist `SqlType`: `VARCHAR`, `NVARCHAR`, `CHAR`, `INT`, `BIGINT`, `DECIMAL`, `DATE`, `DATETIME`, `DATETIME2`, `BIT`, `FLOAT`).
- **Identifier 1–4 Bagian**: Mendukung `col`, `tabel.col`, `dbo.tabel` / `dbo.tabel.col`, hingga `db.dbo.tabel.col` (khusus MSSQL), termasuk quoting `[...]`, `"..."`, dan `` `...` ``.

### B. BLOB (`Option<Vec<u8>>`) & Kolom `#[pakem(lazy)]`

Tandai kolom biner besar (seperti foto atau dokumen `VARBINARY(MAX)` / `IMAGE` / `BYTEA` / `BLOB`) dengan `#[pakem(lazy)]` agar tidak ikut di-`SELECT` pada query daftar:

```rust
#[derive(Debug, Clone, Default, Serialize, Deserialize, PakemModel)]
#[table("dbo.pegawai")]
pub struct Pegawai {
    #[primary_key]
    pub id: i64,
    pub kd_pegawai: String,
    pub nama: String,
    #[pakem(lazy)]
    pub foto: Option<Vec<u8>>, // Tidak ikut dalam SELECT bawaan
}

// Ambil satu kolom BLOB secara bertipe tanpa SQL mentah
let foto: Option<Vec<u8>> = Pegawai::native(req.db())
    .where_col(Pegawai::KD_PEGAWAI.cast("VARCHAR(50)").eq(kode))
    .value(Pegawai::FOTO)
    .await?
    .filter(|b| !b.is_empty());

// Cek ukuran byte BLOB (DATALENGTH di MSSQL / OCTET_LENGTH di PG & MySQL / LENGTH di SQLite)
let ukuran: Option<i64> = Pegawai::native(req.db())
    .where_col(Pegawai::KD_PEGAWAI.eq(kode))
    .blob_len(Pegawai::FOTO)
    .await?;
```

Untuk hasil dinamis `Row` (`req.table(...)` atau `DB::raw`), gunakan:
- `row.bytes("foto")?` (`Result<Vec<u8>, sqlx::Error>`) — otomatis mendecode baik array byte JSON maupun string Base64 (termasuk dari `mssql_adapter::try_row_to_json`).
- `row.opt_bytes("foto")?` (`Result<Option<Vec<u8>>, sqlx::Error>`).
- `row.base64("foto")?` (`Result<String, sqlx::Error>`).

### C. Ekspresi Aman (`Expr`) & `string_agg`

Gunakan builder ekspresi `pakem::prelude::*` (`col`, `val`, `cast`, `rtrim`, `ltrim`, `trim`, `upper`, `lower`, `coalesce`, `len`, `substr`, `concat`, `string_agg`):

```rust
let laporan = Pegawai::query(req.db())
    .select_expr(string_agg(Pegawai::NAMA, ", "), Some("daftar_nama"))
    .group_by("dept")
    .get()
    .await?;
// MSSQL/Postgres: STRING_AGG(pegawai.nama, ?) AS [daftar_nama] / "daftar_nama"
// MySQL: GROUP_CONCAT(pegawai.nama SEPARATOR ?)
// SQLite: GROUP_CONCAT(pegawai.nama, ?)
```

### D. Query Mentah Berparameter (`DB::raw`, `DB::exec`, `DB::proc`) & `TableQueryBuilder` Lanjutan

Jika membutuhkan SQL mentah, **jangan merakit SQL dengan `format!`**. `DB::raw` dan `DB::exec` menerima `&str` / `String` berparameter (`?`) dan otomatis mengonversi placeholder `?` menjadi `@P1, @P2` (MSSQL) atau `$1, $2` (PostgreSQL) **hanya di luar** literal string `'...'`, identifier kutip, dan komentar `--` / `/* ... */`:

```rust
// SELECT multi-baris, 1 baris, DTO, atau skalar (termasuk BLOB)
let rows = DB::raw(req.db(), "SELECT TOP 10 kd_pegawai, nama FROM dbo.pegawai WHERE dept = ?", ["IT"])
    .get().await?;
let nama = DB::raw(req.db(), "SELECT nama FROM dbo.pegawai WHERE kd_pegawai = ?", [kode])
    .value_string().await?;
let total = DB::raw(req.db(), "SELECT COUNT(*) FROM dbo.pegawai", ())
    .value_int().await?;
let foto = DB::raw(req.db(), "SELECT foto FROM dbo.pegawai WHERE kd_pegawai = ?", [kode])
    .value_bytes().await?;

// Mutasi berparameter
let affected = DB::exec(req.db(), "UPDATE dbo.pegawai SET nama = ? WHERE kd_pegawai = ?", [nama_baru, kode]).await?;

// Stored Procedure
let hasil_sp = DB::proc(req.db(), "dbo.sp_rekap_gaji", [2026i64, 12i64]).await?;
```

> [!IMPORTANT]
> `mssql_adapter::query_first` dan `query_first_params` kini berstatus `#[deprecated(note = "gunakan DB::raw")]`. Selalu gunakan `Model::native`, `Model::query`, atau `DB::raw` berparameter.

Pada `req.table(...)` / `TableQueryBuilder`, tersedia juga:
- Multi-kolom `.order_by(col, dir)` (berantai tanpa menimpa urutan sebelumnya).
- `.where_op`, `.or_where`, `.or_where_eq`, `.or_where_ne`, `.or_where_like`, `.or_where_gt`, `.or_where_gte`, `.or_where_lt`, `.or_where_lte`, `.or_where_null`, `.or_where_not_null`, `.or_where_group(|g| ...)`, `.where_raw(sql, binds)`, `.or_where_raw(sql, binds)`, serta `.where_date` / `.where_year` / `.where_month` (dan varian `.or_where_*`).
- Pada **MSSQL (SQL Server 2012+)**: `.limit(n)` otomatis menghasilkan `SELECT TOP (n) ...` (dan `ORDER BY (SELECT NULL) OFFSET ... ROWS FETCH NEXT ... ROWS ONLY` saat memakai `.offset(...)`), dan filter `TableQueryBuilder` menerima `V: Into<Value>` agar string numerik (seperti `"123456"`) tetap di-bind sebagai `NVARCHAR` tanpa memicu error `8114` (`nvarchar` to `bigint`).

### E. Fitur T-SQL (`top`, `table_hint`, `with_cte`, `outer_apply_sub`, `cross_apply_sub`)

```rust
let sub_aktif = Pegawai::query(req.db()).where_eq("is_active", true);
let sub_terbaru = Absensi::query(req.db()).top(1).order_col(Absensi::ID.desc());

let data = Pegawai::query(req.db())
    .with_cte("pegawai_aktif", sub_aktif)
    .table_hint("NOLOCK") // Whitelist: NOLOCK, READPAST, UPDLOCK, ROWLOCK, HOLDLOCK, NOWAIT
    .outer_apply_sub(sub_terbaru, "absen_terakhir")
    .top(25)
    .get()
    .await?;
```

### F. Helper Gambar & Penerimaan `preview_avatar`

Crate `pakem` menyediakan helper media di `pakem::prelude::*` (`sniff_mime`, `data_url`, `strip_ole_header` untuk memotong header OLE warisan Delphi/VB/Access) serta `req.image(bytes)` yang otomatis mengisi header `Content-Type`, `ETag`, dan `Cache-Control`:

```rust
pub async fn preview_avatar(req: Request) -> PakemResult {
    let identifier = req.query_val("identifier").unwrap_or_default();
    let identifier = identifier.trim();
    if identifier.is_empty() {
        return req.ok(json!({ "found": false, "name": null, "avatar_data_url": null }));
    }

    let Some(user) = User::find_by_identifier(req.db(), identifier).await? else {
        return req.ok(json!({ "found": false, "name": null, "avatar_data_url": null }));
    };

    let kode = user.kode_pegawai.trim();
    let foto: Option<Vec<u8>> = if kode.is_empty() {
        None
    } else {
        Pegawai::native(req.db())
            .where_col(Pegawai::KD_PEGAWAI.cast("VARCHAR(50)").eq(kode))
            .value(Pegawai::FOTO)
            .await?
            .filter(|b| !b.is_empty())
    };

    req.ok(json!({
        "found": true,
        "name": user.name,
        "avatar_data_url": foto.map(|b| data_url(&b)),
    }))
}

// Atau langsung sajikan sebagai response gambar biner dengan ETag & Cache-Control:
pub async fn avatar_image(req: Request) -> PakemResult {
    let kode = req.query_val("kode").unwrap_or_default();
    let Some(bytes) = Pegawai::native(req.db())
        .where_col(Pegawai::KD_PEGAWAI.eq(kode.trim()))
        .value(Pegawai::FOTO)
        .await?
        .filter(|b| !b.is_empty())
    else {
        return req.not_found("Foto tidak ditemukan");
    };
    req.image(bytes)
}
```

---

## Helper Query & Koleksi (Phase 10)

Untuk pencarian banyak kolom yang aman dari wildcard dan injeksi SQL, penomoran dokumen aman konkurensi, serta agregasi `Vec<Row>` tanpa closure:
- **`Search` & `where_search`**: `qb.where_search(Search::new(term).columns(["..."]).related(...))`
- **`RowsExt`**: `rows.next_number("nomor_urut")`, `rows.pluck_str("kode")`, `rows.sum_decimal("nilai")`, `rows.group_by("kategori")`
- **`Number`**: `Number::format("spj", "{seq:04}/SPJ/{bulan_romawi}/{tahun}").await?`
- Selengkapnya lihat [Buku Resep Pakem](./recipes.md) dan [Kamus Rust & Cheat Sheet](./kamus_dan_cheat_sheet.md).

---

### Navigasi Modul:

- **Sebelumnya**: [Modul 03: Controller & Request](./03_controller_dan_request.md) 

- **Berikutnya**: [Modul 05: Blade Template Engine](./05_blade_template_engine.md) ➔

- **Kembali ke**: [Daftar Isi Dokumentasi](./README.md)

