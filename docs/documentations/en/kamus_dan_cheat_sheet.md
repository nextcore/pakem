# 📚 Rust Dictionary & Cheat Sheet: From PHP / JS to Pakem

> 🌐 **Language / Bahasa:** [Bahasa Indonesia](../kamus_dan_cheat_sheet.md) · [English](./kamus_dan_cheat_sheet.md)

---

## 1. "Rust for PHP & JS Developers" Dictionary

| Rust | Meaning | PHP | JavaScript |
| --- | --- | --- | --- |
| `let x = 5;` / `let mut x` | Immutable / mutable variable | `$x = 5;` | `const` / `let` |
| `&str` / `String` | Borrowed string slice / owned string | `string` | `string` |
| `Vec<T>` | Ordered list | `array` | `Array` |
| `Option`: `Some(x)` / `None` | Present or absent (replaces `null`) | `?T`, `??` | `?.`, `??` |
| `Result`: `Ok(x)` / `Err(e)` | Success or failure | exception | `try/catch` |
| `if let Some(x) = a { }` | Run block if present | `isset($a)` | `a != null` |
| `\|x\| x + 1` | Anonymous function (closure) | `fn($x) => $x + 1` | `x => x + 1` |
| `.iter().filter().map().collect()` | Collection pipeline | `array_filter`, `array_map` | `.filter().map()` |
| `.clone()` | Explicit deep/value copy | Automatic copy-on-write | `structuredClone` |
| `.into()` | Convert into target type | Type cast | None |
| `format!("{}-{}", a, b)` | String interpolation | `"{$a}-{$b}"` | `` `${a}-${b}` `` |
| `?` | Early return on error | Automatic `throw` | `await` + `throw` |
| `::` | Type or module namespace | `Class::method()` | `Class.method()` |
| `<T>` | Generic type parameter | `@template` | `Array<T>` (TypeScript) |
| `&` | Borrow by reference (read-only) | Reference | None |

---

## 2. "From PHP / JS to Pakem" Cheat Sheet

| PHP / JS | Pakem | Notes |
| --- | --- | --- |
| Array/schema validation (`$rules = [...]` / Zod) | `#[request]` + `#[rules("...")]` on struct | Auto HTTP 422 JSON (API) / redirect with flash (web) |
| Query `findOrFail($id)` | `post: Post` parameter on `#[get("/{post}")]` | Automatic 404 when missing |
| Paginated query (`WHERE ... LIMIT/OFFSET`) | `Post::query(db()).where_eq("status", "a").paginate(page, per_page)` | `Page` caps `per_page` safely |
| `DateTime::createFromFormat('d/m/Y', $s)` | `date_iso(s)` / `parse_date(s)` | `parse_date` is strict (`Option`), `date_iso` is lenient |
| Text slugify (`strtolower(preg_replace(...))`) | `slug(s)` | Folds Latin accents to ASCII lowercase |
| `number_format($n, 0, ',', '.')` | `thousands(n)` or `rupiah(n)` | Indonesian dot separators by default |
| `PDO::beginTransaction()` / `commit()` | `#[transactional]` on `#[service]` method | Supports nested savepoints automatically |
| REST resource route group | `#[controller("/posts")]` | Routes declared directly with `#[get]`, `#[post]`, etc. |
| `http_response_code(404); exit;` | Return `Option` (`None` → 404) or `AppError::NotFound(...)` | No exceptions |
| Multi-column `LIKE '%...%'` + `EXISTS` | `qb.where_search(Search::new(q).columns([...]))` | Auto-escapes `%`/`_`, supports `.related(...)` |
| `sequences` table + `SELECT ... FOR UPDATE` | `Number::format("spj", "{seq:04}/SPJ/{bulan_romawi}/{tahun}").await?` | Atomic upsert across SQLite/PgSQL/MySQL/MSSQL |
| `array_column($rows, 'kode')` | `rows.pluck_str("kode")` | Via `RowsExt` without closures |
