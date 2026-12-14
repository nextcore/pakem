//! Layanan penomoran otomatis aman konkurensi (`Number`) dan parser pola nomor dokumen.
//!
//! Menggunakan tabel `pakem_sequences(name, scope, last_value, updated_at)` dengan
//! pembaruan atomik per backend (SQLite, PostgreSQL, MySQL, SQL Server).
//!
//! > **Perilaku Transaksi & Konkurensi:**
//! > - Bila dipanggil di dalam `#[transactional]`, `Number` memakai transaksi aktif:
//! >   *rollback* ikut membatalkan kenaikan nomor (tidak ada celah), namun baris penghitung
//! >   terkunci sampai *commit*. Panggil `Number` sedekat mungkin dengan akhir transaksi.
//! > - Bila dipanggil di luar transaksi, nomor langsung permanen dan *rollback* bisnis
//! >   dapat meninggalkan celah nomor.
//!
//! English: Concurrency-safe automatic document numbering (`Number`) and pure pattern renderer.

use super::date::today;
use super::text::pad_left;
use crate::core::error::AppError;
use crate::core::runtime::db;
use crate::core::service_tx::current_tx;
use crate::database::connection::DatabasePool;
use chrono::{Datelike, NaiveDate};
use std::fmt;

/// Kesalahan pada parser atau layanan penomoran [`Number`].
///
/// English: Error returned by [`render_pattern`] or [`Number`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumberError {
    /// Kurung kurawal `{` atau `}` tidak berpasangan.
    UnbalancedBraces,
    /// Token di dalam `{...}` tidak dikenali.
    UnknownToken(String),
    /// Lebar padding `{seq:0N}` tidak valid.
    InvalidWidth(String),
}

impl fmt::Display for NumberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NumberError::UnbalancedBraces => {
                write!(f, "Tanda kurung kurawal pada pola nomor tidak seimbang")
            }
            NumberError::UnknownToken(tok) => {
                write!(f, "Token pola nomor tidak dikenal: `{{{}}}`", tok)
            }
            NumberError::InvalidWidth(raw) => {
                write!(f, "Lebar angka `seq` tidak valid: `{}`", raw)
            }
        }
    }
}

impl std::error::Error for NumberError {}

impl From<NumberError> for AppError {
    fn from(err: NumberError) -> Self {
        AppError::BadRequest(err.to_string())
    }
}

/// Konversi nomor bulan (`1..=12`) ke angka Romawi (`"I"` .. `"XII"`).
///
/// English: Convert month number `1..=12` to Roman numeral.
///
/// ```
/// use pakem::helpers::numbering::roman_month;
/// assert_eq!(roman_month(1), "I");
/// assert_eq!(roman_month(12), "XII");
/// ```
pub fn roman_month(bulan: u32) -> &'static str {
    match bulan {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        5 => "V",
        6 => "VI",
        7 => "VII",
        8 => "VIII",
        9 => "IX",
        10 => "X",
        11 => "XI",
        12 => "XII",
        _ => "",
    }
}

/// Turunkan scope reset otomatis dari token pada pola nomor:
/// - Mengandung `{bulan}` / `{bulan_romawi}` → bulanan (`"YYYY-MM"`)
/// - Mengandung `{tahun}` / `{tahun2}` → tahunan (`"YYYY"`)
/// - Selainnya → `""` (satu deret selamanya)
///
/// English: Derive sequence reset scope (`""`, `"YYYY"`, or `"YYYY-MM"`) from pattern tokens.
pub fn scope_from_pattern(pola: &str, tanggal: NaiveDate) -> Result<String, NumberError> {
    let mut has_year = false;
    let mut has_month = false;
    let chars: Vec<char> = pola.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '{' => {
                if i + 1 < chars.len() && chars[i + 1] == '{' {
                    i += 2;
                    continue;
                }
                let start = i + 1;
                let mut end = start;
                while end < chars.len() && chars[end] != '}' {
                    if chars[end] == '{' {
                        return Err(NumberError::UnbalancedBraces);
                    }
                    end += 1;
                }
                if end >= chars.len() {
                    return Err(NumberError::UnbalancedBraces);
                }
                let token: String = chars[start..end].iter().collect();
                match token.as_str() {
                    "bulan" | "bulan_romawi" => has_month = true,
                    "tahun" | "tahun2" => has_year = true,
                    "hari" | "seq" => {}
                    other if other.starts_with("seq:") => {
                        let width_str = &other[4..];
                        if width_str.is_empty() || width_str.parse::<usize>().is_err() {
                            return Err(NumberError::InvalidWidth(width_str.to_string()));
                        }
                    }
                    other => return Err(NumberError::UnknownToken(other.to_string())),
                }
                i = end + 1;
            }
            '}' => {
                if i + 1 < chars.len() && chars[i + 1] == '}' {
                    i += 2;
                    continue;
                }
                return Err(NumberError::UnbalancedBraces);
            }
            _ => i += 1,
        }
    }

    if has_month {
        Ok(format!("{:04}-{:02}", tanggal.year(), tanggal.month()))
    } else if has_year {
        Ok(format!("{:04}", tanggal.year()))
    } else {
        Ok(String::new())
    }
}

/// Render pola nomor dokumen secara murni tanpa database.
/// Mendukung `{seq}`, `{seq:04}`, `{tahun}`, `{tahun2}`, `{bulan}`, `{bulan_romawi}`, `{hari}`,
/// serta `{{` dan `}}` untuk kurung literal.
///
/// English: Pure document number pattern renderer supporting `{seq}`, `{seq:04}`, date tokens, and `{{`/`}}` escapes.
///
/// ```
/// use chrono::NaiveDate;
/// use pakem::helpers::numbering::render_pattern;
///
/// let tgl = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
/// let out = render_pattern("{seq:04}/SPJ/{bulan_romawi}/{tahun}", 12, tgl).unwrap();
/// assert_eq!(out, "0012/SPJ/XII/2026");
/// ```
pub fn render_pattern(pola: &str, seq: i64, tanggal: NaiveDate) -> Result<String, NumberError> {
    let mut out = String::with_capacity(pola.len() + 16);
    let chars: Vec<char> = pola.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '{' => {
                if i + 1 < chars.len() && chars[i + 1] == '{' {
                    out.push('{');
                    i += 2;
                    continue;
                }
                let start = i + 1;
                let mut end = start;
                while end < chars.len() && chars[end] != '}' {
                    if chars[end] == '{' {
                        return Err(NumberError::UnbalancedBraces);
                    }
                    end += 1;
                }
                if end >= chars.len() {
                    return Err(NumberError::UnbalancedBraces);
                }
                let token: String = chars[start..end].iter().collect();
                match token.as_str() {
                    "seq" => out.push_str(&seq.to_string()),
                    other if other.starts_with("seq:") => {
                        let width_str = &other[4..];
                        let width: usize = width_str
                            .parse()
                            .map_err(|_| NumberError::InvalidWidth(width_str.to_string()))?;
                        out.push_str(&pad_left(seq, width));
                    }
                    "tahun" => out.push_str(&format!("{:04}", tanggal.year())),
                    "tahun2" => out.push_str(&format!("{:02}", tanggal.year().rem_euclid(100))),
                    "bulan" => out.push_str(&format!("{:02}", tanggal.month())),
                    "bulan_romawi" => out.push_str(roman_month(tanggal.month())),
                    "hari" => out.push_str(&format!("{:02}", tanggal.day())),
                    other => return Err(NumberError::UnknownToken(other.to_string())),
                }
                i = end + 1;
            }
            '}' => {
                if i + 1 < chars.len() && chars[i + 1] == '}' {
                    out.push('}');
                    i += 2;
                    continue;
                }
                return Err(NumberError::UnbalancedBraces);
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }

    Ok(out)
}

/// Layanan penomoran otomatis aman konkurensi berbasis tabel `pakem_sequences`.
///
/// English: Concurrency-safe sequence numbering service backed by `pakem_sequences`.
pub struct Number;

impl Number {
    /// Pastikan tabel `pakem_sequences` sudah dibuat pada koneksi ambient (`db()`).
    pub async fn ensure_table() -> Result<(), AppError> {
        if let Some(tx) = current_tx() {
            tx.ensure_sequences_table().await?;
            return Ok(());
        }
        let pool = db()?;
        Self::ensure_table_on(&pool).await
    }

    /// Pastikan tabel `pakem_sequences` sudah dibuat pada `pool` tertentu.
    pub async fn ensure_table_on(pool: &DatabasePool) -> Result<(), AppError> {
        let tx = pool.begin_transaction().await?;
        tx.ensure_sequences_table().await?;
        tx.commit().await?;
        Ok(())
    }

    /// Ambil nomor urut berikutnya dengan scope kosong (satu deret selamanya) memakai konteks ambient.
    pub async fn next(name: &str) -> Result<i64, AppError> {
        Self::next_scoped(name, "").await
    }

    /// Ambil nomor urut berikutnya pada `scope` tertentu memakai konteks ambient.
    pub async fn next_scoped(name: &str, scope: &str) -> Result<i64, AppError> {
        if let Some(tx) = current_tx() {
            return Ok(tx.next_sequence(name, scope).await?);
        }
        let pool = db()?;
        Self::next_scoped_on(&pool, name, scope).await
    }

    /// Ambil nomor urut berikutnya langsung di atas `pool` tertentu.
    pub async fn next_on(pool: &DatabasePool, name: &str) -> Result<i64, AppError> {
        Self::next_scoped_on(pool, name, "").await
    }

    /// Ambil nomor urut berikutnya pada `scope` tertentu langsung di atas `pool`.
    pub async fn next_scoped_on(
        pool: &DatabasePool,
        name: &str,
        scope: &str,
    ) -> Result<i64, AppError> {
        let tx = pool.begin_transaction().await?;
        let next = tx.next_sequence(name, scope).await?;
        tx.commit().await?;
        Ok(next)
    }

    /// Ambil dan format nomor dokumen berikutnya memakai tanggal hari ini (WIB).
    pub async fn format(name: &str, pola: &str) -> Result<String, AppError> {
        Self::format_at(name, pola, today()).await
    }

    /// Ambil dan format nomor dokumen berikutnya untuk `tanggal` tertentu memakai konteks ambient.
    pub async fn format_at(
        name: &str,
        pola: &str,
        tanggal: NaiveDate,
    ) -> Result<String, AppError> {
        let scope = scope_from_pattern(pola, tanggal)?;
        let seq = Self::next_scoped(name, &scope).await?;
        Ok(render_pattern(pola, seq, tanggal)?)
    }

    /// Ambil dan format nomor dokumen berikutnya untuk `tanggal` tertentu di atas `pool`.
    pub async fn format_at_on(
        pool: &DatabasePool,
        name: &str,
        pola: &str,
        tanggal: NaiveDate,
    ) -> Result<String, AppError> {
        let scope = scope_from_pattern(pola, tanggal)?;
        let seq = Self::next_scoped_on(pool, name, &scope).await?;
        Ok(render_pattern(pola, seq, tanggal)?)
    }

    /// Set nilai awal penghitung di `pakem_sequences` memakai konteks ambient.
    pub async fn seed(name: &str, scope: &str, value: i64) -> Result<(), AppError> {
        if let Some(tx) = current_tx() {
            tx.seed_sequence(name, scope, value).await?;
            return Ok(());
        }
        let pool = db()?;
        Self::seed_on(&pool, name, scope, value).await
    }

    /// Set nilai awal penghitung di `pakem_sequences` langsung pada `pool`.
    pub async fn seed_on(
        pool: &DatabasePool,
        name: &str,
        scope: &str,
        value: i64,
    ) -> Result<(), AppError> {
        let tx = pool.begin_transaction().await?;
        tx.seed_sequence(name, scope, value).await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_pattern_and_scope_vectors() {
        let tgl = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        assert_eq!(
            render_pattern("{seq:04}/SPJ/{bulan_romawi}/{tahun}", 12, tgl).unwrap(),
            "0012/SPJ/XII/2026"
        );
        assert_eq!(render_pattern("{seq}", 7, tgl).unwrap(), "7");
        assert_eq!(render_pattern("{seq:04}", 12345, tgl).unwrap(), "12345");
        assert_eq!(
            render_pattern("{{DOC}}-{hari}-{bulan}-{tahun2}-{seq:03}", 9, tgl).unwrap(),
            "{DOC}-05-12-26-009"
        );

        assert_eq!(
            render_pattern("{xyz}", 1, tgl),
            Err(NumberError::UnknownToken("xyz".to_string()))
        );
        assert_eq!(
            render_pattern("{seq", 1, tgl),
            Err(NumberError::UnbalancedBraces)
        );
        assert_eq!(
            render_pattern("seq}", 1, tgl),
            Err(NumberError::UnbalancedBraces)
        );

        assert_eq!(
            scope_from_pattern("{seq:04}/SPJ/{bulan_romawi}/{tahun}", tgl).unwrap(),
            "2026-12"
        );
        assert_eq!(
            scope_from_pattern("{seq:04}/SPJ/{tahun}", tgl).unwrap(),
            "2026"
        );
        assert_eq!(scope_from_pattern("NO-{seq:04}", tgl).unwrap(), "");
    }
}
