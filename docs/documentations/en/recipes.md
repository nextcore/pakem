# 📖 Pakem Cookbook (PHP / Laravel · JavaScript · Pakem)

> 🌐 **Language / Bahasa:** [Bahasa Indonesia](../recipes.md) · [English](./recipes.md)

This cookbook pairs 12 common real-world application tasks across **PHP / Laravel**, **JavaScript**, and **Pakem**. Every `rust` snippet below is verified by `cargo test --doc`.

---

## Recipe 01: Next sequence number from query rows
**Need:** Extract the largest number from a formatted column (e.g. `"SPJ-0012"`) and add 1.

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
> ⚠️ **Note:** For concurrent document numbers, use **Recipe 02 (`Number`)** instead of `next_number`.

---

## Recipe 02: Concurrency-safe automatic document numbering
**Need:** Generate formatted document numbers (`"0012/SPJ/XII/2026"`) without duplicates under concurrent requests.

**PHP / Laravel:**
```php
$nomor = DB::transaction(fn() => /* lockForUpdate on sequences table */);
```

**JavaScript:**
```js
// Typically uses an atomic upsert / row lock inside a SQL transaction
```

**Pakem:**
```rust
use chrono::NaiveDate;
use pakem::prelude::*;

let tgl = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
let nomor = render_pattern("{seq:04}/SPJ/{bulan_romawi}/{tahun}", 12, tgl).unwrap();
assert_eq!(nomor, "0012/SPJ/XII/2026");
// Inside an async handler/service with database context:
// let nomor = Number::format("spj", "{seq:04}/SPJ/{bulan_romawi}/{tahun}").await?;
```

---

## Recipe 03: Multi-column & detail-table search
**Need:** Search one keyword across header columns, joined tables, and `EXISTS` detail subqueries.

**PHP / Laravel:**
```php
$q->where(fn($q) => $q->whereAny(['h.no_spj', 'h.nama_spj', 's.nama_detail'], 'like', "%$term%")
    ->orWhereExists(fn($sub) => /* ... */));
```

**JavaScript (Knex):**
```js
qb.where(function () {
  cols.forEach(c => this.orWhere(c, 'like', `%${term}%`));
});
```

**Pakem:**
```rust
use pakem::prelude::*;

let search = Search::new("obat")
    .columns(["h.no_spj", "h.nama_spj", "s.nama_detail"])
    .related("dbo.ap_spj_detail AS d", "d.no_spj", "h.no_spj", ["d.no_faktur", "d.nota_beli"]);
let _ = search;
```

---

## Recipe 04: Convert `31/12/2026` to ISO `2026-12-31`
**Need:** Convert `dd/mm/yyyy` input to `yyyy-mm-dd` while rejecting invalid calendar dates.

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
assert!(parse_date("31/02/2026").is_none());
```

---

## Recipe 05: Format Rupiah & Indonesian currency words (`terbilang`)
**Need:** Format currency amounts as `"Rp 1.500.000"` and spell them out for receipts.

**PHP / Laravel:**
```php
$rp = 'Rp ' . number_format($amount, 0, ',', '.');
```

**JavaScript:**
```js
const rp = 'Rp ' + new Intl.NumberFormat('id-ID').format(amount);
```

**Pakem:**
```rust
use pakem::prelude::*;

assert_eq!(rupiah(1_500_000), "Rp 1.500.000");
assert_eq!(terbilang_rupiah(1500), "seribu lima ratus rupiah");
```

---

## Recipe 06: Parse Indonesian & international decimals
**Need:** Parse `"1.234,56"` or `"1,234.56"` into exact `Decimal` without floating-point drift.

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

## Recipe 07: Emoji-safe text truncation, masking & slugs
**Need:** Truncate strings by Unicode characters, mask IDs, and generate URL slugs.

**PHP / Laravel:**
```php
$short = Str::limit($text, 10);
$mask  = Str::mask($id, '*', 0, -4);
$slug  = Str::slug($title);
```

**JavaScript:**
```js
const short = [...text].length > 10 ? [...text].slice(0, 10).join('') + '...' : text;
const mask  = '*'.repeat(Math.max(0, id.length - 4)) + id.slice(-4);
```

**Pakem:**
```rust
use pakem::prelude::*;

assert_eq!(limit("Halo Dunia 😀😀", 10), "Halo Dunia...");
assert_eq!(mask("3201234567890001", 4), "************0001");
assert_eq!(slug("Laporan SPJ Bulan Desember!"), "laporan-spj-bulan-desember");
```

---

## Recipe 08: Extract digits & left-pad codes
**Need:** Strip non-digits or zero-pad sequence integers.

**PHP / Laravel:**
```php
$digit = preg_replace('/\D/', '', $code);
$pad   = str_pad((string) $n, 4, '0', STR_PAD_LEFT);
```

**JavaScript:**
```js
const digit = code.replace(/\D/g, '');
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

## Recipe 09: Pluck a column & sum exact `Decimal` values
**Need:** Collect non-null strings from rows or compute exact monetary totals.

**PHP / Laravel:**
```php
$codes = $rows->pluck('kode')->filter()->values();
$total = $rows->sum('nilai');
```

**JavaScript:**
```js
const codes = rows.map(r => r.kode).filter(Boolean);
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

## Recipe 10: Group and index rows by key
**Need:** Group rows by category or build a lookup map by key.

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

## Recipe 11: Indonesian long dates & WIB/WITA/WIT time zones
**Need:** Format `"Kamis, 31 Desember 2026"` and read local time in WIB, WITA, or WIT.

**PHP / Laravel:**
```php
$text = $date->locale('id')->isoFormat('dddd, D MMMM YYYY');
$wib  = now('Asia/Jakarta');
```

**JavaScript:**
```js
const text = new Intl.DateTimeFormat('id-ID', { dateStyle: 'full' }).format(date);
```

**Pakem:**
```rust
use chrono::NaiveDate;
use pakem::prelude::*;

let d = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
assert_eq!(date_long(d), "Kamis, 31 Desember 2026");
let _wib = now_in(Zone::Wib);
let _today = today();
```

---

## Recipe 12: Declarative validation & automatic transactions
**Need:** Validate incoming payloads and wrap database writes in an automatic transaction.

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
```
