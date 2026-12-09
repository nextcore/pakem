use crate::core::application::AppState;
use crate::core::auth::AuthUser;
use crate::core::error::AppError;
use axum::{extract::FromRequestParts, http::request::Parts, response::IntoResponse};
use axum_csrf::CsrfToken;
use std::collections::HashMap;
use tower_sessions::Session;

/// Type alias untuk controller handler return type yang cantik dan ekspresif.
/// Menggantikan `Result<impl IntoResponse, AppError>` menjadi hanya `PakemResult`.
pub type PakemResult<T = axum::response::Response> = std::result::Result<T, AppError>;

/// Alias alternatif untuk PakemResult.
pub type HttpResult<T = axum::response::Response> = PakemResult<T>;

/// Trait abstraksi request agar logika aplikasi/service mudah di-mock saat unit testing.
pub trait RequestLike: Send + Sync {
    fn db(&self) -> &crate::database::connection::DatabasePool;
    fn current_user(&self) -> Option<&AuthUser>;
    fn header_str(&self, name: &str) -> Option<&str>;
}

/// Extractor bertipe ringan untuk mengambil `DatabasePool` tanpa overhead ekstraksi Session/CSRF.
#[derive(Clone)]
pub struct ExtractDb(pub crate::database::connection::DatabasePool);

impl<S> FromRequestParts<S> for ExtractDb
where
    AppState: axum::extract::FromRef<S>,
    S: Send + Sync,
{
    type Rejection = crate::core::error::AppError;

    async fn from_request_parts(_parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let state = AppState::from_ref(state);
        Ok(Self(state.db().clone()))
    }
}

/// Extractor ringan untuk endpoint REST API stateless (tanpa `Session`, tanpa `CsrfToken`,
/// tanpa `Arc<Mutex>`). Memberikan kecepatan mendekati Axum mentah sambil menjaga ergonomi `req.ok(...)` / `req.db()`.
#[derive(Clone)]
pub struct ApiRequest {
    pub state: AppState,
    pub user: Option<AuthUser>,
    pub headers: axum::http::HeaderMap,
    pub uri: axum::http::Uri,
    pub params: HashMap<String, String>,
}

impl<S> FromRequestParts<S> for ApiRequest
where
    AppState: axum::extract::FromRef<S>,
    S: Send + Sync,
{
    type Rejection = crate::core::error::AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app_state = AppState::from_ref(state);
        let user = parts.extensions.get::<AuthUser>().cloned();
        let mut params = HashMap::new();
        if let Ok(raw) = axum::extract::RawPathParams::from_request_parts(parts, state).await {
            for (k, v) in raw.iter() {
                params.insert(k.to_string(), v.to_string());
            }
        }
        Ok(Self {
            state: app_state,
            user,
            headers: parts.headers.clone(),
            uri: parts.uri.clone(),
            params,
        })
    }
}

fn extract_query_val(uri: &axum::http::Uri, key: &str) -> Option<String> {
    let q = uri.query()?;
    url::form_urlencoded::parse(q.as_bytes())
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
}

fn extract_page(uri: &axum::http::Uri) -> usize {
    extract_query_val(uri, "page")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1)
        .max(1)
}

fn extract_per_page(uri: &axum::http::Uri, default_per_page: usize) -> usize {
    extract_query_val(uri, "per_page")
        .or_else(|| extract_query_val(uri, "limit"))
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(default_per_page)
        .max(1)
}

fn deserialize_query<T: serde::de::DeserializeOwned>(uri: &axum::http::Uri) -> Result<T, AppError> {
    let q = uri.query().unwrap_or("");
    serde_urlencoded::from_str(q)
        .map_err(|e| AppError::BadRequest(format!("Format query parameter tidak valid: {}", e)))
}

fn resp_json<T: serde::Serialize>(value: T) -> PakemResult {
    Ok(axum::Json(value).into_response())
}

fn resp_ok<T: serde::Serialize>(data: T) -> PakemResult {
    Ok(axum::Json(serde_json::json!({
        "success": true,
        "data": data
    }))
    .into_response())
}

fn resp_success<T: serde::Serialize>(data: T, message: &str) -> PakemResult {
    Ok(axum::Json(serde_json::json!({
        "success": true,
        "message": message,
        "data": data
    }))
    .into_response())
}

fn resp_created<T: serde::Serialize>(data: T) -> PakemResult {
    Ok((
        axum::http::StatusCode::CREATED,
        axum::Json(serde_json::json!({
            "success": true,
            "data": data
        })),
    )
        .into_response())
}

fn resp_created_with<T: serde::Serialize>(data: T, message: &str) -> PakemResult {
    Ok((
        axum::http::StatusCode::CREATED,
        axum::Json(serde_json::json!({
            "success": true,
            "message": message,
            "data": data
        })),
    )
        .into_response())
}

fn resp_no_content() -> PakemResult {
    Ok(axum::http::StatusCode::NO_CONTENT.into_response())
}

fn resp_error(status: axum::http::StatusCode, message: &str) -> PakemResult {
    Ok((
        status,
        axum::Json(serde_json::json!({
            "success": false,
            "error": message
        })),
    )
        .into_response())
}

fn resp_unprocessable<E: serde::Serialize>(errors: E, message: &str) -> PakemResult {
    Ok((
        axum::http::StatusCode::UNPROCESSABLE_ENTITY,
        axum::Json(serde_json::json!({
            "success": false,
            "message": message,
            "errors": errors
        })),
    )
        .into_response())
}

fn resp_paginate<T: serde::Serialize>(
    paginator: crate::database::orm::LengthAwarePaginator<T>,
) -> PakemResult {
    Ok(axum::Json(serde_json::json!({
        "success": true,
        "data": paginator.items,
        "meta": {
            "total": paginator.total,
            "current_page": paginator.current_page,
            "last_page": paginator.last_page,
            "per_page": paginator.per_page
        }
    }))
    .into_response())
}

impl ApiRequest {
    pub fn db(&self) -> &crate::database::connection::DatabasePool {
        self.state.db()
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.get(name).map(String::as_str)
    }

    pub fn param_as<T: std::str::FromStr>(&self, key: &str) -> Option<T> {
        self.param(key).and_then(|s| s.parse::<T>().ok())
    }

    pub fn id(&self) -> Option<i64> {
        self.param_as::<i64>("id")
    }

    pub fn id_or_fail(&self) -> Result<i64, crate::core::error::AppError> {
        self.params
            .get("id")
            .and_then(|v| v.parse::<i64>().ok())
            .ok_or_else(|| crate::core::error::AppError::BadRequest("Invalid or missing ID".to_string()))
    }

    pub fn query_val(&self, key: &str) -> Option<String> {
        extract_query_val(&self.uri, key)
    }

    pub fn page(&self) -> usize {
        extract_page(&self.uri)
    }

    pub fn per_page(&self, default_per_page: usize) -> usize {
        extract_per_page(&self.uri, default_per_page)
    }

    pub fn pagination(&self) -> (usize, usize) {
        (self.page(), self.per_page(10))
    }

    pub fn query<T: serde::de::DeserializeOwned>(&self) -> Result<T, AppError> {
        deserialize_query(&self.uri)
    }

    pub fn user(&self) -> Option<&AuthUser> {
        self.user.as_ref()
    }

    pub fn user_id(&self) -> Option<i64> {
        self.user.as_ref().and_then(|u| u.sub.parse::<i64>().ok())
    }

    pub fn user_id_or_fail(&self) -> Result<i64, AppError> {
        self.user_id().ok_or(AppError::Unauthorized)
    }

    pub fn user_or_fail(&self) -> Result<AuthUser, AppError> {
        self.user.clone().ok_or(AppError::Unauthorized)
    }

    pub fn is_authenticated(&self) -> bool {
        self.user.is_some()
    }

    pub fn can(&self, permission: &str) -> bool {
        self.user.as_ref().map(|u| u.can(permission)).unwrap_or(false)
    }

    pub fn has_role(&self, role: &str) -> bool {
        self.user.as_ref().map(|u| u.has_role(role)).unwrap_or(false)
    }

    pub fn authorize(&self, permission: &str) -> Result<(), AppError> {
        match &self.user {
            Some(u) if u.can(permission) => Ok(()),
            Some(_) => Err(AppError::Forbidden(format!("Anda tidak memiliki izin '{}'", permission))),
            None => Err(AppError::Unauthorized),
        }
    }

    pub fn storage(&self) -> &crate::core::storage::Storage {
        &self.state.storage
    }

    pub fn cache(&self) -> &crate::core::cache::CacheManager {
        &self.state.cache
    }

    pub fn queue(&self) -> &crate::core::queue::QueueManager {
        &self.state.queue
    }

    pub fn json<T: serde::Serialize>(&self, value: T) -> PakemResult {
        resp_json(value)
    }

    pub fn ok<T: serde::Serialize>(&self, data: T) -> PakemResult {
        resp_ok(data)
    }

    pub fn success<T: serde::Serialize>(&self, data: T, message: &str) -> PakemResult {
        resp_success(data, message)
    }

    pub fn created<T: serde::Serialize>(&self, data: T) -> PakemResult {
        resp_created(data)
    }

    pub fn created_with<T: serde::Serialize>(&self, data: T, message: &str) -> PakemResult {
        resp_created_with(data, message)
    }

    pub fn no_content(&self) -> PakemResult {
        resp_no_content()
    }

    pub fn not_found(&self, message: &str) -> PakemResult {
        resp_error(axum::http::StatusCode::NOT_FOUND, message)
    }

    pub fn bad_request(&self, message: &str) -> PakemResult {
        resp_error(axum::http::StatusCode::BAD_REQUEST, message)
    }

    pub fn unauthorized(&self, message: &str) -> PakemResult {
        resp_error(axum::http::StatusCode::UNAUTHORIZED, message)
    }

    pub fn forbidden(&self, message: &str) -> PakemResult {
        resp_error(axum::http::StatusCode::FORBIDDEN, message)
    }

    pub fn unprocessable<E: serde::Serialize>(&self, errors: E, message: &str) -> PakemResult {
        resp_unprocessable(errors, message)
    }

    pub fn paginate<T: serde::Serialize>(
        &self,
        paginator: crate::database::orm::LengthAwarePaginator<T>,
    ) -> PakemResult {
        resp_paginate(paginator)
    }
}

/// Extractor bertipe ringan untuk mengambil `Session` tanpa mengekstrak CSRF/User.
#[derive(Clone)]
pub struct AppSession(pub Session);

impl<S> FromRequestParts<S> for AppSession
where
    S: Send + Sync,
{
    type Rejection = crate::core::error::AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let session = parts
            .extensions
            .get::<Session>()
            .cloned()
            .ok_or(crate::core::error::AppError::InternalServerError)?;
        Ok(Self(session))
    }
}

/// Extractor bertipe ringan untuk mengambil `Option<AuthUser>` tanpa membundel seluruh `Request`.
#[derive(Clone)]
pub struct OptionalUser(pub Option<AuthUser>);

impl<S> FromRequestParts<S> for OptionalUser
where
    S: Send + Sync,
{
    type Rejection = crate::core::error::AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        if let Some(user) = parts.extensions.get::<AuthUser>().cloned() {
            return Ok(Self(Some(user)));
        }
        if let Some(session) = parts.extensions.get::<Session>() {
            let user = session.get::<AuthUser>("user").await.unwrap_or_default();
            return Ok(Self(user));
        }
        Ok(Self(None))
    }
}

/// Request — Bundle Extractor untuk menyederhanakan Dependency Injection.
/// Menyediakan akses cepat ke State, Session, CSRF, Path Params, Query Params, dan Helper Response dalam satu parameter.
pub struct Request {
    pub state: AppState,
    pub session: Session,
    pub token: CsrfToken,
    pub user: Option<AuthUser>,
    pub headers: axum::http::HeaderMap,
    pub extensions: axum::http::Extensions,
    pub uri: axum::http::Uri,
    pub params: HashMap<String, String>,
    pub active_tx: std::sync::Arc<tokio::sync::Mutex<Option<crate::database::transaction::Transaction>>>,
}

impl<S> FromRequestParts<S> for Request
where
    AppState: axum::extract::FromRef<S>,
    S: Send + Sync,
{
    type Rejection = crate::core::error::AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app_state = AppState::from_ref(state);

        let session = parts
            .extensions
            .get::<Session>()
            .cloned()
            .ok_or(crate::core::error::AppError::InternalServerError)?;

        let token = CsrfToken::from_request_parts(parts, state)
            .await
            .map_err(|_| crate::core::error::AppError::InternalServerError)?;

        // Cek user dari extension (Middleware) atau Session (hanya jika ada Cookie header)
        let user = if let Some(u) = parts.extensions.get::<AuthUser>().cloned() {
            Some(u)
        } else if parts.headers.contains_key(axum::http::header::COOKIE) {
            session.get::<AuthUser>("user").await.unwrap_or_default()
        } else {
            None
        };

        let uri = parts.uri.clone();

        let params = match axum::extract::RawPathParams::from_request_parts(parts, state).await {
            Ok(raw) => raw
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<HashMap<String, String>>(),
            Err(_) => HashMap::new(),
        };

        Ok(Self {
            state: app_state,
            session,
            token,
            user,
            headers: parts.headers.clone(),
            extensions: parts.extensions.clone(),
            uri,
            params,
            active_tx: std::sync::Arc::new(tokio::sync::Mutex::new(None)),
        })
    }
}

use axum::extract::FromRef;

impl RequestLike for Request {
    fn db(&self) -> &crate::database::connection::DatabasePool {
        self.db()
    }

    fn current_user(&self) -> Option<&AuthUser> {
        self.user.as_ref()
    }

    fn header_str(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }
}

impl Request {

    /// Shortcut untuk mengambil instance DatabasePool.
    pub fn db(&self) -> &crate::database::connection::DatabasePool {
        self.state.db()
    }

    /// Mulai transaksi database baru (ACID Transaction) langsung dari Request.
    /// Sangat bersih, tanpa closure, tanpa tanda '|', dan otomatis rollback jika gagal.
    pub async fn begin_transaction(&self) -> Result<crate::database::transaction::Transaction, crate::core::error::AppError> {
        let tx = self.db().begin_transaction().await?;
        let mut lock = self.active_tx.lock().await;
        *lock = Some(tx.clone());
        Ok(tx)
    }



    /// Akses TableQueryBuilder yang terikat pada transaksi kontekstual `req`.
    /// Jika transaksi belum dimulai via `req.begin()`, transaksi akan otomatis diinisialisasi!
    /// Contoh: `req.table("accounts").await?.where_eq("id", 1).decrement("balance", 50000).await?;`
    pub async fn table(&self, name: &'static str) -> Result<crate::database::transaction::TableQueryBuilder, crate::core::error::AppError> {
        let mut lock = self.active_tx.lock().await;
        let tx = if let Some(existing) = lock.as_ref() {
            existing.clone()
        } else {
            let new_tx = self.db().begin_transaction().await?;
            *lock = Some(new_tx.clone());
            new_tx
        };
        Ok(tx.table(name))
    }

    /// Commit transaksi kontekstual yang sedang aktif pada request ini.
    pub async fn commit(&self) -> Result<(), crate::core::error::AppError> {
        let mut lock = self.active_tx.lock().await;
        if let Some(tx) = lock.take() {
            tx.commit().await?;
        }
        Ok(())
    }

    /// Batalkan transaksi kontekstual yang sedang aktif pada request ini.
    pub async fn rollback(&self) -> Result<(), crate::core::error::AppError> {
        let mut lock = self.active_tx.lock().await;
        if let Some(tx) = lock.take() {
            tx.rollback().await?;
        }
        Ok(())
    }

    /// Cari satu baris data berdasarkan ID langsung dari request (Gaya 2: Contextual Request).
    pub async fn find(&self, table: &'static str, id: i64) -> Result<Option<crate::database::row::Row>, crate::core::error::AppError> {
        let builder = self.table(table).await?;
        Ok(builder.where_eq("id", id).first().await?)
    }

    /// Alias ringkas untuk `begin_transaction()`
    pub async fn begin(&self) -> Result<crate::database::transaction::Transaction, crate::core::error::AppError> {
        self.begin_transaction().await
    }

    /// Mengambil `Arc<DatabasePool>` secara aman tanpa panic.
    pub fn try_db_arc(&self) -> Result<std::sync::Arc<crate::database::connection::DatabasePool>, crate::core::error::AppError> {
        self.state
            .db
            .clone()
            .ok_or_else(|| crate::core::error::AppError::Generic("Database connection is not available".to_string()))
    }

    /// Shortcut untuk mengambil Arc<DatabasePool>.
    pub fn db_arc(&self) -> std::sync::Arc<crate::database::connection::DatabasePool> {
        self.state
            .db
            .as_ref()
            .expect("Database connection is not available")
            .clone()
    }

    /// Akses direct native PgPool (PostgreSQL) jika fitur postgres aktif.
    #[cfg(feature = "postgres")]
    pub fn pg_pool(&self) -> Option<sqlx::PgPool> {
        self.db().pg().cloned()
    }

    /// Akses direct native SqlitePool jika fitur sqlite aktif.
    #[cfg(feature = "sqlite")]
    pub fn sqlite_pool(&self) -> Option<sqlx::SqlitePool> {
        self.db().sqlite().cloned()
    }

    /// Akses direct native MySqlPool jika fitur mysql aktif.
    #[cfg(feature = "mysql")]
    pub fn mysql_pool(&self) -> Option<sqlx::MySqlPool> {
        self.db().mysql().cloned()
    }

    /// Ambil token Bearer dari header Authorization jika tersedia.
    pub fn bearer_token(&self) -> Option<String> {
        self.headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            .and_then(|h| h.strip_prefix("Bearer ").map(|s| s.trim().to_string()))
    }

    /// Cabut / batalkan (revoke) token JWT aktif saat ini (misal pada endpoint POST /api/logout).
    pub async fn revoke_token(&self) -> bool {
        if let Some(t) = self.bearer_token() {
            crate::core::auth::TokenBlacklist::revoke(&t).await;
            true
        } else {
            false
        }
    }

    /// Shortcut untuk mengambil user yang sedang login.
    pub fn user(&self) -> Option<crate::core::auth::AuthUser> {
        self.user.clone()
    }

    /// Shortcut untuk mengambil ID user (`i64`) yang sedang login.
    pub fn user_id(&self) -> Option<i64> {
        self.user.as_ref().and_then(|u| u.sub.parse::<i64>().ok())
    }

    /// Shortcut untuk mengambil ID user (`i64`) atau mengembalikan `AppError::Unauthorized`.
    pub fn user_id_or_fail(&self) -> Result<i64, AppError> {
        self.user_id().ok_or(AppError::Unauthorized)
    }

    /// Shortcut untuk mengambil `AuthUser` yang sedang login atau mengembalikan `AppError::Unauthorized` (401).
    pub fn user_or_fail(&self) -> Result<AuthUser, AppError> {
        self.user.clone().ok_or(AppError::Unauthorized)
    }

    /// Shortcut untuk mengakses Queue Manager
    pub fn queue(&self) -> &crate::core::queue::QueueManager {
        &self.state.queue
    }

    /// Shortcut untuk dispatch background job
    pub async fn dispatch(&self, job_name: &str, payload: serde_json::Value) -> Result<(), String> {
        self.state.queue.dispatch(job_name, payload).await
    }

    /// Shortcut untuk membuat instance `BoundViewBuilder` yang siap `.render().await` tanpa argumen.
    pub fn view(&self, template: &str) -> crate::core::view::BoundViewBuilder {
        crate::core::view::BoundViewBuilder::from_request(template, self)
    }

    /// Shortcut untuk membuat instance `BoundRedirect` yang siap `.go().await` tanpa argumen.
    pub fn redirect(&self, path: &str) -> crate::core::response::BoundRedirect {
        crate::core::response::BoundRedirect::from_request(path, self)
    }

    /// Shortcut untuk redirect kembali ke halaman asal (Referer) yang siap `.go().await` tanpa argumen.
    pub fn back(&self) -> crate::core::response::BoundRedirect {
        let referer = self
            .headers
            .get(axum::http::header::REFERER)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("/");
        crate::core::response::BoundRedirect::from_request(referer, self)
    }

    /// Shortcut untuk mengambil nilai dari session.
    pub async fn session_get<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.session.get::<T>(key).await.unwrap_or_default()
    }

    /// Shortcut untuk menyimpan nilai ke dalam session.
    pub async fn session_set<T: serde::Serialize>(&self, key: &str, value: T) {
        let _ = self.session.insert(key, value).await;
    }

    /// Shortcut untuk mengambil instance StorageManager.
    pub fn storage(&self) -> &crate::core::storage::Storage {
        &self.state.storage
    }

    /// Shortcut untuk mengambil instance Mailer.
    pub fn mail(&self) -> &crate::core::mail::Mail {
        &self.state.mail
    }

    /// Cek apakah user sudah login.
    pub fn is_authenticated(&self) -> bool {
        self.user.is_some()
    }

    /// Cek apakah user belum login (guest).
    pub fn is_guest(&self) -> bool {
        self.user.is_none()
    }

    /// Cek apakah user yang sedang login memiliki izin (Permission).
    pub fn can(&self, permission: &str) -> bool {
        self.user.as_ref().map(|u| u.can(permission)).unwrap_or(false)
    }

    /// Cek apakah user tidak memiliki izin (Permission).
    pub fn cannot(&self, permission: &str) -> bool {
        !self.can(permission)
    }

    /// Cek apakah user memiliki peran (Role).
    pub fn has_role(&self, role: &str) -> bool {
        self.user.as_ref().map(|u| u.has_role(role)).unwrap_or(false)
    }

    /// Otorisasi izin secara deklaratif di Controller.
    /// Mengembalikan Ok(()) jika diizinkan, atau Err(AppError::Forbidden) jika ditolak.
    pub fn authorize(&self, permission: &str) -> Result<(), AppError> {
        match &self.user {
            Some(u) if u.can(permission) => Ok(()),
            Some(_) => Err(AppError::Forbidden(format!("Anda tidak memiliki izin '{}'", permission))),
            None => Err(AppError::Unauthorized),
        }
    }

    /// Otorisasi peran (Role) secara deklaratif di Controller.
    pub fn authorize_role(&self, role: &str) -> Result<(), AppError> {
        match &self.user {
            Some(u) if u.has_role(role) => Ok(()),
            Some(_) => Err(AppError::Forbidden(format!("Role '{}' diperlukan untuk aksi ini", role))),
            None => Err(AppError::Unauthorized),
        }
    }

    /// Catat log audit secara asinkron (Enterprise Audit Trail).
    pub fn audit_log(
        &self,
        action: &str,
        resource: &str,
        resource_id: Option<String>,
        details: Option<serde_json::Value>,
        status: &str,
    ) {
        let user_id = self.user.as_ref().map(|u| u.sub.clone());
        let ip = self.header("x-forwarded-for")
            .or_else(|| self.header("x-real-ip"))
            .unwrap_or("127.0.0.1");
        let ua = self.header("user-agent").map(|s| s.to_string());

        crate::core::security::AuditTrail::record(
            user_id,
            ip,
            ua,
            action,
            resource,
            resource_id,
            details,
            status,
        );
    }

    /// Redirect jika user sudah login (misal: di halaman login/register).
    pub async fn redirect_if_authenticated(&self, path: &str) -> Option<axum::response::Response> {
        if self.is_authenticated() {
            use axum::response::IntoResponse;
            return Some(
                self.redirect(path)
                    .go()
                    .await
                    .unwrap_or_else(|e| e.into_response()),
            );
        }
        None
    }

    /// Mengambil nilai header HTTP sebagai string slice.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    /// Cek apakah client meminta response berformat JSON (ala Laravel $request->wantsJson()).
    /// Memeriksa header Accept untuk 'application/json' atau '*/*'.
    pub fn wants_json(&self) -> bool {
        if let Some(accept) = self.header("accept") {
            accept.contains("application/json")
        } else {
            false
        }
    }

    /// Cek apakah request payload bertipe JSON (Content-Type: application/json).
    pub fn is_json(&self) -> bool {
        if let Some(content_type) = self.header("content-type") {
            content_type.contains("application/json")
        } else {
            false
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    //  PARAMETER & QUERY HELPERS (ALA LARAVEL $request->...)
    // ─────────────────────────────────────────────────────────────────────────

    /// Ambil nilai path parameter (misal: :id pada route /api/contacts/:id).
    pub fn param(&self, key: &str) -> Option<&str> {
        self.params.get(key).map(|s| s.as_str())
    }

    /// Ambil nilai path parameter dan parse ke tipe data tujuan.
    pub fn param_as<T: std::str::FromStr>(&self, key: &str) -> Option<T> {
        self.param(key).and_then(|s| s.parse::<T>().ok())
    }

    /// Shortcut untuk mengambil ID dari route parameter (misal: :id).
    pub fn id(&self) -> Option<i64> {
        self.param_as::<i64>("id")
    }

    /// Ambil ID dari route parameter atau kembalikan AppError::BadRequest jika tidak ada atau tidak valid.
    pub fn id_or_fail(&self) -> Result<i64, AppError> {
        self.id().ok_or_else(|| AppError::BadRequest("Parameter ID wajib diberikan dan harus angka".to_string()))
    }

    /// Ambil nilai query string berdasarkan nama key (misal: ?search=budi).
    pub fn query_val(&self, key: &str) -> Option<String> {
        extract_query_val(&self.uri, key)
    }

    /// Ambil nomor halaman dari query parameter `?page=X` (default: 1).
    pub fn page(&self) -> usize {
        extract_page(&self.uri)
    }

    /// Ambil jumlah per halaman dari query parameter `?per_page=X` atau `?limit=X` (default: default_per_page).
    pub fn per_page(&self, default_per_page: usize) -> usize {
        extract_per_page(&self.uri, default_per_page)
    }

    /// Shortcut mengambil tuple (page, per_page) untuk paginasi instan ala Laravel.
    /// Default per_page adalah 10 jika tidak ditentukan di URL (?page=1&per_page=10).
    pub fn pagination(&self) -> (usize, usize) {
        (self.page(), self.per_page(10))
    }

    /// Deserialize seluruh query string ke dalam struct bertipe T.
    pub fn query<T: serde::de::DeserializeOwned>(&self) -> Result<T, AppError> {
        deserialize_query(&self.uri)
    }

    // ─────────────────────────────────────────────────────────────────────────
    //  RESPONSE HELPERS (MENGEMBALIKAN PakemResult / Ok(Response))
    // ─────────────────────────────────────────────────────────────────────────

    /// Shortcut untuk mengembalikan JSON response secara instan.
    pub fn json<T: serde::Serialize>(&self, value: T) -> PakemResult {
        resp_json(value)
    }

    /// Mengembalikan response JSON standar HTTP 200 OK:
    /// `{ "success": true, "data": ... }`
    pub fn ok<T: serde::Serialize>(&self, data: T) -> PakemResult {
        resp_ok(data)
    }

    /// Mengembalikan response JSON HTTP 200 OK dengan pesan sukses kustom:
    /// `{ "success": true, "message": "...", "data": ... }`
    pub fn success<T: serde::Serialize>(&self, data: T, message: &str) -> PakemResult {
        resp_success(data, message)
    }

    /// Mengembalikan response JSON HTTP 201 Created:
    /// `{ "success": true, "data": ... }`
    pub fn created<T: serde::Serialize>(&self, data: T) -> PakemResult {
        resp_created(data)
    }

    /// Mengembalikan response JSON HTTP 201 Created dengan pesan:
    pub fn created_with<T: serde::Serialize>(&self, data: T, message: &str) -> PakemResult {
        resp_created_with(data, message)
    }

    /// Mengembalikan response HTTP 204 No Content
    pub fn no_content(&self) -> PakemResult {
        resp_no_content()
    }

    /// Mengembalikan response JSON HTTP 404 Not Found:
    /// `{ "success": false, "error": "..." }`
    pub fn not_found(&self, message: &str) -> PakemResult {
        resp_error(axum::http::StatusCode::NOT_FOUND, message)
    }

    /// Mengembalikan response JSON HTTP 400 Bad Request:
    /// `{ "success": false, "error": "..." }`
    pub fn bad_request(&self, message: &str) -> PakemResult {
        resp_error(axum::http::StatusCode::BAD_REQUEST, message)
    }

    /// Mengembalikan response JSON HTTP 401 Unauthorized
    pub fn unauthorized(&self, message: &str) -> PakemResult {
        resp_error(axum::http::StatusCode::UNAUTHORIZED, message)
    }

    /// Mengembalikan response JSON HTTP 403 Forbidden
    pub fn forbidden(&self, message: &str) -> PakemResult {
        resp_error(axum::http::StatusCode::FORBIDDEN, message)
    }

    /// Mengembalikan response JSON HTTP 422 Unprocessable Entity (Validasi error)
    pub fn unprocessable<E: serde::Serialize>(&self, errors: E, message: &str) -> PakemResult {
        resp_unprocessable(errors, message)
    }

    /// Mengembalikan response JSON data paginasi bergaya Laravel:
    /// `{ "success": true, "data": [...], "meta": { "total": ..., "current_page": ..., "last_page": ..., "per_page": ... } }`
    pub fn paginate<T: serde::Serialize>(&self, paginator: crate::database::orm::LengthAwarePaginator<T>) -> PakemResult {
        resp_paginate(paginator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::auth::AuthUser;
    use crate::core::testing::TestApp;
    use axum::body::Body;
    use axum::http::{Request as HttpRequest, StatusCode};
    use axum::response::IntoResponse;
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_request_user_or_fail() {
        let app = TestApp::new().await;

        // 1. Uji ApiRequest::user_or_fail (guest -> Unauthorized 401, auth -> AuthUser + id())
        let api_guest = ApiRequest {
            state: app.state.clone(),
            user: None,
            headers: axum::http::HeaderMap::new(),
            uri: "/".parse().unwrap(),
            params: HashMap::new(),
        };
        let err = api_guest.user_or_fail().unwrap_err();
        assert!(matches!(err, AppError::Unauthorized));
        assert_eq!(err.into_response().status(), StatusCode::UNAUTHORIZED);

        let auth_user = AuthUser::with_name(7, "Budi", "budi@pakem.dev".into(), "admin".into(), vec![], 24);
        let api_auth = ApiRequest {
            user: Some(auth_user.clone()),
            ..api_guest
        };
        let u = api_auth.user_or_fail().unwrap();
        assert_eq!(u.id(), 7);
        assert_eq!(u.sub, "7");
        assert_eq!(u.email, "budi@pakem.dev");

        // 2. Uji Request::user_or_fail melalui router Axum penuh (unauthenticated -> 401)
        let session_store = crate::core::session::store::PakemSessionStore::Memory(
            tower_sessions::MemoryStore::default(),
        );
        let router = crate::core::application::Application::new()
            .with_web(crate::core::router::Router::new().get(
                "/_test_user_or_fail",
                |req: Request| async move {
                    let u = req.user_or_fail()?;
                    req.ok(serde_json::json!({ "id": u.id(), "sub": u.sub }))
                },
            ))
            .build_router(app.state.clone(), session_store);

        let resp = router
            .oneshot(
                HttpRequest::builder()
                    .uri("/_test_user_or_fail")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_bound_redirect_go_and_view_render_preserve_flash_errors_old_and_csrf() {
        let mut app = TestApp::new().await;

        let mut engine = crate::core::blade::BladeEngine::new();
        engine.templates.insert(
            "test_flash.blade.rs".to_string(),
            "csrf={{ csrf_token }}@foreach(flashes as f)|{{ f.kind }}={{ f.message }}@endforeach|err={{ errors.title }}|old={{ old.title }}".to_string(),
        );
        app.state.view = crate::core::view::ViewEngine::from_engine(
            engine,
            Some(app.state.lang.clone()),
        );

        let session_store = crate::core::session::store::PakemSessionStore::Memory(
            tower_sessions::MemoryStore::default(),
        );
        let router = crate::core::application::Application::new()
            .with_web(
                crate::core::router::Router::new()
                    .get("/_do_redirect", |req: Request| async move {
                        let mut errors = std::collections::HashMap::new();
                        errors.insert("title".to_string(), "Wajib diisi".to_string());
                        req.redirect("/_show_view")
                            .with_success("Berhasil disimpan!")
                            .with_errors(errors)
                            .with_input(serde_json::json!({ "title": "Judul Lama" }))
                            .go()
                            .await
                    })
                    .get("/_show_view", |req: Request| async move {
                        req.view("test_flash").render().await
                    }),
            )
            .build_router(app.state.clone(), session_store);

        let redirect_resp = router
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .uri("/_do_redirect")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(redirect_resp.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            redirect_resp
                .headers()
                .get(axum::http::header::LOCATION)
                .and_then(|v| v.to_str().ok()),
            Some("/_show_view")
        );

        let cookies: Vec<String> = redirect_resp
            .headers()
            .get_all(axum::http::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .filter_map(|s| s.split(';').next())
            .map(|s| s.to_string())
            .collect();
        assert!(!cookies.is_empty());

        let view_resp = router
            .oneshot(
                HttpRequest::builder()
                    .uri("/_show_view")
                    .header(axum::http::header::COOKIE, cookies.join("; "))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(view_resp.status(), StatusCode::OK);

        let body_bytes = axum::body::to_bytes(view_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let html = String::from_utf8(body_bytes.to_vec()).unwrap();

        assert!(html.contains("|success=Berhasil disimpan!"), "html: {html}");
        assert!(html.contains("|err=Wajib diisi"), "html: {html}");
        assert!(html.contains("|old=Judul Lama"), "html: {html}");
        let csrf_part = html
            .strip_prefix("csrf=")
            .and_then(|s| s.split('|').next())
            .unwrap_or("");
        assert!(!csrf_part.is_empty(), "CSRF token should be injected: {html}");
    }
}
