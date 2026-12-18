//! Engine `#[view_composer("backend.*")]` dengan glob terkompilasi saat `boot()`,
//! memoization per-request (dijalankan maksimal 1x per request meskipun layout + partial cocok),
//! serta cache TTL opsional berbasis `Arc<serde_json::Value>`.

use crate::core::error::AppError;
use crate::core::runtime::Ctx;
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, RwLock};
use std::time::Duration;

/// Matcher glob ringan yang dikompilasi sekali saat registrasi/`boot()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompiledGlob {
    All,
    Exact(String),
    Prefix(String),
    DotPrefix(String),
    Suffix(String),
}

impl CompiledGlob {
    pub fn compile(pattern: &str) -> Self {
        let p = pattern.trim();
        if p == "*" {
            Self::All
        } else if let Some(prefix) = p.strip_suffix(".*") {
            Self::DotPrefix(prefix.to_string())
        } else if let Some(prefix) = p.strip_suffix('*') {
            Self::Prefix(prefix.to_string())
        } else if let Some(suffix) = p.strip_prefix('*') {
            Self::Suffix(suffix.to_string())
        } else {
            Self::Exact(p.to_string())
        }
    }

    pub fn matches(&self, template: &str) -> bool {
        match self {
            Self::All => true,
            Self::Exact(s) => template == s,
            Self::Prefix(p) => template.starts_with(p),
            Self::DotPrefix(p) => {
                template == p
                    || (template.starts_with(p)
                        && template.as_bytes().get(p.len()) == Some(&b'.'))
            }
            Self::Suffix(s) => template.ends_with(s),
        }
    }
}

pub type ComposerFut<'a> = Pin<Box<dyn Future<Output = Result<Value, AppError>> + Send + 'a>>;
pub type ComposerHandler = fn(&Ctx) -> ComposerFut<'_>;

/// Metadata statis untuk auto-registrasi via `inventory::submit!` dari `#[view_composer]`.
pub struct ViewComposerEntry {
    pub id: &'static str,
    pub pattern: &'static str,
    pub var_name: &'static str,
    pub cache_secs: Option<u64>,
    pub cache_key: Option<&'static str>,
    pub handler: ComposerHandler,
}

inventory::collect!(ViewComposerEntry);

struct RegisteredComposer {
    id: &'static str,
    matcher: CompiledGlob,
    var_name: &'static str,
    cache_secs: Option<u64>,
    cache_key: Option<&'static str>,
    handler: ComposerHandler,
}

static COMPOSERS: LazyLock<RwLock<Vec<RegisteredComposer>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));

type TtlCacheEntry = (u64, std::time::Instant, Arc<Value>);
type TtlCacheMap = HashMap<String, TtlCacheEntry>;
type MatchedComposer = (
    &'static str,
    &'static str,
    Option<u64>,
    Option<&'static str>,
    ComposerHandler,
);

static TTL_CACHE: LazyLock<RwLock<TtlCacheMap>> = LazyLock::new(|| RwLock::new(HashMap::new()));

/// Daftarkan seluruh `#[view_composer]` yang dikumpulkan `inventory` saat `boot()`.
pub fn boot_view_composers() {
    let Ok(mut list) = COMPOSERS.write() else {
        return;
    };
    for entry in inventory::iter::<ViewComposerEntry> {
        if list.iter().any(|c| c.id == entry.id) {
            continue;
        }
        list.push(RegisteredComposer {
            id: entry.id,
            matcher: CompiledGlob::compile(entry.pattern),
            var_name: entry.var_name,
            cache_secs: entry.cache_secs,
            cache_key: entry.cache_key,
            handler: entry.handler,
        });
    }
}

/// Daftarkan composer secara programatik (kompilasi glob dilakukan satu kali saat registrasi).
pub fn register_composer(
    id: &'static str,
    pattern: &str,
    var_name: &'static str,
    cache_secs: Option<u64>,
    cache_key: Option<&'static str>,
    handler: ComposerHandler,
) {
    if let Ok(mut list) = COMPOSERS.write() {
        if let Some(existing) = list.iter_mut().find(|c| c.id == id) {
            existing.matcher = CompiledGlob::compile(pattern);
            existing.var_name = var_name;
            existing.cache_secs = cache_secs;
            existing.cache_key = cache_key;
            existing.handler = handler;
        } else {
            list.push(RegisteredComposer {
                id,
                matcher: CompiledGlob::compile(pattern),
                var_name,
                cache_secs,
                cache_key,
                handler,
            });
        }
    }
}

/// Bersihkan cache TTL composer (berguna untuk pengujian atau invalidasi manual).
pub fn clear_composer_cache() {
    if let Ok(mut map) = TTL_CACHE.write() {
        map.clear();
    }
}

/// Jalankan composer yang cocok untuk `template` dengan memoization per-request di dalam `Ctx`.
///
/// Rendering layout dan beberapa partial yang cocok dalam satu request hanya mengeksekusi
/// callback composer tepat 1 kali. Error DB/service diteruskan via `?` (tidak pernah ditelan).
pub async fn resolve_for_template(
    ctx: &Ctx,
    template: &str,
) -> Result<Vec<(&'static str, Arc<Value>)>, AppError> {
    boot_view_composers();

    let matched: Vec<MatchedComposer> = {
        let Ok(list) = COMPOSERS.read() else {
            return Ok(Vec::new());
        };
        list.iter()
            .filter(|c| c.matcher.matches(template))
            .map(|c| (c.id, c.var_name, c.cache_secs, c.cache_key, c.handler))
            .collect()
    };

    let mut out = Vec::with_capacity(matched.len());
    for (id, var_name, cache_secs, cache_key_opt, handler) in matched {
        if let Some(cached_arc) = ctx.get_memoized_composer(id).await {
            out.push((var_name, cached_arc));
            continue;
        }

        if let Some(secs) = cache_secs {
            let key = cache_key_opt.unwrap_or(id).to_string();
            let cached_hit = TTL_CACHE
                .read()
                .ok()
                .and_then(|map| map.get(&key).cloned());
            if let Some((ttl, inserted_at, arc_val)) = cached_hit {
                if inserted_at.elapsed() < Duration::from_secs(ttl) {
                    ctx.set_memoized_composer(id, Arc::clone(&arc_val)).await;
                    out.push((var_name, arc_val));
                    continue;
                }
            }
            let val = handler(ctx).await?;
            let arc_val = Arc::new(val);
            if let Ok(mut map) = TTL_CACHE.write() {
                if map.len() >= 512 {
                    map.retain(|_, (t, ins, _)| ins.elapsed() < Duration::from_secs(*t));
                }
                map.insert(key, (secs, std::time::Instant::now(), Arc::clone(&arc_val)));
            }
            ctx.set_memoized_composer(id, Arc::clone(&arc_val)).await;
            out.push((var_name, arc_val));
        } else {
            let val = handler(ctx).await?;
            let arc_val = Arc::new(val);
            ctx.set_memoized_composer(id, Arc::clone(&arc_val)).await;
            out.push((var_name, arc_val));
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestApp;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static BACKEND_CALLS: AtomicUsize = AtomicUsize::new(0);

    #[tokio::test]
    async fn wave4_view_composer_memoizes_per_request_and_propagates_errors() {
        clear_composer_cache();
        BACKEND_CALLS.store(0, Ordering::SeqCst);

        register_composer("w4_backend_menu", "backend.*", "sidebar_menu", None, None, |_ctx| {
            Box::pin(async {
                BACKEND_CALLS.fetch_add(1, Ordering::SeqCst);
                Ok(serde_json::json!(["Dashboard", "Posts"]))
            })
        });

        let app = TestApp::new().await;
        let ctx = Ctx::for_test(app.state.clone());

        for tpl in [
            "backend.layouts.app",
            "backend.partials.sidebar",
            "backend.partials.nav",
            "backend.posts.index",
        ] {
            let vars = resolve_for_template(&ctx, tpl).await.unwrap();
            assert!(vars.iter().any(|(k, _)| *k == "sidebar_menu"));
        }
        assert_eq!(BACKEND_CALLS.load(Ordering::SeqCst), 1);

        let ctx_front = Ctx::for_test(app.state.clone());
        let front_vars = resolve_for_template(&ctx_front, "frontend.home").await.unwrap();
        assert!(front_vars.is_empty());
        assert_eq!(BACKEND_CALLS.load(Ordering::SeqCst), 1);

        register_composer("w4_failing_composer", "admin.*", "stats", None, None, |_ctx| {
            Box::pin(async {
                Err(AppError::DatabaseError(sqlx::Error::Protocol("db down".into())))
            })
        });
        let ctx_err = Ctx::for_test(app.state.clone());
        let err = resolve_for_template(&ctx_err, "admin.dashboard").await.unwrap_err();
        assert!(matches!(err, AppError::DatabaseError(_)));
    }
}
