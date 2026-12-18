//! Runtime untuk WP5: `Page`, `DateRange`, `Applies<M>`, dan transformasi `Resource`.

use crate::core::error::AppError;
use crate::core::runtime::{Ctx, FromContext, IntoReply, Reply, reply_data};
use crate::database::model::Model;
use crate::database::orm::{LengthAwarePaginator, QueryBuilder};
use axum::{Json, response::IntoResponse};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;

/// Batas atas bawaan `per_page` untuk paginasi `Page`.
pub const DEFAULT_PER_PAGE: usize = 15;
pub const MAX_PER_PAGE: usize = 100;

/// Parameter paginasi tervalidasi dari query string (`?page=1&per_page=15`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Page {
    #[serde(default = "default_page")]
    pub page: usize,
    #[serde(default = "default_per_page")]
    pub per_page: usize,
}

fn default_page() -> usize {
    1
}

fn default_per_page() -> usize {
    DEFAULT_PER_PAGE
}

impl Default for Page {
    fn default() -> Self {
        Self {
            page: 1,
            per_page: DEFAULT_PER_PAGE,
        }
    }
}

impl Page {
    /// Normalisasi nilai `page` (minimal 1) dan `per_page` (minimal 1, maksimal `max_per_page`).
    pub fn clamp(self, max_per_page: usize) -> Self {
        let cap = if max_per_page == 0 {
            MAX_PER_PAGE
        } else {
            max_per_page
        };
        let page = self.page.max(1);
        let per_page = if self.per_page == 0 {
            DEFAULT_PER_PAGE.min(cap)
        } else {
            self.per_page.min(cap)
        };
        Self { page, per_page }
    }

    /// Parse `page` & `per_page` dari query string mentah dengan batas atas 100.
    pub fn from_query_str(query: &str) -> Self {
        let parsed = serde_urlencoded::from_str::<Page>(query).unwrap_or_default();
        parsed.clamp(MAX_PER_PAGE)
    }
}

impl FromContext for Page {
    async fn from_context(ctx: &Ctx) -> Result<Self, AppError> {
        Ok(Self::from_query_str(ctx.query_raw()))
    }
}

/// Rentang tanggal dari query string (`?{field}_from=...&{field}_to=...`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DateRange {
    pub from: Option<String>,
    pub to: Option<String>,
}

impl DateRange {
    /// Ambil `{prefix}_from` dan `{prefix}_to` dari query string.
    pub fn from_query_with_prefix(query: &str, prefix: &str) -> Option<Self> {
        let pairs: Vec<(String, String)> = serde_urlencoded::from_str(query).unwrap_or_default();
        let from_key = format!("{}_from", prefix);
        let to_key = format!("{}_to", prefix);
        let mut from = None;
        let mut to = None;
        for (k, v) in pairs {
            if k == from_key && !v.trim().is_empty() {
                from = Some(v);
            } else if k == to_key && !v.trim().is_empty() {
                to = Some(v);
            }
        }
        if from.is_none() && to.is_none() {
            None
        } else {
            Some(Self { from, to })
        }
    }
}

/// Trait yang diturunkan oleh `#[filter(model = ...)]` untuk menerapkan filter ke `QueryBuilder`.
pub trait Applies<M: Model> {
    fn apply_to<'a>(&self, qb: QueryBuilder<'a, M>) -> Result<QueryBuilder<'a, M>, AppError>;

    fn page(&self) -> Page {
        Page::default()
    }
}

/// Terapkan opsi `#[sort(allow = "...", default = "...")]` dengan whitelist kolom ketat (422 jika ditolak).
pub fn apply_sort_whitelisted<'a, M: Model>(
    qb: QueryBuilder<'a, M>,
    raw_sort: Option<&str>,
    allowed: &[&str],
    default_sort: Option<&str>,
) -> Result<QueryBuilder<'a, M>, AppError> {
    let selected = raw_sort
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(default_sort);
    let Some(spec) = selected else {
        return Ok(qb);
    };
    let (col, dir) = if let Some(c) = spec.strip_prefix('-') {
        (c.trim(), "DESC")
    } else {
        (spec.trim(), "ASC")
    };
    if !allowed.contains(&col) {
        let mut errors = HashMap::new();
        errors.insert(
            "sort".to_string(),
            vec![format!("Kolom pengurutan '{}' tidak diizinkan", col)],
        );
        return Err(AppError::ValidationMap {
            message: "Validasi gagal.".to_string(),
            errors,
        });
    }
    Ok(qb.order_by(col, dir))
}

/// Trait transformasi item menjadi `serde_json::Value` sesuai atribut `#[resource(...)]`.
pub trait JsonResourceValue {
    fn to_resource_json(&self) -> serde_json::Value;
}

/// Hasil paginasi yang sudah dipetakan ke tipe `Resource` (`#[derive(Resource)]`).
#[derive(Debug, Clone)]
pub struct ResourcePage<R> {
    pub items: Vec<R>,
    pub total: i64,
    pub per_page: usize,
    pub current_page: usize,
    pub last_page: usize,
}

impl<R: JsonResourceValue> IntoReply for ResourcePage<R> {
    fn into_reply(self) -> Reply {
        let data: Vec<serde_json::Value> = self
            .items
            .iter()
            .map(JsonResourceValue::to_resource_json)
            .collect();
        Ok(Json(json!({
            "success": true,
            "data": data,
            "meta": {
                "current_page": self.current_page,
                "per_page": self.per_page,
                "total": self.total,
                "last_page": self.last_page,
                "has_more": self.current_page < self.last_page
            }
        }))
        .into_response())
    }
}

/// Ekstensi untuk memetakan `LengthAwarePaginator<M>` menjadi `ResourcePage<R>` tanpa turbofish.
pub trait PaginatorResourceExt<M> {
    fn resource<R: From<M> + JsonResourceValue>(self) -> ResourcePage<R>;
    fn into_resource<R: From<M> + JsonResourceValue>(self) -> ResourcePage<R>
    where
        Self: Sized,
    {
        self.resource()
    }
}

impl<M> PaginatorResourceExt<M> for LengthAwarePaginator<M> {
    fn resource<R: From<M> + JsonResourceValue>(self) -> ResourcePage<R> {
        let _ = reply_data::<()>;
        ResourcePage {
            items: self.items.into_iter().map(R::from).collect(),
            total: self.total,
            per_page: self.per_page,
            current_page: self.current_page,
            last_page: self.last_page,
        }
    }
}

/// Ekstensi untuk memetakan satu instance [`Model`] langsung menjadi `Resource` (`model.resource::<PostResource>()`).
pub trait ModelResourceExt: Sized {
    fn resource<R: From<Self> + JsonResourceValue>(self) -> R {
        R::from(self)
    }
}

impl<M: Model> ModelResourceExt for M {}
