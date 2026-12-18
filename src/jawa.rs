//! Helper kalender Jawa zero-allocation (`pasaran` dan `weton`).
//!
//! Diaktifkan melalui feature `jawa`. Catatan: `tanggal_jawa` (kalender Hijri/Aboge/Asapon)
//! sengaja tidak disertakan di Wave 1 karena dapat berbeda 1 hari antar tradisi.

use chrono::{Datelike, NaiveDate};
use core::fmt;

use crate::helpers::date::day_name;

/// Lima hari pasaran dalam kalender Jawa (urutan standar dimulai dari `Legi`).
pub const PASARAN: [&str; 5] = ["Legi", "Pahing", "Pon", "Wage", "Kliwon"];

/// Hitung nama pasaran langsung dari `days_from_ce` tanpa alokasi heap.
#[inline]
pub const fn pasaran_from_ce_days(days_from_ce: i32) -> &'static str {
    PASARAN[days_from_ce.rem_euclid(5) as usize]
}

/// Nama pasaran Jawa untuk tanggal Masehi tertentu (`Legi`, `Pahing`, `Pon`, `Wage`, atau `Kliwon`).
#[inline]
pub fn pasaran(date: NaiveDate) -> &'static str {
    pasaran_from_ce_days(date.num_days_from_ce())
}

/// Representasi kombinasi hari (`Senin`..`Minggu`) dan pasaran Jawa (`Legi`..`Kliwon`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Weton {
    pub hari: &'static str,
    pub pasaran: &'static str,
}

impl fmt::Display for Weton {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.hari, self.pasaran)
    }
}

/// Hitung `Weton` (hari + pasaran) untuk tanggal Masehi tertentu tanpa alokasi heap.
#[inline]
pub fn weton(date: NaiveDate) -> Weton {
    Weton {
        hari: day_name(date.weekday()),
        pasaran: pasaran(date),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_weton_required_vectors() {
        let proklamasi = NaiveDate::from_ymd_opt(1945, 8, 17).unwrap();
        assert_eq!(weton(proklamasi).to_string(), "Jumat Legi");

        let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
        assert_eq!(weton(epoch).to_string(), "Kamis Wage");

        let akhir_2026 = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        assert_eq!(weton(akhir_2026).to_string(), "Kamis Pahing");
    }
}
