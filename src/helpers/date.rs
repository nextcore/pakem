//! Helper tanggal, waktu, dan zona waktu Indonesia (WIB / WITA / WIT).
//!
//! English: Strict/lenient date & datetime parsing and Indonesian date formatting.

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, NaiveDateTime, Utc, Weekday};

const DATE_FORMATS: [&str; 4] = ["%d/%m/%Y", "%d-%m-%Y", "%Y-%m-%d", "%Y/%m/%d"];
const DATETIME_FORMATS: [&str; 16] = [
    "%d/%m/%Y %H:%M:%S",
    "%d/%m/%YT%H:%M:%S",
    "%d/%m/%Y %H:%M",
    "%d/%m/%YT%H:%M",
    "%d-%m-%Y %H:%M:%S",
    "%d-%m-%YT%H:%M:%S",
    "%d-%m-%Y %H:%M",
    "%d-%m-%YT%H:%M",
    "%Y-%m-%d %H:%M:%S",
    "%Y-%m-%dT%H:%M:%S",
    "%Y-%m-%d %H:%M",
    "%Y-%m-%dT%H:%M",
    "%Y/%m/%d %H:%M:%S",
    "%Y/%m/%dT%H:%M:%S",
    "%Y/%m/%d %H:%M",
    "%Y/%m/%dT%H:%M",
];

/// Zona waktu Indonesia tanpa DST (*Daylight Saving Time*).
///
/// English: Indonesian time zones (WIB +07:00, WITA +08:00, WIT +09:00).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// Waktu Indonesia Barat (`UTC+07:00`).
    Wib,
    /// Waktu Indonesia Tengah (`UTC+08:00`).
    Wita,
    /// Waktu Indonesia Timur (`UTC+09:00`).
    Wit,
}

impl Zone {
    /// Offset detik dari UTC untuk zona ini.
    ///
    /// English: Offset in seconds from UTC.
    pub fn offset_seconds(self) -> i32 {
        match self {
            Zone::Wib => 7 * 3600,
            Zone::Wita => 8 * 3600,
            Zone::Wit => 9 * 3600,
        }
    }
}

/// Mengurai string tanggal ketat (`dd/mm/yyyy`, `dd-mm-yyyy`, `yyyy-mm-dd`, `yyyy/mm/dd`).
/// Mengembalikan `None` bila format atau tanggal tidak valid (mis. `31/02/2026`, `1/1/2026`).
///
/// English: Strictly parse common date strings into `Option<NaiveDate>`.
///
/// ```
/// use chrono::NaiveDate;
/// use pakem::helpers::date::parse_date;
/// assert_eq!(parse_date("31/12/2026"), NaiveDate::from_ymd_opt(2026, 12, 31));
/// assert_eq!(parse_date("31/02/2026"), None);
/// ```
pub fn parse_date(mentah: &str) -> Option<NaiveDate> {
    let teks = mentah.trim();
    if teks.len() != 10 {
        return None;
    }
    DATE_FORMATS
        .iter()
        .find_map(|fmt| NaiveDate::parse_from_str(teks, fmt).ok())
}

/// Mengurai string tanggal dan jam (`HH:MM` atau `HH:MM:SS`, pemisah spasi atau `T`).
///
/// English: Strictly parse date-time strings into `Option<NaiveDateTime>`.
///
/// ```
/// use chrono::NaiveDate;
/// use pakem::helpers::date::parse_datetime;
/// let dt = parse_datetime("31/12/2026 14:30:05");
/// assert_eq!(dt, NaiveDate::from_ymd_opt(2026, 12, 31).and_then(|d| d.and_hms_opt(14, 30, 5)));
/// ```
pub fn parse_datetime(mentah: &str) -> Option<NaiveDateTime> {
    let teks = mentah.trim();
    if teks.is_empty() {
        return None;
    }
    DATETIME_FORMATS
        .iter()
        .find_map(|fmt| NaiveDateTime::parse_from_str(teks, fmt).ok())
}

/// Versi longgar untuk mengubah tanggal teks (`"31/12/2026"`) menjadi ISO `"2026-12-31"`.
/// Jika tidak dikenali, mengembalikan teks asli yang sudah di-trim.
///
/// English: Leniently convert recognized date strings to `YYYY-MM-DD`, otherwise return trimmed input.
///
/// ```
/// use pakem::helpers::date::date_iso;
/// assert_eq!(date_iso("31/12/2026"), "2026-12-31");
/// assert_eq!(date_iso("bukan tanggal"), "bukan tanggal");
/// ```
pub fn date_iso(mentah: &str) -> String {
    parse_date(mentah)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| mentah.trim().to_string())
}

/// Format tanggal pendek Indonesia (`31/12/2026`).
///
/// English: Format a `NaiveDate` as `dd/mm/yyyy`.
///
/// ```
/// use chrono::NaiveDate;
/// use pakem::helpers::date::date_short;
/// let d = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
/// assert_eq!(date_short(d), "31/12/2026");
/// ```
pub fn date_short(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

/// Nama bulan bahasa Indonesia (`1` = `"Januari"` .. `12` = `"Desember"`).
///
/// English: Indonesian month name for 1..=12 (returns `""` if out of range).
///
/// ```
/// use pakem::helpers::date::month_name;
/// assert_eq!(month_name(12), "Desember");
/// ```
pub fn month_name(month: u32) -> &'static str {
    match month {
        1 => "Januari",
        2 => "Februari",
        3 => "Maret",
        4 => "April",
        5 => "Mei",
        6 => "Juni",
        7 => "Juli",
        8 => "Agustus",
        9 => "September",
        10 => "Oktober",
        11 => "November",
        12 => "Desember",
        _ => "",
    }
}

/// Nama hari bahasa Indonesia (`Senin` sampai `Minggu`).
///
/// English: Indonesian weekday name.
///
/// ```
/// use chrono::Weekday;
/// use pakem::helpers::date::day_name;
/// assert_eq!(day_name(Weekday::Thu), "Kamis");
/// ```
pub fn day_name(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Mon => "Senin",
        Weekday::Tue => "Selasa",
        Weekday::Wed => "Rabu",
        Weekday::Thu => "Kamis",
        Weekday::Fri => "Jumat",
        Weekday::Sat => "Sabtu",
        Weekday::Sun => "Minggu",
    }
}

/// Format tanggal Indonesia dengan nama bulan penuh: `"31 Desember 2026"`.
///
/// English: Format date with full Indonesian month name.
///
/// ```
/// use chrono::NaiveDate;
/// use pakem::helpers::date::date_id;
/// let d = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
/// assert_eq!(date_id(d), "31 Desember 2026");
/// ```
pub fn date_id(d: NaiveDate) -> String {
    format!("{} {} {}", d.day(), month_name(d.month()), d.year())
}

/// Format tanggal panjang Indonesia beserta nama hari: `"Kamis, 31 Desember 2026"`.
///
/// English: Format date with Indonesian weekday and month name.
///
/// ```
/// use chrono::NaiveDate;
/// use pakem::helpers::date::date_long;
/// let d = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
/// assert_eq!(date_long(d), "Kamis, 31 Desember 2026");
/// ```
pub fn date_long(d: NaiveDate) -> String {
    format!("{}, {}", day_name(d.weekday()), date_id(d))
}

/// Waktu lokal saat ini pada zona waktu Indonesia (`Zone::Wib`, `Zone::Wita`, atau `Zone::Wit`).
///
/// English: Current local `NaiveDateTime` in the selected Indonesian timezone.
///
/// ```
/// use pakem::helpers::date::{now_in, Zone};
/// let _wib = now_in(Zone::Wib);
/// ```
pub fn now_in(zone: Zone) -> NaiveDateTime {
    let offset = FixedOffset::east_opt(zone.offset_seconds())
        .unwrap_or_else(|| FixedOffset::east_opt(7 * 3600).expect("WIB offset valid"));
    Utc::now().with_timezone(&offset).naive_local()
}

/// Tanggal hari ini di zona WIB (`UTC+07:00`).
///
/// English: Today's `NaiveDate` in WIB (`UTC+07:00`).
///
/// ```
/// use pakem::helpers::date::today;
/// let _d = today();
/// ```
pub fn today() -> NaiveDate {
    now_in(Zone::Wib).date()
}

/// Waktu saat ini dengan `FixedOffset` WIB (`UTC+07:00`) tanpa ketergantungan tzdata OS.
///
/// Aman digunakan pada container Docker minimal maupun Windows.
pub fn now_wib() -> DateTime<FixedOffset> {
    let offset = FixedOffset::east_opt(7 * 3600).expect("WIB offset +07:00 valid");
    Utc::now().with_timezone(&offset)
}

/// Tanggal hari ini di zona WIB (`UTC+07:00`) menggunakan `FixedOffset`.
pub fn today_wib() -> NaiveDate {
    now_wib().date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_date_vectors_and_leap_years() {
        let dec31 = NaiveDate::from_ymd_opt(2026, 12, 31);
        assert_eq!(parse_date("31/12/2026"), dec31);
        assert_eq!(parse_date("31-12-2026"), dec31);
        assert_eq!(parse_date("2026-12-31"), dec31);
        assert_eq!(parse_date("2026/12/31"), dec31);
        assert_eq!(parse_date("  31/12/2026  "), dec31);

        // Tahun kabisat
        assert_eq!(
            parse_date("29/02/2028"),
            NaiveDate::from_ymd_opt(2028, 2, 29)
        );
        assert_eq!(parse_date("29/02/2026"), None);

        // Tanggal tidak valid / format tidak tepat
        for bad in ["31/02/2026", "99/99/2026", "1/1/2026", "", "   ", "bukan"] {
            assert_eq!(parse_date(bad), None, "expected None for {:?}", bad);
        }
    }

    #[test]
    fn test_parse_datetime_and_lenient_iso() {
        assert_eq!(
            parse_datetime("31/12/2026 09:15"),
            NaiveDate::from_ymd_opt(2026, 12, 31).and_then(|d| d.and_hms_opt(9, 15, 0))
        );
        assert_eq!(
            parse_datetime("2026-12-31T23:59:58"),
            NaiveDate::from_ymd_opt(2026, 12, 31).and_then(|d| d.and_hms_opt(23, 59, 58))
        );
        assert_eq!(parse_datetime("31/02/2026 10:00"), None);
        assert_eq!(parse_datetime(""), None);

        assert_eq!(date_iso("31/12/2026"), "2026-12-31");
        assert_eq!(date_iso("bukan tanggal"), "bukan tanggal");
    }

    #[test]
    fn test_indonesian_formatting_and_zones() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        assert_eq!(date_short(d), "31/12/2026");
        assert_eq!(date_id(d), "31 Desember 2026");
        assert_eq!(date_long(d), "Kamis, 31 Desember 2026");
        assert_eq!(month_name(1), "Januari");
        assert_eq!(month_name(13), "");
        assert_eq!(day_name(Weekday::Sun), "Minggu");

        let wib = now_in(Zone::Wib);
        let wita = now_in(Zone::Wita);
        let wit = now_in(Zone::Wit);
        assert_eq!((wita - wib).num_hours(), 1);
        assert_eq!((wit - wita).num_hours(), 1);
        assert_eq!(today(), wib.date());
        assert_eq!(now_wib().offset().local_minus_utc(), 7 * 3600);
        assert_eq!(today_wib(), now_wib().date_naive());
    }
}
