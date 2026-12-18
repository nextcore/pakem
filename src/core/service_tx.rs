//! Runtime untuk WP6: transaksi ambient (`#[transactional]` + savepoint) dan jejak audit (`#[audit]`).

use crate::core::error::AppError;
use crate::core::runtime::{db, try_current_ctx};
use crate::database::audit::Audit;
use crate::database::transaction::TableQueryBuilder;
use axum::extract::ConnectInfo;
use serde_json::{Map, Value};
use std::future::Future;
use std::net::SocketAddr;

pub use crate::database::ambient::{TxHook, current_tx, tx_on_commit, tx_on_rollback};

/// Akses query builder tabel di dalam transaksi ambient aktif, atau mulai transaksi dari `db()`.
pub async fn table(name: &'static str) -> Result<TableQueryBuilder, AppError> {
    if let Some(active) = current_tx() {
        return Ok(active.table(name));
    }
    let pool = db()?;
    let tx = pool.begin_transaction().await?;
    Ok(tx.table(name))
}

/// Jalankan blok async di dalam transaksi ambient (`#[transactional]`).
///
/// - `Ok(v)` -> commit (atau lanjutkan ke transaksi luar jika bersarang) dan jalankan `tx_on_commit` FIFO.
/// - `Err(e)` atau panic -> rollback (atau `ROLLBACK TO SAVEPOINT` jika bersarang) dan jalankan `tx_on_rollback` LIFO.
pub async fn run_transactional<T, F, Fut>(f: F) -> Result<T, AppError>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, AppError>>,
{
    let pool = db()?;
    crate::database::ambient::run_transactional_on(&pool, f).await
}

/// Ambil IP klien dari sumber tepercaya (`ConnectInfo<SocketAddr>` di `parts.extensions`),
/// bukan header `X-Forwarded-For` mentah yang bisa dipalsukan.
pub fn trusted_client_ip() -> Option<String> {
    let ctx = try_current_ctx().ok()?;
    ctx.parts()
        .extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip().to_string())
}

/// Catat jejak audit setelah aksi berhasil (`Ok`), menyaring field sensitif pada `skip`.
pub async fn record_audit(
    action: &str,
    auditable_type: &str,
    payload: Value,
    skip_fields: &[&str],
) {
    let Ok(pool) = db() else {
        return;
    };
    let user_id = match try_current_ctx() {
        Ok(ctx) => ctx.user().await.map(|u| u.id()),
        Err(_) => None,
    };
    let ip = trusted_client_ip();

    let sanitized = match payload {
        Value::Object(mut map) => {
            for k in skip_fields {
                map.remove(*k);
            }
            redact_nested(&mut map, skip_fields);
            Value::Object(map)
        }
        other => other,
    };

    let _ = Audit::record(&pool)
        .on(auditable_type, 0)
        .action(action)
        .by_user(user_id)
        .new_values(sanitized)
        .ip(ip.as_deref())
        .save()
        .await;
}

fn redact_nested(map: &mut Map<String, Value>, skip_fields: &[&str]) {
    for val in map.values_mut() {
        if let Value::Object(inner) = val {
            for k in skip_fields {
                inner.remove(*k);
            }
            redact_nested(inner, skip_fields);
        }
    }
}
