use chrono::{DateTime, FixedOffset, Utc};

/// Mengembalikan offset detik dari konfigurasi `APP_TIMEZONE` (default `Asia/Jakarta` = +07:00).
pub fn timezone_offset_seconds() -> i32 {
    let tz = crate::config::app().timezone.trim();
    match tz {
        "UTC" | "GMT" | "Etc/UTC" => 0,
        "Asia/Jakarta" | "Asia/Bangkok" | "Asia/Ho_Chi_Minh" | "WIB" => 7 * 3600,
        "Asia/Makassar" | "Asia/Singapore" | "Asia/Kuala_Lumpur" | "WITA" => 8 * 3600,
        "Asia/Jayapura" | "Asia/Tokyo" | "Asia/Seoul" | "WIT" => 9 * 3600,
        _ => {
            if let Some(hours_str) = tz.strip_prefix("UTC+").or_else(|| tz.strip_prefix('+')) {
                if let Ok(h) = hours_str.split(':').next().unwrap_or("0").parse::<i32>() {
                    return h.clamp(-12, 14) * 3600;
                }
            }
            if let Some(hours_str) = tz.strip_prefix("UTC-").or_else(|| tz.strip_prefix('-')) {
                if let Ok(h) = hours_str.split(':').next().unwrap_or("0").parse::<i32>() {
                    return -h.clamp(0, 12) * 3600;
                }
            }
            7 * 3600
        }
    }
}

/// Mengembalikan `DateTime<FixedOffset>` saat ini sesuai `APP_TIMEZONE`.
pub fn now() -> DateTime<FixedOffset> {
    let offset = FixedOffset::east_opt(timezone_offset_seconds())
        .unwrap_or_else(|| FixedOffset::east_opt(0).expect("UTC offset 0 is always valid"));
    Utc::now().with_timezone(&offset)
}

/// Mengembalikan timestamp RFC3339 saat ini sesuai `APP_TIMEZONE`.
pub fn now_iso() -> String {
    now().to_rfc3339()
}

/// Mengembalikan format tanggal-waktu standar SQL (`YYYY-MM-DD HH:MM:SS`) sesuai `APP_TIMEZONE`.
pub fn now_sql() -> String {
    now().format("%Y-%m-%d %H:%M:%S").to_string()
}
