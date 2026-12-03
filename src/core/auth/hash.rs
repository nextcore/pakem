use bcrypt::hash;
use crate::core::security::legacy_adapter::LegacyAuthAdapter;
use crate::core::security::sandi_an::SandiAN;

/// Helper untuk menyelesaikan APP_KEY rahasia aplikasi dari konfigurasi / .env
fn resolve_app_key() -> String {
    let key = &crate::config::app().key;
    if !key.is_empty() {
        return key.clone();
    }
    std::env::var("APP_KEY")
        .or_else(|_| std::env::var("JWT_SECRET"))
        .unwrap_or_else(|_| "pakem-app-secret-pepper-key-2026".to_string())
}

/// Menghasilkan hash kata sandi berstandar full Bcrypt (default saat `AUTH_TRI_LAYER=false`).
pub fn make_bcrypt(password: &str) -> String {
    let cost = crate::config::auth().bcrypt_cost;
    hash(password, cost).expect("Gagal melakukan hashing password Bcrypt")
}

/// Menghasilkan hash kata sandi dengan skema Tri-Layer Pakem (`Sandi A-N + HMAC Pepper + Bcrypt`).
pub fn make_tri_layer(password: &str) -> String {
    let app_key = resolve_app_key();
    make_with_key(password, &app_key)
}

/// Menghasilkan hash kata sandi berstandar Tri-Layer Pakem dengan `app_key` eksplisit.
pub fn make_with_key(password: &str, app_key: &str) -> String {
    let cost = crate::config::auth().bcrypt_cost;
    let sandi = SandiAN::encode_with_key(password, app_key);
    let pepper = LegacyAuthAdapter::compute_pepper(&sandi, app_key);
    hash(pepper, cost).expect("Gagal melakukan hashing password Tri-Layer Pakem")
}

/// Verifikasi kata sandi terhadap satu atau lebih `APP_KEY` (lintas aplikasi / rotasi kunci).
pub fn check_with_keys(password: &str, hashed: &str, keys: &[&str]) -> bool {
    for k in keys {
        let (ok, _) = LegacyAuthAdapter::verify_and_check_migration(password, hashed, Some(k));
        if ok {
            return true;
        }
    }
    false
}

/// Menghasilkan hash kata sandi sesuai konfigurasi `AUTH_TRI_LAYER` di `.env`:
/// - `AUTH_TRI_LAYER=false` (default): full standard Bcrypt.
/// - `AUTH_TRI_LAYER=true`: Tri-Layer Pakem (Sandi A-N + HMAC-SHA256 Pepper + Bcrypt).
pub fn make(password: &str) -> String {
    if crate::config::auth().tri_layer {
        make_tri_layer(password)
    } else {
        make_bcrypt(password)
    }
}

/// Verifikasi apakah kata sandi mentah cocok dengan hash di database.
/// Mendukung kompatibilitas multi-framework (Pakem Tri-Layer, Laravel Bcrypt, CodeIgniter SHA1, dan MD5).
pub fn check(password: &str, hashed: &str) -> bool {
    let (is_valid, _) = check_with_migration(password, hashed);
    is_valid
}

/// Verifikasi kata sandi sekaligus memeriksa apakah hash membutuhkan migrasi / re-hash transparan.
/// 
/// Mengembalikan:
/// - `is_valid: bool`: Kata sandi benar/salah.
/// - `needs_rehash: bool`: True jika kata sandi cocok tetapi masih berformat lama (Laravel/CI/MD5).
/// 
/// # Contoh Penggunaan di Auth Controller:
/// ```rust,no_run
/// use pakem::core::auth::hash;
/// 
/// let user_password = "$2y$10$...";
/// let (valid, needs_rehash) = hash::check_with_migration("password123", user_password);
/// if valid {
///     if needs_rehash {
///         let new_hash = hash::make("password123");
///         // Update database secara otomatis: User::query(req.db()).where_eq("id", user.id).update(...);
///     }
///     // Lanjutkan proses login
/// }
/// ```
pub fn check_with_migration(password: &str, hashed: &str) -> (bool, bool) {
    let app_key = resolve_app_key();
    let (ok, needs_rehash) = LegacyAuthAdapter::verify_and_check_migration(password, hashed, Some(&app_key));
    if ok {
        return (true, needs_rehash);
    }
    for fallback_key in &crate::config::auth().fallback_keys {
        let (fb_ok, _) = LegacyAuthAdapter::verify_and_check_migration(password, hashed, Some(fallback_key));
        if fb_ok {
            // Cocok dengan fallback key lintas app -> sarankan re-hash ke APP_KEY aplikasi saat ini
            return (true, true);
        }
    }
    (false, false)
}
