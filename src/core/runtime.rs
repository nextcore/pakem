//! Kontrak runtime untuk Phase 9 (`#[controller]`, `#[request]`, `#[service]`).
//!
//! Menyediakan:
//! - [`Ctx`]: satu-satunya extractor Axum pada handler hasil macro (lazy session & user).
//! - [`Reply`] dan [`IntoReply`]: konversi nilai kembalian handler menjadi HTTP response.
//! - [`FromContext`] dan [`FromRoute`]: ekstraksi parameter berbasis tipe dan `{placeholder}`.
//! - Konteks ambient (`task_local!`): [`db`], [`user`], [`view`], [`redirect`], [`back`], [`spawn`].

use crate::core::application::AppState;
use crate::core::auth::AuthUser;
use crate::core::blade::BladeContext;
use crate::core::error::AppError;
use crate::core::request::Request;
use crate::core::response::Redirect;
use crate::database::connection::DatabasePool;
use crate::database::orm::LengthAwarePaginator;
use axum::{
    Json,
    body::Body,
    extract::{FromRef, FromRequest, FromRequestParts, RawPathParams},
    http::{StatusCode, header, request::Parts},
    response::{Html, IntoResponse, Response},
};
use axum_csrf::CsrfToken;
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use tokio::sync::{Mutex, OnceCell};
use tower_sessions::Session;
use uuid::Uuid;

/// Alias tipe kembalian standar handler controller Phase 9.
pub type Reply = Result<Response, AppError>;

/// Mode format respons untuk handler controller (`api` JSON atau `web` HTML/redirect).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResponseMode {
    #[default]
    Api,
    Web,
}

struct CtxInner {
    parts: Parts,
    body: Mutex<Option<Body>>,
    route: HashMap<String, String>,
    state: AppState,
    session: Option<Session>,
    csrf_token: Option<CsrfToken>,
    user: OnceCell<Option<AuthUser>>,
    composer_memo: Mutex<HashMap<&'static str, Arc<serde_json::Value>>>,
    mode: ResponseMode,
}

/// Satu-satunya extractor Axum pada handler hasil macro Phase 9.
///
/// `Ctx` bersifat *lazy*: `session` dan `user` hanya dibaca saat diminta,
/// sehingga endpoint stateless/JWT murni tidak membayar biaya baca session.
#[derive(Clone)]
pub struct Ctx(Arc<CtxInner>);

impl Ctx {
    /// Buat [`Ctx`] baru dari komponen request (digunakan oleh extractor & pengujian).
    pub fn from_parts_and_body(
        parts: Parts,
        body: Body,
        route: HashMap<String, String>,
        state: AppState,
        session: Option<Session>,
        csrf_token: Option<CsrfToken>,
        mode: ResponseMode,
    ) -> Self {
        Self(Arc::new(CtxInner {
            parts,
            body: Mutex::new(Some(body)),
            route,
            state,
            session,
            csrf_token,
            user: OnceCell::new(),
            composer_memo: Mutex::new(HashMap::new()),
            mode,
        }))
    }

    /// Ambil hasil `#[view_composer]` yang sudah di-memoize untuk request ini.
    pub(crate) async fn get_memoized_composer(&self, id: &'static str) -> Option<Arc<serde_json::Value>> {
        let map = self.0.composer_memo.lock().await;
        map.get(id).cloned()
    }

    /// Simpan hasil `#[view_composer]` ke memoization per-request.
    pub(crate) async fn set_memoized_composer(&self, id: &'static str, val: Arc<serde_json::Value>) {
        let mut map = self.0.composer_memo.lock().await;
        map.insert(id, val);
    }

    /// Buat [`Ctx`] minimal untuk kebutuhan pengujian unit/service tanpa server HTTP.
    pub fn for_test(state: AppState) -> Self {
        let req = axum::http::Request::builder()
            .uri("/")
            .body(Body::empty())
            .unwrap_or_else(|_| axum::http::Request::new(Body::empty()));
        let (parts, body) = req.into_parts();
        Self::from_parts_and_body(
            parts,
            body,
            HashMap::new(),
            state,
            None,
            None,
            ResponseMode::Api,
        )
    }

    /// Akses `AppState` aplikasi.
    pub fn state(&self) -> &AppState {
        &self.0.state
    }

    /// Akses pool database utama.
    pub fn db(&self) -> &DatabasePool {
        self.0.state.db()
    }

    /// Mode respons aktif (`Api` atau `Web`).
    pub fn mode(&self) -> ResponseMode {
        self.0.mode
    }

    /// Akses `http::request::Parts` request.
    pub fn parts(&self) -> &Parts {
        &self.0.parts
    }

    /// Akses `HeaderMap` request.
    pub fn headers(&self) -> &axum::http::HeaderMap {
        &self.0.parts.headers
    }

    /// Ambil query string mentah dari URI.
    pub fn query_raw(&self) -> &str {
        self.0.parts.uri.query().unwrap_or("")
    }

    /// Ambil nilai `{placeholder}` dari path route.
    pub fn route(&self, name: &str) -> Result<&str, AppError> {
        self.0
            .route
            .get(name)
            .map(String::as_str)
            .ok_or_else(|| AppError::BadRequest(format!("Parameter rute '{}' tidak ditemukan", name)))
    }

    /// Ambil body HTTP sekali saja untuk extractor payload (`#[request]`).
    pub async fn take_body(&self) -> Result<Body, AppError> {
        let mut guard = self.0.body.lock().await;
        guard.take().ok_or_else(|| {
            AppError::BadRequest("Body request sudah dikonsumsi sebelumnya".to_string())
        })
    }

    /// Akses `Session` jika middleware session terpasang.
    pub fn session(&self) -> Option<&Session> {
        self.0.session.as_ref()
    }

    /// Akses `CsrfToken` jika middleware CSRF terpasang.
    pub fn csrf_token(&self) -> Option<&CsrfToken> {
        self.0.csrf_token.as_ref()
    }

    /// Ambil pengguna terautentikasi secara lazy (dari extension middleware atau session).
    pub async fn user(&self) -> Option<AuthUser> {
        let req_id = self
            .0
            .parts
            .headers
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-")
            .to_string();
        self.0
            .user
            .get_or_init(|| async {
                let candidate = if let Some(u) = self.0.parts.extensions.get::<AuthUser>().cloned() {
                    Some(u)
                } else if self.0.parts.headers.contains_key(header::COOKIE) {
                    if let Some(ref session) = self.0.session {
                        session.get::<AuthUser>("user").await.unwrap_or_default()
                    } else {
                        None
                    }
                } else {
                    None
                };
                match candidate {
                    Some(u) if crate::core::auth::parse_sub_strict(&u.sub, &req_id).is_ok() => {
                        Some(u)
                    }
                    _ => None,
                }
            })
            .await
            .clone()
    }

    /// Periksa peran pengguna secara sinkron dari extension request (`ctx.has_role("admin")`).
    pub fn has_role(&self, role: &str) -> bool {
        self.0
            .parts
            .extensions
            .get::<AuthUser>()
            .is_some_and(|u| u.has_role(role))
    }

    /// Periksa izin pengguna secara sinkron dari extension request (`ctx.can("posts.create")`).
    pub fn can(&self, permission: &str) -> bool {
        self.0
            .parts
            .extensions
            .get::<AuthUser>()
            .is_some_and(|u| u.can(permission))
    }

    /// Konversi ke [`Request`] gaya Phase 5 sebagai jalan keluar bila diperlukan.
    pub async fn to_request(&self) -> Result<Request, AppError> {
        let session = self.0.session.clone().ok_or_else(|| {
            AppError::Generic("Session tidak tersedia pada konteks request ini".to_string())
        })?;
        let token = self.0.csrf_token.clone().ok_or_else(|| {
            AppError::Generic("CsrfToken tidak tersedia pada konteks request ini".to_string())
        })?;
        let user = self.user().await;
        Ok(Request {
            state: self.0.state.clone(),
            session,
            token,
            user,
            headers: self.0.parts.headers.clone(),
            extensions: self.0.parts.extensions.clone(),
            uri: self.0.parts.uri.clone(),
            params: self.0.route.clone(),
            active_tx: Arc::new(Mutex::new(None)),
        })
    }
}

impl<S> FromRequest<S> for Ctx
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(req: axum::http::Request<Body>, state: &S) -> Result<Self, Self::Rejection> {
        let (mut parts, body) = req.into_parts();
        let app_state = AppState::from_ref(state);
        let session = parts.extensions.get::<Session>().cloned();
        let csrf_token = CsrfToken::from_request_parts(&mut parts, state).await.ok();
        let route = match RawPathParams::from_request_parts(&mut parts, state).await {
            Ok(raw) => raw
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<HashMap<String, String>>(),
            Err(_) => HashMap::new(),
        };
        let mode = if parts
            .headers
            .get(header::ACCEPT)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|a| a.contains("text/html"))
        {
            ResponseMode::Web
        } else {
            ResponseMode::Api
        };

        Ok(Self::from_parts_and_body(
            parts, body, route, app_state, session, csrf_token, mode,
        ))
    }
}

/// Mengubah nilai kembalian controller/service menjadi [`Reply`].
#[diagnostic::on_unimplemented(
    message = "nilai kembalian bertipe `{Self}` tidak bisa diubah menjadi respons",
    note = "turunkan #[derive(Resource)], atau kembalikan Post, Page, Redirect, View, Option, atau Result"
)]
pub trait IntoReply {
    fn into_reply(self) -> Reply;
}

/// Helper untuk membungkus tipe `Serialize` menjadi respons JSON standar `{ "success": true, "data": ... }`.
pub fn reply_data<T: Serialize>(data: T) -> Reply {
    Ok(Json(json!({
        "success": true,
        "data": data
    }))
    .into_response())
}

fn short_type_name<T>() -> &'static str {
    let full = std::any::type_name::<T>();
    full.rsplit("::").next().unwrap_or(full)
}

impl IntoReply for Response {
    fn into_reply(self) -> Reply {
        Ok(self)
    }
}

impl IntoReply for Html<String> {
    fn into_reply(self) -> Reply {
        Ok(self.into_response())
    }
}

impl IntoReply for Html<&'static str> {
    fn into_reply(self) -> Reply {
        Ok(self.into_response())
    }
}

impl IntoReply for () {
    fn into_reply(self) -> Reply {
        Ok((StatusCode::OK, Json(json!({ "success": true }))).into_response())
    }
}

impl IntoReply for String {
    fn into_reply(self) -> Reply {
        Ok(self.into_response())
    }
}

impl IntoReply for &'static str {
    fn into_reply(self) -> Reply {
        Ok(self.into_response())
    }
}

impl IntoReply for serde_json::Value {
    fn into_reply(self) -> Reply {
        Ok(Json(self).into_response())
    }
}

impl IntoReply for axum::response::Redirect {
    fn into_reply(self) -> Reply {
        Ok(self.into_response())
    }
}

impl<T: IntoReply> IntoReply for Option<T> {
    fn into_reply(self) -> Reply {
        match self {
            Some(v) => v.into_reply(),
            None => Err(AppError::NotFound(format!(
                "{} tidak ditemukan",
                short_type_name::<T>()
            ))),
        }
    }
}

impl<T: IntoReply, E: Into<AppError>> IntoReply for Result<T, E> {
    fn into_reply(self) -> Reply {
        match self {
            Ok(v) => v.into_reply(),
            Err(e) => Err(e.into()),
        }
    }
}

impl<T: Serialize> IntoReply for Vec<T> {
    fn into_reply(self) -> Reply {
        reply_data(self)
    }
}

impl<T: Serialize> IntoReply for LengthAwarePaginator<T> {
    fn into_reply(self) -> Reply {
        Ok(Json(json!({
            "success": true,
            "data": self.items,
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

/// Trait ekstraksi parameter controller selain `{placeholder}` rute.
#[diagnostic::on_unimplemented(
    message = "tipe `{Self}` tidak bisa dipakai sebagai parameter controller",
    note = "turunkan #[request] atau #[filter], atau implementasikan FromContext"
)]
pub trait FromContext: Sized {
    fn from_context(ctx: &Ctx) -> impl Future<Output = Result<Self, AppError>> + Send;
}

/// Trait ekstraksi parameter `{placeholder}` dari path rute (termasuk route-model binding).
pub trait FromRoute: Sized {
    fn from_route(
        name: &str,
        raw: &str,
        ctx: &Ctx,
    ) -> impl Future<Output = Result<Self, AppError>> + Send;
}

impl FromContext for Ctx {
    async fn from_context(ctx: &Ctx) -> Result<Self, AppError> {
        Ok(ctx.clone())
    }
}

impl FromContext for Request {
    async fn from_context(ctx: &Ctx) -> Result<Self, AppError> {
        ctx.to_request().await
    }
}

/// Pengguna yang sedang login pada request aktif (mengembalikan 401 Unauthorized bila belum login).
#[derive(Debug, Clone)]
pub struct CurrentUser(pub AuthUser);

impl FromContext for CurrentUser {
    async fn from_context(ctx: &Ctx) -> Result<Self, AppError> {
        ctx.user()
            .await
            .map(CurrentUser)
            .ok_or(AppError::Unauthorized)
    }
}

macro_rules! impl_from_route_parse {
    ($($ty:ty),* $(,)?) => {
        $(
            impl FromRoute for $ty {
                async fn from_route(name: &str, raw: &str, _ctx: &Ctx) -> Result<Self, AppError> {
                    raw.parse::<$ty>().map_err(|_| {
                        AppError::BadRequest(format!(
                            "Parameter rute '{}' tidak valid: '{}'",
                            name, raw
                        ))
                    })
                }
            }
        )*
    };
}

impl_from_route_parse!(i64, u64, i32, u32, Uuid);

impl FromRoute for String {
    async fn from_route(_name: &str, raw: &str, _ctx: &Ctx) -> Result<Self, AppError> {
        Ok(raw.to_string())
    }
}

// ============================================================================
// Konteks Ambient (task_local!)
// ============================================================================

tokio::task_local! {
    static AMBIENT_CTX: Ctx;
}

const OUTSIDE_CTX_ERR: &str = "fungsi ini hanya bisa dipakai di dalam controller atau service";

/// Ambil salinan [`Ctx`] dari konteks task aktif, atau kembalikan error bila di luar lingkup.
pub fn try_current_ctx() -> Result<Ctx, AppError> {
    AMBIENT_CTX
        .try_with(Clone::clone)
        .map_err(|_| AppError::Generic(OUTSIDE_CTX_ERR.to_string()))
}

/// Jalankan closure handler di dalam lingkup konteks ambient [`Ctx`] dan ubah hasilnya menjadi Axum [`Response`].
pub async fn run<F, Fut>(ctx: Ctx, f: F) -> Response
where
    F: FnOnce(Ctx) -> Fut,
    Fut: Future<Output = Reply>,
{
    let _mode = ctx.mode();
    let result = AMBIENT_CTX.scope(ctx.clone(), f(ctx)).await;
    match result {
        Ok(resp) => resp,
        Err(err) => err.into_response(),
    }
}

/// Jalankan future di dalam lingkup konteks ambient [`Ctx`] (khususnya untuk unit/integration test).
pub async fn with_context<F, R>(ctx: Ctx, fut: F) -> R
where
    F: Future<Output = R>,
{
    AMBIENT_CTX.scope(ctx, fut).await
}

/// Ambil koneksi pool database dari konteks ambient aktif.
pub fn db() -> Result<DatabasePool, AppError> {
    Ok(try_current_ctx()?.db().clone())
}

/// Ambil pengguna terautentikasi dari konteks ambient aktif (`Ok(None)` bila tamu).
pub async fn user() -> Result<Option<AuthUser>, AppError> {
    Ok(try_current_ctx()?.user().await)
}

/// Jalankan task latar belakang dengan menyalin konteks ambient [`Ctx`] aktif ke task baru.
///
/// Berbeda dengan `tokio::spawn` biasa yang menghilangkan konteks ambient,
/// `pakem::spawn` menjaga [`db()`], [`user()`], [`view()`], dan [`redirect()`] tetap bekerja.
pub fn spawn<F>(fut: F) -> tokio::task::JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    match AMBIENT_CTX.try_with(Clone::clone) {
        Ok(ctx) => tokio::spawn(AMBIENT_CTX.scope(ctx, fut)),
        Err(_) => tokio::spawn(fut),
    }
}

/// Builder view ambient yang memakai `ViewEngine`, `Session`, `CsrfToken`, dan `user` dari konteks aktif.
pub struct AmbientViewBuilder {
    template: String,
    data: HashMap<String, serde_json::Value>,
}

impl AmbientViewBuilder {
    pub fn with<V: Serialize>(mut self, key: &str, value: V) -> Self {
        if let Ok(val) = serde_json::to_value(value) {
            self.data.insert(key.to_string(), val);
        }
        self
    }

    pub async fn render(self) -> Reply {
        let ctx = try_current_ctx()?;
        let mut context = BladeContext::new();
        for (var_name, arc_val) in crate::view_composer::resolve_for_template(&ctx, &self.template).await? {
            context.insert(var_name, arc_val.as_ref());
        }
        for (k, v) in self.data {
            context.insert(&k, v);
        }
        if let Some(u) = ctx.user().await {
            context.insert("auth_user", u);
        }
        if let Some(token) = ctx.csrf_token() {
            if let Ok(tok_str) = token.authenticity_token() {
                context.insert("csrf_token", tok_str);
            }
        }
        let html = if let Some(session) = ctx.session() {
            ctx.state()
                .view
                .render_with_session(&self.template, context, session, None)
                .await
        } else {
            ctx.state().view.render(&self.template, &context)
        };
        Ok(Html(html).into_response())
    }
}

/// Mulai merender template Blade menggunakan konteks ambient aktif.
pub fn view(name: &str) -> AmbientViewBuilder {
    AmbientViewBuilder {
        template: name.to_string(),
        data: HashMap::new(),
    }
}

/// Builder redirect ambient yang mendukung flash message session dari konteks aktif.
pub struct AmbientRedirect {
    path: String,
    inner: Redirect,
}

impl AmbientRedirect {
    pub fn with_success(mut self, msg: impl Into<String>) -> Self {
        self.inner = self.inner.with_success(msg.into());
        self
    }

    pub fn success(mut self, msg: impl Into<std::borrow::Cow<'static, str>>) -> Self {
        self.inner = self.inner.success(msg);
        self
    }

    pub fn with_error(mut self, msg: impl Into<String>) -> Self {
        self.inner = self.inner.with_error(msg.into());
        self
    }

    pub fn error(mut self, msg: impl Into<std::borrow::Cow<'static, str>>) -> Self {
        self.inner = self.inner.error(msg);
        self
    }

    pub fn with_info(mut self, msg: impl Into<String>) -> Self {
        self.inner = self.inner.with_info(msg.into());
        self
    }

    pub async fn go(self) -> Reply {
        let ctx = try_current_ctx()?;
        if let Some(session) = ctx.session() {
            Ok(self.inner.send(session).await.into_response())
        } else {
            Ok(axum::response::Redirect::to(&self.path).into_response())
        }
    }
}

/// Buat redirect ke `path` menggunakan konteks ambient aktif.
pub fn redirect(path: &str) -> AmbientRedirect {
    AmbientRedirect {
        path: path.to_string(),
        inner: Redirect::to(path),
    }
}

/// Buat redirect kembali ke header `Referer` (atau `/` bila tidak tersedia).
pub fn back() -> AmbientRedirect {
    let target = try_current_ctx()
        .ok()
        .and_then(|ctx| {
            ctx.headers()
                .get(header::REFERER)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "/".to_string());
    redirect(&target)
}

// ============================================================================
// WP2: Routing Controller Deklaratif (`Routes`, `RouteSet`, `inventory`, `mount`)
// ============================================================================

/// Metode HTTP yang didukung oleh atribut route `#[controller]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl HttpMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
            HttpMethod::Put => "PUT",
            HttpMethod::Patch => "PATCH",
            HttpMethod::Delete => "DELETE",
        }
    }
}

/// Metadata satu route yang dihasilkan oleh `#[controller]`.
#[derive(Debug, Clone)]
pub struct RouteMeta {
    pub method: HttpMethod,
    pub path: String,
    pub name: Option<String>,
    pub status: u16,
    pub controller: &'static str,
    pub action: &'static str,
    pub middleware: Vec<String>,
    pub permissions: Vec<String>,
    pub doc: Option<String>,
}

struct RouteEntry {
    meta: RouteMeta,
    method_router: axum::routing::MethodRouter<AppState>,
}

/// Kumpulan route hasil macro `#[controller]`.
pub struct Routes {
    prefix: String,
    controller: &'static str,
    mode: ResponseMode,
    controller_middleware: Vec<String>,
    entries: Vec<RouteEntry>,
}

fn join_route_paths(prefix: &str, subpath: &str) -> String {
    let p = prefix.trim();
    let s = subpath.trim();
    let p_clean = p.trim_end_matches('/');
    let s_clean = s.trim_start_matches('/');
    let combined = match (p_clean.is_empty(), s_clean.is_empty()) {
        (true, true) => "/".to_string(),
        (true, false) => format!("/{}", s_clean),
        (false, true) => {
            if p_clean.starts_with('/') {
                p_clean.to_string()
            } else {
                format!("/{}", p_clean)
            }
        }
        (false, false) => {
            let base = if p_clean.starts_with('/') {
                p_clean.to_string()
            } else {
                format!("/{}", p_clean)
            };
            format!("{}/{}", base, s_clean)
        }
    };
    if combined.len() > 1 {
        combined.trim_end_matches('/').to_string()
    } else {
        combined
    }
}

impl Routes {
    pub fn new(prefix: &str, controller: &'static str) -> Self {
        Self {
            prefix: prefix.to_string(),
            controller,
            mode: ResponseMode::Api,
            controller_middleware: Vec::new(),
            entries: Vec::new(),
        }
    }

    pub fn mode(mut self, mode: ResponseMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn middleware(mut self, items: &[&str]) -> Self {
        self.controller_middleware = items.iter().map(|s| (*s).to_string()).collect();
        self
    }

    #[allow(clippy::too_many_arguments)]
    fn push_route<H, T>(
        mut self,
        method: HttpMethod,
        subpath: &str,
        handler: H,
        action: &'static str,
        name: Option<&str>,
        status: u16,
        middleware: &[&str],
        permissions: &[&str],
        doc: Option<&str>,
    ) -> Self
    where
        H: axum::handler::Handler<T, AppState> + Clone + Send + 'static,
        T: 'static,
    {
        let full_path = join_route_paths(&self.prefix, subpath);
        let method_router = match method {
            HttpMethod::Get => axum::routing::get(handler),
            HttpMethod::Post => axum::routing::post(handler),
            HttpMethod::Put => axum::routing::put(handler),
            HttpMethod::Patch => axum::routing::patch(handler),
            HttpMethod::Delete => axum::routing::delete(handler),
        };
        let mut combined_mw = self.controller_middleware.clone();
        combined_mw.extend(middleware.iter().map(|s| (*s).to_string()));
        self.entries.push(RouteEntry {
            meta: RouteMeta {
                method,
                path: full_path,
                name: name.map(str::to_string),
                status,
                controller: self.controller,
                action,
                middleware: combined_mw,
                permissions: permissions.iter().map(|s| (*s).to_string()).collect(),
                doc: doc.map(str::to_string),
            },
            method_router,
        });
        self
    }

    #[allow(clippy::too_many_arguments)]
    pub fn route<H, T>(
        self,
        method: HttpMethod,
        subpath: &str,
        handler: H,
        action: &'static str,
        name: Option<&str>,
        status: u16,
        middleware: &[&str],
        permissions: &[&str],
        doc: Option<&str>,
    ) -> Self
    where
        H: axum::handler::Handler<T, AppState> + Clone + Send + 'static,
        T: 'static,
    {
        self.push_route(
            method,
            subpath,
            handler,
            action,
            name,
            status,
            middleware,
            permissions,
            doc,
        )
    }

    pub fn get<H, T>(self, subpath: &str, handler: H, action: &'static str) -> Self
    where
        H: axum::handler::Handler<T, AppState> + Clone + Send + 'static,
        T: 'static,
    {
        self.push_route(HttpMethod::Get, subpath, handler, action, None, 200, &[], &[], None)
    }

    pub fn post<H, T>(self, subpath: &str, handler: H, action: &'static str) -> Self
    where
        H: axum::handler::Handler<T, AppState> + Clone + Send + 'static,
        T: 'static,
    {
        self.push_route(HttpMethod::Post, subpath, handler, action, None, 200, &[], &[], None)
    }

    pub fn put<H, T>(self, subpath: &str, handler: H, action: &'static str) -> Self
    where
        H: axum::handler::Handler<T, AppState> + Clone + Send + 'static,
        T: 'static,
    {
        self.push_route(HttpMethod::Put, subpath, handler, action, None, 200, &[], &[], None)
    }

    pub fn patch<H, T>(self, subpath: &str, handler: H, action: &'static str) -> Self
    where
        H: axum::handler::Handler<T, AppState> + Clone + Send + 'static,
        T: 'static,
    {
        self.push_route(HttpMethod::Patch, subpath, handler, action, None, 200, &[], &[], None)
    }

    pub fn delete<H, T>(self, subpath: &str, handler: H, action: &'static str) -> Self
    where
        H: axum::handler::Handler<T, AppState> + Clone + Send + 'static,
        T: 'static,
    {
        self.push_route(HttpMethod::Delete, subpath, handler, action, None, 200, &[], &[], None)
    }

    /// Kumpulkan metadata route tanpa mengonsumsi router.
    pub fn meta(&self) -> Vec<RouteMeta> {
        self.entries.iter().map(|e| e.meta.clone()).collect()
    }

    /// Konversi menjadi `axum::Router<AppState>` sambil memvalidasi duplikat internal.
    pub fn into_axum_router(self) -> Result<axum::Router<AppState>, String> {
        let (router, _) = mount_routes(vec![self])?;
        Ok(router)
    }
}

/// Trait yang otomatis diimplementasikan oleh `#[controller]` untuk `app.mount(Controller)`.
pub trait PakemController {
    fn routes() -> Routes;
}

/// Entri penemuan otomatis controller lewat `inventory`.
pub struct RouteSet {
    pub controller: &'static str,
    pub builder: fn() -> Routes,
}

impl RouteSet {
    pub const fn new(controller: &'static str, builder: fn() -> Routes) -> Self {
        Self {
            controller,
            builder,
        }
    }
}

inventory::collect!(RouteSet);

/// Gabungkan beberapa `Routes` menjadi satu `axum::Router<AppState>`,
/// menolak duplikat `(HttpMethod, path)` dengan pesan yang menyebut kedua controller.
pub fn mount_routes(sets: Vec<Routes>) -> Result<(axum::Router<AppState>, Vec<RouteMeta>), String> {
    let mut router = axum::Router::new();
    let mut seen: HashMap<(HttpMethod, String), &'static str> = HashMap::new();
    let mut all_meta = Vec::new();

    for set in sets {
        for entry in set.entries {
            let key = (entry.meta.method, entry.meta.path.clone());
            if let Some(prev_ctrl) = seen.insert(key.clone(), entry.meta.controller) {
                return Err(format!(
                    "Rute duplikat {} {}: sudah didaftarkan oleh {} dan {}",
                    key.0.as_str(),
                    key.1,
                    prev_ctrl,
                    entry.meta.controller
                ));
            }
            all_meta.push(entry.meta.clone());
            router = router.route(&entry.meta.path, entry.method_router);
        }
    }

    Ok((router, all_meta))
}

/// Kumpulkan seluruh controller yang terdaftar via `inventory::submit!`.
pub fn discover_routes() -> Result<(axum::Router<AppState>, Vec<RouteMeta>), String> {
    let sets = inventory::iter::<RouteSet>
        .into_iter()
        .map(|rs| (rs.builder)())
        .collect();
    mount_routes(sets)
}

/// Kembalikan daftar metadata seluruh route yang terdaftar via `inventory`.
pub fn registered_route_meta() -> Vec<RouteMeta> {
    inventory::iter::<RouteSet>
        .into_iter()
        .flat_map(|rs| (rs.builder)().meta())
        .collect()
}

/// Jalankan handler controller hasil macro dengan mode respons dan kode status default tertentu.
pub async fn run_with<F, Fut>(
    mut ctx: Ctx,
    mode: ResponseMode,
    default_status: u16,
    f: F,
) -> Response
where
    F: FnOnce(Ctx) -> Fut,
    Fut: Future<Output = Reply>,
{
    if ctx.0.mode != mode {
        // Buat salinan Ctx dengan mode eksplisit bila berbeda dari deteksi header
        let cloned = Ctx(Arc::new(CtxInner {
            parts: ctx.0.parts.clone(),
            body: Mutex::new(ctx.0.body.lock().await.take()),
            route: ctx.0.route.clone(),
            state: ctx.0.state.clone(),
            session: ctx.0.session.clone(),
            csrf_token: ctx.0.csrf_token.clone(),
            user: OnceCell::new(),
            composer_memo: Mutex::new(HashMap::new()),
            mode,
        }));
        ctx = cloned;
    }

    let request_id = ctx
        .0
        .parts
        .headers
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(crate::core::error::generate_request_id);
    let route_label = ctx.0.parts.uri.path().to_string();

    let result = AMBIENT_CTX.scope(ctx.clone(), f(ctx)).await;
    match result {
        Ok(mut resp) => {
            if default_status == 204 {
                let mut no_content = StatusCode::NO_CONTENT.into_response();
                if let Ok(hv) = axum::http::HeaderValue::from_str(&request_id) {
                    no_content.headers_mut().insert("X-Request-Id", hv);
                }
                return no_content;
            }
            if default_status != 200 && resp.status() == StatusCode::OK {
                if let Ok(code) = StatusCode::from_u16(default_status) {
                    *resp.status_mut() = code;
                }
            }
            if let Ok(hv) = axum::http::HeaderValue::from_str(&request_id) {
                resp.headers_mut().insert("X-Request-Id", hv);
            }
            resp
        }
        Err(err) => err.into_response_with_context(&route_label, &request_id),
    }
}

/// Periksa daftar izin pada pengguna saat ini sebelum route-model binding dijalankan.
pub async fn authorize(ctx: &Ctx, permissions: &[&str]) -> Result<(), AppError> {
    if permissions.is_empty() {
        return Ok(());
    }
    let Some(user) = ctx.user().await else {
        return Err(AppError::Unauthorized);
    };
    for perm in permissions {
        if !user.can(perm) {
            return Err(AppError::Forbidden(format!(
                "Izin '{}' diperlukan untuk mengakses sumber daya ini",
                perm
            )));
        }
    }
    Ok(())
}

/// Trait policy untuk otorisasi berbasis model (`#[can("update", post)]`).
pub trait Policy {
    fn allows(&self, user: &AuthUser, ability: &str) -> bool;
}

/// Periksa policy setelah route-model binding dijalankan.
pub async fn authorize_policy<T: Policy>(
    ctx: &Ctx,
    ability: &str,
    target: &T,
) -> Result<(), AppError> {
    let Some(user) = ctx.user().await else {
        return Err(AppError::Unauthorized);
    };
    if !target.allows(&user, ability) {
        return Err(AppError::Forbidden(format!(
            "Anda tidak memiliki izin '{}' untuk sumber daya ini",
            ability
        )));
    }
    Ok(())
}
