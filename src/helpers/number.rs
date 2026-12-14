//! Helper format angka, Rupiah, terbilang, dan parsing desimal Indonesia/internasional.
//!
//! English: Number formatting, Indonesian Rupiah, `terbilang` spelling, and strict decimal parsing.

use super::text::digits;
use rust_decimal::Decimal;

/// Ekstrak seluruh digit ASCII lalu konversi menjadi `Option<i64>`.
/// Mengembalikan `None` bila tidak ada digit atau nilainya melampaui `i64::MAX`.
///
/// English: Parse all ASCII digits in text as `Option<i64>`.
///
/// ```
/// use pakem::helpers::number::digits_to_int;
/// assert_eq!(digits_to_int("SPJ-0012"), Some(12));
/// assert_eq!(digits_to_int("tanpa angka"), None);
/// ```
pub fn digits_to_int(teks: &str) -> Option<i64> {
    let d = digits(teks);
    if d.is_empty() {
        None
    } else {
        d.parse().ok()
    }
}

fn format_ribuan(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Format angka bulat dengan pemisah ribuan titik ala Indonesia: `1234567` -> `"1.234.567"`.
///
/// English: Format integer with Indonesian dot thousand separators.
///
/// ```
/// use pakem::helpers::number::thousands;
/// assert_eq!(thousands(1234567), "1.234.567");
/// assert_eq!(thousands(-1500), "-1.500");
/// ```
pub fn thousands(n: i64) -> String {
    let t = format_ribuan(n.unsigned_abs());
    if n < 0 {
        format!("-{}", t)
    } else {
        t
    }
}

/// Format nominal Rupiah: `1234567` -> `"Rp 1.234.567"`, negatif `"-Rp 1.234"`.
///
/// English: Format integer as Indonesian Rupiah currency string.
///
/// ```
/// use pakem::helpers::number::rupiah;
/// assert_eq!(rupiah(1234567), "Rp 1.234.567");
/// assert_eq!(rupiah(-1500), "-Rp 1.500");
/// ```
pub fn rupiah(n: i64) -> String {
    let t = format_ribuan(n.unsigned_abs());
    if n < 0 {
        format!("-Rp {}", t)
    } else {
        format!("Rp {}", t)
    }
}

fn sisa(n: u64) -> String {
    if n == 0 {
        String::new()
    } else {
        format!(" {}", eja(n))
    }
}

fn eja(n: u64) -> String {
    const SATUAN: [&str; 12] = [
        "", "satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan",
        "sepuluh", "sebelas",
    ];
    match n {
        0 => String::new(),
        1..=11 => SATUAN[n as usize].to_string(),
        12..=19 => format!("{} belas", eja(n - 10)),
        20..=99 => format!("{} puluh{}", eja(n / 10), sisa(n % 10)),
        100..=199 => format!("seratus{}", sisa(n - 100)),
        200..=999 => format!("{} ratus{}", eja(n / 100), sisa(n % 100)),
        1_000..=1_999 => format!("seribu{}", sisa(n - 1_000)),
        2_000..=999_999 => format!("{} ribu{}", eja(n / 1_000), sisa(n % 1_000)),
        1_000_000..=999_999_999 => format!("{} juta{}", eja(n / 1_000_000), sisa(n % 1_000_000)),
        1_000_000_000..=999_999_999_999 => {
            format!("{} miliar{}", eja(n / 1_000_000_000), sisa(n % 1_000_000_000))
        }
        1_000_000_000_000..=999_999_999_999_999 => format!(
            "{} triliun{}",
            eja(n / 1_000_000_000_000),
            sisa(n % 1_000_000_000_000)
        ),
        _ => format!(
            "{} kuadriliun{}",
            eja(n / 1_000_000_000_000_000),
            sisa(n % 1_000_000_000_000_000)
        ),
    }
}

/// Eja bilangan bulat ke kata bahasa Indonesia: `1234567` -> `"satu juta dua ratus tiga puluh empat ribu lima ratus enam puluh tujuh"`.
///
/// English: Spell out an integer in Indonesian words.
///
/// ```
/// use pakem::helpers::number::terbilang;
/// assert_eq!(terbilang(1500), "seribu lima ratus");
/// assert_eq!(terbilang(-25), "minus dua puluh lima");
/// ```
pub fn terbilang(n: i64) -> String {
    match n {
        0 => "nol".to_string(),
        n if n < 0 => format!("minus {}", eja(n.unsigned_abs())),
        n => eja(n as u64),
    }
}

/// Eja nominal Rupiah ke kata bahasa Indonesia lengkap dengan akhiran `"rupiah"`.
///
/// English: Spell out a Rupiah amount in Indonesian words ending with `"rupiah"`.
///
/// ```
/// use pakem::helpers::number::terbilang_rupiah;
/// assert_eq!(terbilang_rupiah(1500), "seribu lima ratus rupiah");
/// ```
pub fn terbilang_rupiah(n: i64) -> String {
    format!("{} rupiah", terbilang(n))
}

/// Parse angka desimal format Indonesia (`.` = pemisah ribuan, `,` = pemisah desimal).
/// Contoh: `"1.234,56"` -> `Some(1234.56)`, `"12.345"` -> `Some(12345)`.
///
/// English: Parse an Indonesian-formatted decimal string (dot thousands, comma decimal).
///
/// ```
/// use pakem::helpers::number::parse_decimal_id;
/// use rust_decimal_macros::dec;
/// assert_eq!(parse_decimal_id("1.234,56"), Some(dec!(1234.56)));
/// assert_eq!(parse_decimal_id("12.345"), Some(dec!(12345)));
/// assert_eq!(parse_decimal_id("abc"), None);
/// ```
pub fn parse_decimal_id(teks: &str) -> Option<Decimal> {
    let trimmed = teks.trim();
    if trimmed.is_empty() || trimmed.matches(',').count() > 1 {
        return None;
    }
    let normalized = trimmed.replace('.', "").replace(',', ".");
    normalized.parse::<Decimal>().ok()
}

/// Parse angka desimal format internasional (`,` = pemisah ribuan, `.` = pemisah desimal).
/// Contoh: `"1,234.56"` -> `Some(1234.56)`.
///
/// English: Parse an internationally formatted decimal string (comma thousands, dot decimal).
///
/// ```
/// use pakem::helpers::number::parse_decimal;
/// use rust_decimal_macros::dec;
/// assert_eq!(parse_decimal("1,234.56"), Some(dec!(1234.56)));
/// assert_eq!(parse_decimal("1234.56"), Some(dec!(1234.56)));
/// ```
pub fn parse_decimal(teks: &str) -> Option<Decimal> {
    let trimmed = teks.trim();
    if trimmed.is_empty() || trimmed.matches('.').count() > 1 {
        return None;
    }
    let normalized = trimmed.replace(',', "");
    normalized.parse::<Decimal>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn test_terbilang_vectors() {
        let cases = [
            (0, "nol"),
            (11, "sebelas"),
            (15, "lima belas"),
            (21, "dua puluh satu"),
            (100, "seratus"),
            (111, "seratus sebelas"),
            (1_000, "seribu"),
            (1_100, "seribu seratus"),
            (2_000, "dua ribu"),
            (111_000, "seratus sebelas ribu"),
            (1_000_000, "satu juta"),
            (
                1_234_567,
                "satu juta dua ratus tiga puluh empat ribu lima ratus enam puluh tujuh",
            ),
            (-25, "minus dua puluh lima"),
        ];
        for (input, expected) in cases {
            assert_eq!(terbilang(input), expected, "terbilang({})", input);
        }
        assert_eq!(terbilang_rupiah(1500), "seribu lima ratus rupiah");
    }

    #[test]
    fn test_rupiah_and_thousands_vectors() {
        assert_eq!(rupiah(0), "Rp 0");
        assert_eq!(rupiah(999), "Rp 999");
        assert_eq!(rupiah(1000), "Rp 1.000");
        assert_eq!(rupiah(-1500), "-Rp 1.500");
        // Pastikan nilai minimum i64 tidak panik saat unsigned_abs()
        let min_r = rupiah(i64::MIN);
        assert!(min_r.starts_with("-Rp "));
        assert_eq!(thousands(-1_234_567), "-1.234.567");
    }

    #[test]
    fn test_parse_decimal_vectors() {
        assert_eq!(parse_decimal_id("1.234,56"), Some(dec!(1234.56)));
        assert_eq!(parse_decimal_id("1234,5"), Some(dec!(1234.5)));
        assert_eq!(parse_decimal_id("12.345"), Some(dec!(12345)));
        assert_eq!(parse_decimal_id("-1.500,25"), Some(dec!(-1500.25)));
        assert_eq!(parse_decimal_id("abc"), None);
        assert_eq!(parse_decimal_id(""), None);
        assert_eq!(parse_decimal_id("1,2,3"), None);

        assert_eq!(parse_decimal("1,234.56"), Some(dec!(1234.56)));
        assert_eq!(parse_decimal("1234.56"), Some(dec!(1234.56)));
        assert_eq!(parse_decimal("abc"), None);
    }

    #[test]
    fn test_digits_to_int_vectors() {
        assert_eq!(digits_to_int("SPJ-0012"), Some(12));
        assert_eq!(digits_to_int("001/SPJ/2026"), Some(12026));
        assert_eq!(digits_to_int(""), None);
        assert_eq!(digits_to_int("9999999999999999999999999"), None);
    }
}
