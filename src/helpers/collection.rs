//! Helper koleksi baris (`RowsExt`) berbasis nama kolom string tanpa closure.
//!
//! English: Row collection helpers (`RowsExt`) using string column names without closures.

use super::number::digits_to_int;
use pakem_orm::Row;
use rust_decimal::Decimal;
use std::collections::HashMap;

fn row_key_str(row: &Row, col: &str) -> Option<String> {
    let val = row.get(col)?;
    match val {
        serde_json::Value::Null => None,
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Extension trait untuk koleksi baris hasil query (`Vec<Row>` / `&[Row]`).
///
/// Seluruh method menerima nama kolom berupa string tanpa closure.
///
/// English: Extension methods for `Vec<Row>` / `&[Row]` accepting column names as `&str`.
pub trait RowsExt {
    /// Angka terbesar dari `digits_to_int` (atau nilai integer langsung) pada `kolom`.
    /// Mengembalikan `0` bila koleksi kosong atau tidak ada nilai valid.
    ///
    /// English: Maximum integer extracted via `digits_to_int` (or int value) in `kolom`, or `0`.
    ///
    /// ```
    /// use pakem::helpers::collection::RowsExt;
    /// use pakem_orm::Row;
    /// use serde_json::json;
    ///
    /// let rows = vec![
    ///     Row::from(json!({"nomor_urut": "SPJ-0005"})),
    ///     Row::from(json!({"nomor_urut": "SPJ-0012"})),
    /// ];
    /// assert_eq!(rows.max_number("nomor_urut"), 12);
    /// ```
    fn max_number(&self, kolom: &str) -> i64;

    /// `max_number(kolom) + 1`.
    ///
    /// > ⚠️ **Peringatan Konkurensi:** `next_number` menghitung dari baris yang sudah dibaca;
    /// > dua pengguna bersamaan tetap berisiko menghasilkan nomor yang sama.
    /// > Untuk penomoran dokumen aman konkurensi, gunakan layanan `Number`.
    ///
    /// English: Returns `max_number(kolom) + 1` (not concurrency-safe for concurrent inserts).
    ///
    /// ```
    /// use pakem::helpers::collection::RowsExt;
    /// use pakem_orm::Row;
    /// use serde_json::json;
    ///
    /// let rows = vec![Row::from(json!({"nomor_urut": "0012"}))];
    /// assert_eq!(rows.next_number("nomor_urut"), 13);
    /// ```
    fn next_number(&self, kolom: &str) -> i64 {
        self.max_number(kolom).saturating_add(1)
    }

    /// Ambil daftar nilai string pada `kolom`; baris yang hilang, `NULL`, atau bukan string dilewati.
    ///
    /// English: Pluck non-null string values from `kolom`.
    ///
    /// ```
    /// use pakem::helpers::collection::RowsExt;
    /// use pakem_orm::Row;
    /// use serde_json::json;
    ///
    /// let rows = vec![
    ///     Row::from(json!({"kode": "A01"})),
    ///     Row::from(json!({"kode": null})),
    ///     Row::from(json!({"kode": "A02"})),
    /// ];
    /// assert_eq!(rows.pluck_str("kode"), vec!["A01", "A02"]);
    /// ```
    fn pluck_str(&self, kolom: &str) -> Vec<String>;

    /// Ambil daftar bilangan bulat pada `kolom`; baris yang hilang/`NULL`/tidak valid dilewati.
    ///
    /// English: Pluck integer values from `kolom`.
    fn pluck_int(&self, kolom: &str) -> Vec<i64>;

    /// Jumlahkan seluruh nilai integer pada `kolom`.
    ///
    /// English: Sum integer values in `kolom`.
    fn sum_int(&self, kolom: &str) -> i64;

    /// Jumlahkan seluruh nilai desimal eksak (`Decimal`, tanpa `f64`) pada `kolom`.
    ///
    /// English: Sum exact `Decimal` values in `kolom` without floating-point inaccuracy.
    ///
    /// ```
    /// use pakem::helpers::collection::RowsExt;
    /// use pakem_orm::Row;
    /// use rust_decimal_macros::dec;
    /// use serde_json::json;
    ///
    /// let rows = vec![
    ///     Row::from(json!({"nilai": "1250.50"})),
    ///     Row::from(json!({"nilai": 249.50})),
    /// ];
    /// assert_eq!(rows.sum_decimal("nilai"), dec!(1500.00));
    /// ```
    fn sum_decimal(&self, kolom: &str) -> Decimal;

    /// Kelompokkan baris berdasarkan nilai `kolom` (baris `NULL`/hilang dilewati).
    ///
    /// English: Group rows into a `HashMap<String, Vec<Row>>` by `kolom`.
    fn group_by(&self, kolom: &str) -> HashMap<String, Vec<Row>>;

    /// Petakan baris menjadi `HashMap<String, Row>` berdasarkan `kolom`.
    /// Bila ada kunci kembar, **baris terakhir yang menang**.
    ///
    /// English: Index rows by `kolom`; on duplicate keys, **the last row wins**.
    fn key_by(&self, kolom: &str) -> HashMap<String, Row>;
}

impl RowsExt for [Row] {
    fn max_number(&self, kolom: &str) -> i64 {
        self.iter()
            .filter_map(|r| r.opt_str(kolom).and_then(digits_to_int).or_else(|| r.opt_int(kolom)))
            .max()
            .unwrap_or(0)
    }

    fn pluck_str(&self, kolom: &str) -> Vec<String> {
        self.iter()
            .filter_map(|r| r.opt_str(kolom).map(str::to_string))
            .collect()
    }

    fn pluck_int(&self, kolom: &str) -> Vec<i64> {
        self.iter().filter_map(|r| r.opt_int(kolom)).collect()
    }

    fn sum_int(&self, kolom: &str) -> i64 {
        self.iter()
            .filter_map(|r| r.opt_int(kolom))
            .fold(0i64, i64::saturating_add)
    }

    fn sum_decimal(&self, kolom: &str) -> Decimal {
        self.iter()
            .filter_map(|r| r.decimal(kolom).ok())
            .fold(Decimal::ZERO, |acc, d| acc + d)
    }

    fn group_by(&self, kolom: &str) -> HashMap<String, Vec<Row>> {
        let mut out: HashMap<String, Vec<Row>> = HashMap::new();
        for row in self {
            if let Some(key) = row_key_str(row, kolom) {
                out.entry(key).or_default().push(row.clone());
            }
        }
        out
    }

    fn key_by(&self, kolom: &str) -> HashMap<String, Row> {
        let mut out: HashMap<String, Row> = HashMap::new();
        for row in self {
            if let Some(key) = row_key_str(row, kolom) {
                out.insert(key, row.clone());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;
    use serde_json::json;

    #[test]
    fn test_rows_ext_with_missing_null_and_mixed_values() {
        let empty: Vec<Row> = Vec::new();
        assert_eq!(empty.max_number("nomor_urut"), 0);
        assert_eq!(empty.next_number("nomor_urut"), 1);
        assert_eq!(empty.sum_decimal("nilai"), Decimal::ZERO);

        let rows = vec![
            Row::from(json!({"nomor_urut": "SPJ-0005", "kode": "K1", "qty": 2, "nilai": "100.25", "kategori": "A"})),
            Row::from(json!({"nomor_urut": null, "kode": null, "qty": "3", "nilai": 50.75, "kategori": "B"})),
            Row::from(json!({"nomor_urut": "tanpa-angka", "kode": 123, "qty": "bukan", "nilai": "bad"})),
            Row::from(json!({"nomor_urut": "0012", "kode": "K2", "qty": 5, "nilai": "49.00", "kategori": "A"})),
            Row::from(json!({"lain": 1})),
        ];

        assert_eq!(rows.max_number("nomor_urut"), 12);
        assert_eq!(rows.next_number("nomor_urut"), 13);
        assert_eq!(rows.pluck_str("kode"), vec!["K1", "K2"]);
        assert_eq!(rows.pluck_int("qty"), vec![2, 3, 5]);
        assert_eq!(rows.sum_int("qty"), 10);
        assert_eq!(rows.sum_decimal("nilai"), dec!(200.00));

        let grouped = rows.group_by("kategori");
        assert_eq!(grouped.get("A").map(Vec::len), Some(2));
        assert_eq!(grouped.get("B").map(Vec::len), Some(1));
        assert!(!grouped.contains_key(""));

        // Duplikat kunci "A": baris terakhir ("0012") menang
        let keyed = rows.key_by("kategori");
        assert_eq!(keyed.get("A").and_then(|r| r.opt_str("nomor_urut")), Some("0012"));
        assert_eq!(keyed.get("B").and_then(|r| r.opt_int("qty")), Some(3));
    }
}
