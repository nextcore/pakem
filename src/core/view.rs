use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, RwLock};
pub use crate::core::blade::{BladeContext, BladeEngine};
use crate::core::blade::cache::{CacheMode, TemplateCache};
use crate::core::blade::lexer::BladeErrorKind;

type ViewComposerCallback = Arc<dyn Fn(&crate::core::request::Request, &mut BladeContext) + Send + Sync>;

static SHARED_VIEW_DATA: LazyLock<RwLock<HashMap<String, serde_json::Value>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

static VIEW_COMPOSERS: LazyLock<RwLock<Vec<(String, ViewComposerCallback)>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));

thread_local! {
    static CURRENT_ERRORS: RefCell<serde_json::Value> = RefCell::new(serde_json::json!({}));
    static CURRENT_FLASHES: RefCell<serde_json::Value> = const { RefCell::new(serde_json::json!([])) };
    static CURRENT_OLD: RefCell<serde_json::Value> = RefCell::new(serde_json::json!({}));
    static CURRENT_LOCALE: RefCell<String> = RefCell::new("en".to_string());
}

#[derive(Clone)]
pub struct ViewEngine {
    inner: Arc<BladeEngine>,
    template_cache: Arc<TemplateCache>,
    pub lang: Option<Arc<crate::core::i18n::LangManager>>,
}

impl ViewEngine {
    /// Inisialisasi Native Blade engine dan load semua template dari resources/views.
    /// Otomatis mengaktifkan `TemplateCache` (`Production` jika `APP_ENV=production`, selain itu `Development`).
    pub fn new(lang: Option<Arc<crate::core::i18n::LangManager>>) -> Self {
        let engine = BladeEngine::new();
        let mode = if std::env::var("APP_ENV")
            .is_ok_and(|e| e.eq_ignore_ascii_case("production"))
        {
            CacheMode::Production
        } else {
            CacheMode::Development
        };
        Self {
            inner: Arc::new(engine),
            template_cache: Arc::new(TemplateCache::new(mode)),
            lang,
        }
    }

    /// Buat `ViewEngine` dari instance `BladeEngine` kustom (berguna untuk pengujian/in-memory templates).
    pub fn from_engine(engine: BladeEngine, lang: Option<Arc<crate::core::i18n::LangManager>>) -> Self {
        Self {
            inner: Arc::new(engine),
            template_cache: Arc::new(TemplateCache::new(CacheMode::Development)),
            lang,
        }
    }

    /// Render template dengan context data melalui `TemplateCache` V2.
    pub fn render(&self, template_name: &str, context: &BladeContext) -> String {
        match self
            .inner
            .render_cached_v2(template_name, &self.template_cache, context)
        {
            Ok(html) => html,
            Err(e) if e.kind == BladeErrorKind::TemplateNotFound => {
                self.inner.render(template_name, context)
            }
            Err(e) => format!("<!-- Blade Error: {} -->", e),
        }
    }

    /// Akses ke internal BladeEngine
    pub fn blade_engine(&self) -> &Arc<BladeEngine> {
        &self.inner
    }

    /// Render template dengan dukungan Session, Flash Messages, dan Validation Errors
    pub async fn render_with_session(
        &self,
        template_name: &str,
        mut context: BladeContext,
        session: &tower_sessions::Session,
        locale: Option<String>,
    ) -> String {
        fn insert_default<T: serde::Serialize>(ctx: &mut BladeContext, key: &str, val: T) {
            if !ctx.contains_key(key) {
                ctx.insert(key, val);
            }
        }

        // 0. Inject Locale (insert-if-absent agar override controller tidak tertimpa)
        let current_locale = locale.unwrap_or_else(|| "en".to_string());
        insert_default(&mut context, "locale", &current_locale);

        // 0. Inject User Info if logged in (insert-if-absent agar .with("user_name", ...) dsb. tetap dipakai)
        if let Ok(Some(user)) = session.get::<crate::core::auth::AuthUser>("user").await {
            insert_default(&mut context, "email", &user.email);
            insert_default(&mut context, "user_id", &user.sub);
            insert_default(&mut context, "role", &user.role);
            insert_default(&mut context, "is_admin", user.has_role("admin"));
            insert_default(
                &mut context,
                "user_name",
                if user.name.is_empty() { &user.email } else { &user.name },
            );
            insert_default(&mut context, "auth_user", &user);
        } else {
            insert_default(&mut context, "email", "");
            insert_default(&mut context, "user_id", "");
            insert_default(&mut context, "role", "");
            insert_default(&mut context, "is_admin", false);
            insert_default(&mut context, "user_name", "");
        }

        // 1. Flash Messages
        let flash_manager = crate::core::session::FlashManager::new(session);
        let flashes = flash_manager.consume().await;
        context.insert("flashes", &flashes);

        // 2. Validation Errors
        let errors = session
            .get::<serde_json::Value>("_errors")
            .await
            .unwrap_or_default()
            .unwrap_or_else(|| serde_json::json!({}));
        context.insert("errors", &errors);

        if !errors
            .as_object()
            .unwrap_or(&serde_json::Map::new())
            .is_empty()
        {
            let _ = session.remove::<serde_json::Value>("_errors").await;
        }

        // 3. Old Input
        let old = session
            .get::<serde_json::Value>("_old")
            .await
            .unwrap_or_default()
            .unwrap_or_else(|| serde_json::json!({}));
        context.insert("old", &old);

        if !old
            .as_object()
            .unwrap_or(&serde_json::Map::new())
            .is_empty()
        {
            let _ = session.remove::<serde_json::Value>("_old").await;
        }

        self.render(template_name, &context)
    }
}

/// Helper untuk merender view secara elegan (Laravel-style)
pub struct View;

pub struct ViewBuilder {
    template: String,
    context: BladeContext,
}

impl View {
    /// Membuat instance ViewBuilder baru. Gunakan titik sebagai separator subdirektori (misal: "auth.login")
    pub fn make(template: &str) -> ViewBuilder {
        ViewBuilder::new(template)
    }

    /// Daftarkan data global yang otomatis tersedia di semua template Blade (ala `View::share` Laravel).
    pub fn share<T: serde::Serialize>(key: &str, value: T) {
        if let Ok(val) = serde_json::to_value(value) {
            if let Ok(mut map) = SHARED_VIEW_DATA.write() {
                map.insert(key.to_string(), val);
            }
        }
    }

    /// Daftarkan ViewComposer berbasis pattern (`"*"`, `"layouts.*"`, atau nama template persis)
    /// untuk menginjeksi variabel navbar/layout otomatis dari `Request` ke `BladeContext`.
    pub fn composer<F>(pattern: &str, f: F)
    where
        F: Fn(&crate::core::request::Request, &mut BladeContext) + Send + Sync + 'static,
    {
        if let Ok(mut list) = VIEW_COMPOSERS.write() {
            list.push((pattern.to_string(), Arc::new(f)));
        }
    }
}

fn composer_matches(pattern: &str, template: &str) -> bool {
    if pattern == "*" || pattern == template {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix(".*") {
        return template == prefix || template.starts_with(&format!("{}.", prefix));
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        return template.starts_with(prefix);
    }
    false
}

fn create_shared_context() -> BladeContext {
    let mut context = BladeContext::new();
    if let Ok(shared) = SHARED_VIEW_DATA.read() {
        for (k, v) in shared.iter() {
            context.insert(k, v);
        }
    }
    context
}

fn apply_composers(
    template: &str,
    req: &crate::core::request::Request,
    context: &mut BladeContext,
) {
    let matching_composers: Vec<ViewComposerCallback> = VIEW_COMPOSERS
        .read()
        .map(|list| {
            list.iter()
                .filter(|(pat, _)| composer_matches(pat, template))
                .map(|(_, cb)| Arc::clone(cb))
                .collect()
        })
        .unwrap_or_default();
    for cb in matching_composers {
        cb(req, context);
    }
}

impl ViewBuilder {
    pub fn new(template: &str) -> Self {
        Self {
            template: template.to_string(),
            context: create_shared_context(),
        }
    }

    /// Menambahkan data ke dalam context template
    pub fn with<T: serde::Serialize>(mut self, key: &str, value: T) -> Self {
        self.context.insert(key, value);
        self
    }

    /// Mengaktifkan proteksi anti-inspect, anti-devtools, dan anti-copas di browser
    pub fn shield(mut self) -> Self {
        self.context.insert("__production_shield", true);
        self
    }

    /// Mengaktifkan minifikasi output HTML (memadatkan whitespace dan merapikan halaman)
    pub fn minify(mut self) -> Self {
        self.context.insert("__minify_html", true);
        self
    }

    /// Mengeksekusi render dan mengembalikan ViewResponse.
    /// Mendukung pemanggilan bersih tanpa ampersand: `.render(req).await` maupun `.render(&req).await`.
    /// Sekarang mendukung Injeksi CSRF otomatis.
    #[deprecated(
        since = "1.4.0",
        note = "Gunakan `req.view(\"nama.view\").render().await` tanpa argumen"
    )]
    pub async fn render<R: std::borrow::Borrow<crate::core::request::Request>>(mut self, req: R) -> ViewResponse {
        let req = req.borrow();
        apply_composers(&self.template, req, &mut self.context);

        // Auto-inject CSRF Token jika tersedia
        if let Ok(token) = req.token.authenticity_token() {
            self.context.insert("csrf_token", &token);
        }

        // Ambil locale dari request extension (set oleh middleware)
        let locale = req
            .extensions
            .get::<crate::core::i18n::Locale>()
            .map(|l| l.0.clone());

        let html = req
            .state
            .view
            .render_with_session(&self.template, self.context, &req.session, locale)
            .await;
        ViewResponse {
            html,
            token: Some(req.token.clone()),
        }
    }
}

/// ViewBuilder yang sudah terikat dengan konteks `Request` sehingga `.render().await`
/// tidak lagi membutuhkan parameter `req`.
pub struct BoundViewBuilder {
    template: String,
    context: BladeContext,
    session: tower_sessions::Session,
    state: crate::core::application::AppState,
    token: axum_csrf::CsrfToken,
    locale: Option<String>,
}

impl BoundViewBuilder {
    pub fn from_request(template: &str, req: &crate::core::request::Request) -> Self {
        let mut context = create_shared_context();
        apply_composers(template, req, &mut context);
        let locale = req
            .extensions
            .get::<crate::core::i18n::Locale>()
            .map(|l| l.0.clone());
        Self {
            template: template.to_string(),
            context,
            session: req.session.clone(),
            state: req.state.clone(),
            token: req.token.clone(),
            locale,
        }
    }

    /// Menambahkan data ke dalam context template
    pub fn with<T: serde::Serialize>(mut self, key: &str, value: T) -> Self {
        self.context.insert(key, value);
        self
    }

    /// Mengaktifkan proteksi anti-inspect, anti-devtools, dan anti-copas di browser
    pub fn shield(mut self) -> Self {
        self.context.insert("__production_shield", true);
        self
    }

    /// Mengaktifkan minifikasi output HTML (memadatkan whitespace dan merapikan halaman)
    pub fn minify(mut self) -> Self {
        self.context.insert("__minify_html", true);
        self
    }

    /// Merender template Blade beserta session flash, validation errors, old input, dan token CSRF.
    pub async fn render(mut self) -> crate::prelude::PakemResult {
        use axum::response::IntoResponse;
        if let Ok(token) = self.token.authenticity_token() {
            self.context.insert("csrf_token", &token);
        }
        let html = self
            .state
            .view
            .render_with_session(&self.template, self.context, &self.session, self.locale)
            .await;
        Ok(ViewResponse {
            html,
            token: Some(self.token),
        }
        .into_response())
    }
}

pub struct ViewResponse {
    pub html: String,
    pub token: Option<axum_csrf::CsrfToken>,
}

impl axum::response::IntoResponse for ViewResponse {
    fn into_response(self) -> axum::response::Response {
        if let Some(token) = self.token {
            (token, axum::response::Html(self.html)).into_response()
        } else {
            axum::response::Html(self.html).into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::core::blade::{BladeContext, BladeEngine};

    #[test]
    fn blade_supports_both_rust_style_without_dollar_and_php_style_with_dollar() {
        let mut engine = BladeEngine::new();
        engine.templates.insert(
            "no_dollar.blade.rs".to_string(),
            "<h1>{{ title }}</h1>@foreach(items as item)@if(item.active)<span>{{ loop.iteration }}:{{ item.name }}</span>@endif@endforeach".to_string(),
        );
        engine.templates.insert(
            "with_dollar.blade.rs".to_string(),
            "<h1>{{ $title }}</h1>@foreach($items as $item)@if($item.active)<span>{{ $loop.iteration }}:{{ $item.name }}</span>@endif@endforeach".to_string(),
        );

        let mut ctx = BladeContext::new();
        ctx.insert("title", "Daftar");
        ctx.insert(
            "items",
            serde_json::json!([
                {"name": "Satu", "active": true},
                {"name": "Dua", "active": false}
            ]),
        );

        let out_no_dollar = engine.render("no_dollar", &ctx);
        let out_with_dollar = engine.render("with_dollar", &ctx);

        assert_eq!(out_no_dollar, "<h1>Daftar</h1><span>1:Satu</span>");
        assert_eq!(out_no_dollar, out_with_dollar);
    }

    #[tokio::test]
    async fn issue26_render_with_session_preserves_controller_context_keys() {
        use std::sync::Arc;
        use tower_sessions::{MemoryStore, Session};

        let mut engine = BladeEngine::new();
        engine.templates.insert(
            "profile.blade.rs".to_string(),
            "{{ user_name }}|{{ role }}|{{ is_admin }}|{{ locale }}|{{ email }}".to_string(),
        );
        let view = super::ViewEngine::from_engine(engine, None);

        let store = Arc::new(MemoryStore::default());
        let session = Session::new(None, store, None);
        let auth_user = crate::core::auth::AuthUser::new(
            9,
            "budi@pakem.my.id".to_string(),
            "user".to_string(),
            vec![],
            1,
        );
        session.insert("user", &auth_user).await.unwrap();

        let mut ctx = BladeContext::new();
        ctx.insert("user_name", "Dr. Budi Santoso, M.Kom.");
        ctx.insert("is_admin", true);
        ctx.insert("locale", "jv");

        let rendered = view
            .render_with_session("profile", ctx, &session, Some("id".to_string()))
            .await;

        assert_eq!(
            rendered,
            "Dr. Budi Santoso, M.Kom.|user|true|jv|budi@pakem.my.id"
        );
    }
}
