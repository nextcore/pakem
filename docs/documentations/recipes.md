# 📖 Buku Resep Pakem (PHP / Laravel · JavaScript · Pakem)

> 🌐 **Language / Bahasa:** [Bahasa Indonesia](./recipes.md) · [English](./en/recipes.md)

Halaman ini berisi 12 resep paling umum dari kode aplikasi nyata, lengkap dengan padanan **PHP/Laravel**, **JavaScript**, dan **Pakem**. Seluruh contoh `rust` di bawah diuji langsung dengan `cargo test --doc`.

---

## Resep 01: Mencari nomor urut berikutnya dari hasil query
**Kebutuhan:** Mengambil angka terbesar dari kolom teks bernomor (mis. `"SPJ-0012"`) lalu menambah 1.

**PHP / Laravel:**
```php
$next = $rows->pluck('nomor_urut')
    ->map(fn($s) => (int) preg_replace('/\D/', '', $s))
    ->max() + 1;
```

**JavaScript:**
```js
const next = Math.max(0, ...rows.map(r => parseInt(String(r.nomor_urut ?? '').replace(/\D/g, ''), 10) || 0)) + 1;
```

**Pakem:**
```rust
use pakem::prelude::*;
use pakem_orm::Row;
use serde_json::json;

let rows = vec![
    Row::from(json!({"nomor_urut": "SPJ-0005"})),
    Row::from(json!({"nomor_urut": "SPJ-0012"})),
];
let nomor = rows.next_number("nomor_urut");
assert_eq!(nomor, 13);
```
> ⚠️ **Catatan:** Untuk **nomor dokumen resmi** yang disimpan bersamaan oleh banyak pengguna, gunakan **Resep 02 (`Number`)** agar bebas nomor kembar.

---

## Resep 02: Nomor dokumen otomatis aman konkurensi
**Kebutuhan:** Membuat nomor dokumen berformat seperti `"0012/SPJ/XII/2026"` tanpa duplikat saat banyak pengguna menyimpan bersamaan.

**PHP / Laravel:**
```php
$nomor = DB::transaction(fn() => /* lockForUpdate pada tabel sequences */);
```

**JavaScript:**
```js
// Biasanya memanggil stored procedure / row lock di transaksi SQL
```

**Pakem:**
```rust
use chrono::NaiveDate;
use pakem::prelude::*;

let tgl = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
let nomor = render_pattern("{seq:04}/SPJ/{bulan_romawi}/{tahun}", 12, tgl).unwrap();
assert_eq!(nomor, "0012/SPJ/XII/2026");
// Di dalam handler/service async dengan database:
// let nomor = Number::format("spj", "{seq:04}/SPJ/{bulan_romawi}/{tahun}").await?;
```

---

## Resep 03: Cari satu kata di banyak kolom & tabel detail
**Kebutuhan:** Mencari satu kata kunci di beberapa kolom header, tabel join, serta subkueri `EXISTS` tanpa menulis `where_raw` berulang-ulang.

**PHP / Laravel:**
```php
$q->where(fn($q) => $q->whereAny(['h.no_spj', 'h.nama_spj', 's.nama_detail'], 'like', "%$kata%")
    ->orWhereExists(fn($sub) => /* ... */));
```

**JavaScript (Knex):**
```js
qb.where(function () {
  cols.forEach(c => this.orWhere(c, 'like', `%${kata}%`));
});
```

**Pakem:**
```rust
use pakem::prelude::*;

let search = Search::new("obat")
    .columns(["h.no_spj", "h.nama_spj", "s.nama_detail"])
    .related("dbo.ap_spj_detail AS d", "d.no_spj", "h.no_spj", ["d.no_faktur", "d.nota_beli"]);
let _ = search;
// Pemakaian di QueryBuilder:
// let rows = req.table("dbo.ap_spj_header AS h").await?.where_search(search).get().await?;
```
> **Mengapa begini:** Karakter `%`, `_`, dan `\` di-escape otomatis, kata kosong tidak menambah kondisi apa pun, dan PostgreSQL otomatis memakai `ILIKE`.

---

## Resep 04: Ubah format tanggal `31/12/2026` menjadi ISO `2026-12-31`
**Kebutuhan:** Mengonversi input tanggal Indonesia (`dd/mm/yyyy`) ke format database (`yyyy-mm-dd`) dengan validasi tanggal kalender.

**PHP / Laravel:**
```php
$iso = Carbon::createFromFormat('d/m/Y', $raw)->format('Y-m-d');
```

**JavaScript:**
```js
const [d, m, y] = raw.split(/[\/-]/);
const iso = `${y}-${m}-${d}`;
```

**Pakem:**
```rust
use pakem::prelude::*;

assert_eq!(date_iso("31/12/2026"), "2026-12-31");
assert!(parse_date("31/02/2026").is_none()); // tanggal tidak valid ditolak
```

---

## Resep 05: Format Rupiah & terbilang untuk kwitansi
**Kebutuhan:** Menampilkan angka nominal dalam format `"Rp 1.500.000"` dan ejaan kata `"satu juta lima ratus ribu rupiah"`.

**PHP / Laravel:**
```php
$rp = 'Rp ' . number_format($nilai, 0, ',', '.');
```

**JavaScript:**
```js
const rp = 'Rp ' + new Intl.NumberFormat('id-ID').format(nilai);
```

**Pakem:**
```rust
use pakem::prelude::*;

assert_eq!(rupiah(1_500_000), "Rp 1.500.000");
assert_eq!(terbilang_rupiah(1500), "seribu lima ratus rupiah");
```

---

## Resep 06: Parse angka desimal format Indonesia (`1.234,56`)
**Kebutuhan:** Mengubah string angka bertitik ribuan dan koma desimal menjadi tipe desimal eksak (`Decimal`, tanpa galat *floating-point*).

**PHP / Laravel:**
```php
$val = (float) str_replace(['.', ','], ['', '.'], $raw);
```

**JavaScript:**
```js
const val = Number(raw.replaceAll('.', '').replace(',', '.'));
```

**Pakem:**
```rust
use pakem::prelude::*;
use rust_decimal_macros::dec;

assert_eq!(parse_decimal_id("1.234,56"), Some(dec!(1234.56)));
assert_eq!(parse_decimal("1,234.56"), Some(dec!(1234.56)));
```

---

## Resep 07: Potong teks aman emoji, samarkan NIK, & buat slug URL
**Kebutuhan:** Memendekkan teks yang mungkin berisi emoji, menyamarkan nomor identitas, atau membentuk slug URL.

**PHP / Laravel:**
```php
$pendek = Str::limit($teks, 10);
$mask   = Str::mask($nik, '*', 0, -4);
$slug   = Str::slug($judul);
```

**JavaScript:**
```js
const pendek = [...teks].length > 10 ? [...teks].slice(0, 10).join('') + '...' : teks;
const mask   = '*'.repeat(Math.max(0, nik.length - 4)) + nik.slice(-4);
```

**Pakem:**
```rust
use pakem::prelude::*;

assert_eq!(limit("Halo Dunia 😀😀", 10), "Halo Dunia...");
assert_eq!(mask("3201234567890001", 4), "************0001");
assert_eq!(slug("Laporan SPJ Bulan Desember!"), "laporan-spj-bulan-desember");
```

---

## Resep 08: Ekstrak digit & kode nol di kiri (`0012`)
**Kebutuhan:** Mengambil hanya angka dari string kotor atau menambahkan padding nol di sebelah kiri.

**PHP / Laravel:**
```php
$digit = preg_replace('/\D/', '', $kode);
$pad   = str_pad((string) $n, 4, '0', STR_PAD_LEFT);
```

**JavaScript:**
```js
const digit = kode.replace(/\D/g, '');
const pad   = String(n).padStart(4, '0');
```

**Pakem:**
```rust
use pakem::prelude::*;

assert_eq!(digits("SPJ-0012"), "0012");
assert_eq!(first_number("001/SPJ/2026"), Some(1));
assert_eq!(pad_left(12, 4), "0012");
```

---

## Resep 09: Ambil satu kolom (`pluck`) & jumlahkan nilai (`sum_decimal`)
**Kebutuhan:** Mengambil daftar nilai dari satu kolom hasil query atau menjumlahkan total nominal secara eksak.

**PHP / Laravel:**
```php
$kode  = $rows->pluck('kode')->filter()->values();
$total = $rows->sum('nilai');
```

**JavaScript:**
```js
const kode  = rows.map(r => r.kode).filter(Boolean);
const total = rows.reduce((acc, r) => acc + Number(r.nilai || 0), 0);
```

**Pakem:**
```rust
use pakem::prelude::*;
use pakem_orm::Row;
use rust_decimal_macros::dec;
use serde_json::json;

let rows = vec![
    Row::from(json!({"kode": "K1", "nilai": "1250.50"})),
    Row::from(json!({"kode": "K2", "nilai": 249.50})),
];
assert_eq!(rows.pluck_str("kode"), vec!["K1", "K2"]);
assert_eq!(rows.sum_decimal("nilai"), dec!(1500.00));
```

---

## Resep 10: Kelompokkan & indeks baris per kategori (`group_by`, `key_by`)
**Kebutuhan:** Mengelompokkan daftar baris berdasarkan kolom kategori atau memetakan baris berdasarkan kode unik.

**PHP / Laravel:**
```php
$grouped = $rows->groupBy('kategori');
$keyed   = $rows->keyBy('kode');
```

**JavaScript:**
```js
const grouped = Object.groupBy(rows, r => r.kategori);
const keyed   = Object.fromEntries(rows.map(r => [r.kode, r]));
```

**Pakem:**
```rust
use pakem::prelude::*;
use pakem_orm::Row;
use serde_json::json;

let rows = vec![
    Row::from(json!({"kode": "A1", "kategori": "Obat"})),
    Row::from(json!({"kode": "A2", "kategori": "Obat"})),
];
assert_eq!(rows.group_by("kategori").get("Obat").map(Vec::len), Some(2));
assert_eq!(rows.key_by("kode").get("A1").and_then(|r| r.opt_str("kategori")), Some("Obat"));
```

---

## Resep 11: Format tanggal panjang & zona waktu Indonesia (WIB/WITA/WIT)
**Kebutuhan:** Menampilkan tanggal lengkap berbahasa Indonesia (`"Kamis, 31 Desember 2026"`) dan membaca jam lokal WIB/WITA/WIT.

**PHP / Laravel:**
```php
$teks = $tgl->locale('id')->isoFormat('dddd, D MMMM YYYY');
$wib  = now('Asia/Jakarta');
```

**JavaScript:**
```js
const teks = new Intl.DateTimeFormat('id-ID', { dateStyle: 'full' }).format(tgl);
```

**Pakem:**
```rust
use chrono::NaiveDate;
use pakem::prelude::*;

let d = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
assert_eq!(date_long(d), "Kamis, 31 Desember 2026");
let _wib = now_in(Zone::Wib);
let _hari_ini = today();
```

---

## Resep 12: Validasi deklaratif & transaksi otomatis di Service
**Kebutuhan:** Memvalidasi form input serta menjalankan transaksi database dengan rollback otomatis jika gagal.

**PHP / Laravel:**
```php
$data = $request->validate(['title' => 'required|min:5']);
DB::transaction(fn() => Post::create($data));
```

**JavaScript:**
```js
const data = schema.parse(req.body);
await db.transaction(tx => tx.insert(posts).values(data));
```

**Pakem:**
```rust
use pakem::prelude::*;

#[request]
pub struct CreatePost {
    #[rules("required|min:5")]
    pub title: String,
}
// Di service:
// #[service]
// impl PostService {
//     #[transactional]
//     #[audit("post.publish")]
//     pub async fn publish(form: CreatePost) -> Reply { ... }
// }
```
