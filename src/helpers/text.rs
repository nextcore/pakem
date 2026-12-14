//! Helper pemrosesan teks tanpa closure/generic yang rumit.
//!
//! English: Plain text helpers (digit extraction, padding, slug, char-safe limit, masking).

/// Ambil hanya digit ASCII dari teks: `"SPJ-0012"` menjadi `"0012"`.
///
/// English: Keep only ASCII digits from text.
///
/// ```
/// use pakem::helpers::text::digits;
/// assert_eq!(digits("SPJ-0012"), "0012");
/// assert_eq!(digits("abc"), "");
/// ```
pub fn digits(teks: &str) -> String {
    teks.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Ambil kelompok digit ASCII pertama sebagai `i64`: `"001/SPJ/2026"` menjadi `Some(1)`.
///
/// English: Extract the first contiguous group of ASCII digits as `Option<i64>`.
///
/// ```
/// use pakem::helpers::text::first_number;
/// assert_eq!(first_number("001/SPJ/2026"), Some(1));
/// assert_eq!(first_number("tanpa angka"), None);
/// ```
pub fn first_number(teks: &str) -> Option<i64> {
    let mut current = String::new();
    for c in teks.chars() {
        if c.is_ascii_digit() {
            current.push(c);
        } else if !current.is_empty() {
            break;
        }
    }
    if current.is_empty() {
        None
    } else {
        current.parse().ok()
    }
}

/// Tambahkan nol di kiri hingga lebar minimum tertentu: `pad_left(12, 4)` -> `"0012"`.
/// Angka yang lebih panjang (atau negatif) tidak dipotong.
///
/// English: Left-pad an integer with zeros to at least `width` characters.
///
/// ```
/// use pakem::helpers::text::pad_left;
/// assert_eq!(pad_left(12, 4), "0012");
/// assert_eq!(pad_left(12345, 4), "12345");
/// ```
pub fn pad_left(n: i64, width: usize) -> String {
    if n < 0 {
        let abs_str = n.unsigned_abs().to_string();
        if abs_str.len() + 1 >= width {
            format!("-{}", abs_str)
        } else {
            let zeros = "0".repeat(width - abs_str.len() - 1);
            format!("-{}{}", zeros, abs_str)
        }
    } else {
        format!("{:0>width$}", n, width = width)
    }
}

fn fold_latin_accent(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ñ' | 'Ñ' => 'n',
        'ç' | 'Ç' => 'c',
        _ => c,
    }
}

/// Ubah teks menjadi slug URL lowercase: `"Laporan SPJ Bulan Desember!"` -> `"laporan-spj-bulan-desember"`.
///
/// English: Convert text into a lowercase URL-friendly slug.
///
/// ```
/// use pakem::helpers::text::slug;
/// assert_eq!(slug("Laporan SPJ Bulan Desember!"), "laporan-spj-bulan-desember");
/// ```
pub fn slug(teks: &str) -> String {
    let mut out = String::with_capacity(teks.len());
    let mut last_dash = true;
    for raw_c in teks.chars() {
        let c = fold_latin_accent(raw_c).to_ascii_lowercase();
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    if out.ends_with('-') {
        out.pop();
    }
    out
}

/// Potong teks berdasarkan jumlah **karakter** (aman untuk emoji/UTF-8) dan tambah `"..."` bila terpotong.
///
/// English: Truncate text by Unicode character count (emoji-safe), appending `"..."` when shortened.
///
/// ```
/// use pakem::helpers::text::limit;
/// assert_eq!(limit("Halo Dunia 😀😀", 10), "Halo Dunia...");
/// assert_eq!(limit("Pendek", 10), "Pendek");
/// ```
pub fn limit(teks: &str, max_chars: usize) -> String {
    let mut chars = teks.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}...", prefix)
    } else {
        prefix
    }
}

/// Samarkan bagian awal teks dengan `*` dan sisakan `visible_tail` karakter di belakang.
///
/// English: Mask leading characters with `*`, keeping `visible_tail` trailing characters visible.
///
/// ```
/// use pakem::helpers::text::mask;
/// assert_eq!(mask("3201234567890001", 4), "************0001");
/// ```
pub fn mask(teks: &str, visible_tail: usize) -> String {
    let total = teks.chars().count();
    if total <= visible_tail {
        return teks.to_string();
    }
    let mask_len = total - visible_tail;
    let tail: String = teks.chars().skip(mask_len).collect();
    format!("{}{}", "*".repeat(mask_len), tail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_digits_and_first_number_vectors() {
        let cases = [
            ("SPJ-0012", "0012", Some(12)),
            ("001/SPJ/2026", "0012026", Some(1)),
            ("", "", None),
            ("   ", "", None),
            ("😀 42 item 99", "4299", Some(42)),
            ("99999999999999999999999999", "99999999999999999999999999", None),
        ];
        for (input, exp_digits, exp_first) in cases {
            assert_eq!(digits(input), exp_digits, "digits({:?})", input);
            assert_eq!(first_number(input), exp_first, "first_number({:?})", input);
        }
    }

    #[test]
    fn test_pad_left_slug_limit_mask_vectors() {
        assert_eq!(pad_left(12, 4), "0012");
        assert_eq!(pad_left(0, 3), "000");
        assert_eq!(pad_left(12345, 4), "12345");
        assert_eq!(pad_left(-5, 4), "-005");

        assert_eq!(slug("Laporan SPJ Bulan Desember!"), "laporan-spj-bulan-desember");
        assert_eq!(slug("Café Crème — 2026"), "cafe-creme-2026");
        assert_eq!(slug("   ---   "), "");

        assert_eq!(limit("Halo Dunia 😀😀", 10), "Halo Dunia...");
        assert_eq!(limit("Halo 😀", 6), "Halo 😀");
        assert_eq!(limit("😀😀😀", 2), "😀😀...");
        assert_eq!(limit("", 5), "");

        assert_eq!(mask("3201234567890001", 4), "************0001");
        assert_eq!(mask("1234", 4), "1234");
        assert_eq!(mask("12", 4), "12");
        assert_eq!(mask("", 4), "");
    }
}
