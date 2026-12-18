use axum::{extract::FromRequestParts, http::request::Parts};
use serde::{Deserialize, Serialize};
use tower_sessions::Session;

pub mod hash;
pub mod socialite;
pub mod blacklist;
pub mod rbac;

pub use blacklist::TokenBlacklist;
pub use rbac::{HasRolesAndPermissions, Role, Permission};

/// Hash Facade ala Laravel — Mendukung Tri-Layer Hashing (Layer 0 Sandi A-N) & Multi-Framework Migration
pub struct Hash;

impl Hash {
    /// Membuat hash password baru berstandar Tri-Layer Pakem
    pub fn make(plain: &str) -> String {
        self::hash::make(plain)
    }

    /// Verifikasi apakah password cocok dengan hash
    pub fn check(plain: &str, hashed: &str) -> bool {
        self::hash::check(plain, hashed)
    }

    /// Verifikasi apakah password cocok sekaligus memeriksa kebutuhan migrasi hash legacy
    pub fn check_with_migration(plain: &str, hashed: &str) -> (bool, bool) {
        self::hash::check_with_migration(plain, hashed)
    }
}

/// ID pengguna terverifikasi bertipe ketat (`Copy` newtype).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UserId(pub i64);

impl UserId {
    #[inline]
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl std::fmt::Display for UserId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<UserId> for i64 {
    fn from(id: UserId) -> Self {
        id.0
    }
}

/// Parse claim `sub` secara ketat menjadi [`UserId`].
///
/// Menolak string kosong, non-numerik, atau `<= 0` dengan `401 Unauthorized` serta
/// log terstruktur `tracing::warn!` (tidak pernah fallback ke `1` atau `0`).
pub fn parse_sub_strict(sub: &str, request_id: &str) -> Result<UserId, crate::core::error::AppError> {
    let trimmed = sub.trim();
    if trimmed.is_empty() {
        tracing::warn!(request_id = %request_id, "Claim 'sub' kosong saat validasi autentikasi");
        return Err(crate::core::error::AppError::Unauthorized);
    }
    match trimmed.parse::<i64>() {
        Ok(id) if id > 0 => Ok(UserId(id)),
        _ => {
            tracing::warn!(
                request_id = %request_id,
                sub = %trimmed,
                "Claim 'sub' tidak valid atau non-numerik; menolak dengan 401"
            );
            Err(crate::core::error::AppError::Unauthorized)
        }
    }
}

/// AuthUser — Representasi pengguna yang terautentikasi.
/// Berfungsi sebagai Model data JWT sekaligus Custom Extractor (Dependency Injection).
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AuthUser {
    pub sub: String, // user_id
    #[serde(default)]
    pub name: String,
    pub email: String,
    pub role: String,
    pub permissions: Vec<String>,
    pub exp: usize, // Unix timestamp — kapan token expire
    pub iat: usize, // Unix timestamp — kapan token dibuat
}

impl AuthUser {
    pub fn new(
        user_id: i64,
        email: String,
        role: String,
        permissions: Vec<String>,
        hours: usize,
    ) -> Self {
        Self::with_name(user_id, "", email, role, permissions, hours)
    }

    pub fn with_name(
        user_id: i64,
        name: impl Into<String>,
        email: String,
        role: String,
        permissions: Vec<String>,
        hours: usize,
    ) -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as usize;
        let mut n = name.into();
        if n.is_empty() {
            n = email.split('@').next().unwrap_or("Pengguna").to_string();
        }
        Self {
            sub: user_id.to_string(),
            name: n,
            email,
            role,
            permissions,
            iat: now,
            exp: now + (hours * 3600),
        }
    }

    /// Ambil ID numerik pengguna dari claim `sub`.
    pub fn id(&self) -> i64 {
        self.sub.parse::<i64>().unwrap_or(0)
    }

    /// Ambil [`UserId`] terverifikasi secara ketat dari claim `sub` (menolak `sub` invalid dengan 401).
    pub fn user_id(&self) -> Result<UserId, crate::core::error::AppError> {
        parse_sub_strict(&self.sub, "-")
    }

    /// Ambil nama tampilan pengguna. Jika nama kosong, gunakan bagian awal email.
    pub fn display_name(&self) -> &str {
        if !self.name.is_empty() {
            &self.name
        } else {
            self.email.split('@').next().unwrap_or("Pengguna")
        }
    }

    /// Cek izin secara langsung.
    pub fn can(&self, permission: &str) -> bool {
        <Self as HasRolesAndPermissions>::can(self, permission)
    }

    /// Cek peran secara langsung.
    pub fn has_role(&self, role: &str) -> bool {
        <Self as HasRolesAndPermissions>::has_role(self, role)
    }
}

/// Implementasi Extractor agar AuthUser bisa langsung disuntikkan ke parameter Controller.
impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = crate::core::error::AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        // Ambil dari extension yang sudah disuntikkan oleh middleware auth
        let req_id = parts
            .headers
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-");
        let user = parts
            .extensions
            .get::<Self>()
            .cloned()
            .ok_or(crate::core::error::AppError::Unauthorized)?;
        parse_sub_strict(&user.sub, req_id)?;
        Ok(user)
    }
}

/// Auth Facade — Memberikan API yang bersih untuk operasi autentikasi.
pub struct Auth;

impl Auth {
    /// Hash password.
    pub fn make_hash(plain: &str) -> String {
        self::hash::make(plain)
    }

    /// Verifikasi password.
    pub fn verify(plain: &str, hashed: &str) -> bool {
        self::hash::check(plain, hashed)
    }

    /// Verifikasi apakah password cocok dengan hash.
    pub fn check(plain: &str, hashed: &str) -> bool {
        self::hash::check(plain, hashed)
    }

    /// Hasilkan AuthUser baru.
    pub fn user(user_id: i64, email: String, role: String, permissions: Vec<String>) -> AuthUser {
        AuthUser::new(user_id, email, role, permissions, 24)
    }

    /// Simpan user ke session (Login).
    pub async fn login(session: &Session, auth_user: AuthUser) -> Result<(), tower_sessions::session::Error> {
        // Simpan User object untuk akses cepat via req.user
        let _ = session.insert("user", auth_user.clone()).await;

        // Simpan JWT untuk divalidasi oleh web_auth_required middleware
        if let Ok(token) = crate::http::auth::generate_token(&auth_user) {
            let _ = session.insert("jwt", token).await;
        }
        Ok(())
    }

    /// Hapus user dari session (Logout).
    pub async fn logout(session: &Session) {
        session.clear().await;
    }
}
