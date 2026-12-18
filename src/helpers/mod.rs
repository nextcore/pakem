//! Koleksi helper dasar Pakem agar kode aplikasi bersih dan mudah dibaca.
//!
//! English: Core Pakem helpers for text, numbers, dates, collections, search, and numbering.

pub mod collection;
pub mod date;
pub mod number;
pub mod numbering;
pub mod publish;
pub mod search;
pub mod text;

pub use collection::RowsExt;
pub use numbering::{render_pattern, roman_month, scope_from_pattern, Number, NumberError};
pub use publish::{resolve_publish_date, PublishStatus};
pub use search::{Search, SearchMode};

pub use date::{
    date_id, date_iso, date_long, date_short, day_name, month_name, now_in, now_wib, parse_date,
    parse_datetime, today, today_wib, Zone,
};
pub use number::{
    digits_to_int, parse_decimal, parse_decimal_id, rupiah, terbilang, terbilang_rupiah, thousands,
};
pub use text::{digits, first_number, limit, mask, pad_left, slug};

#[cfg(doctest)]
#[doc = include_str!("../../docs/documentations/recipes.md")]
mod _recipes_doctests {}
