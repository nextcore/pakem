//! Streaming multipart upload engine dengan magic-byte sniffing, batas ukuran per-berkas &
//! total request, guard RAII untuk berkas sementara, serta siklus hidup atomik bersama `TxScope`.

use crate::core::error::AppError;
use crate::core::runtime::Ctx;
use axum::extract::{FromRequest, Multipart};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncWriteExt;

/// Konfigurasi batas keamanan untuk parsing multipart streaming.
#[derive(Debug, Clone, Copy)]
pub struct UploadConfig {
    pub max_kb: u64,
    pub max_request_bytes: u64,
    pub max_fields: usize,
    pub allow_images: bool,
    pub allow_pdf: bool,
}

impl Default for UploadConfig {
    fn default() -> Self {
        Self {
            max_kb: 2048,
            max_request_bytes: 16 * 1024 * 1024,
            max_fields: 32,
            allow_images: true,
            allow_pdf: true,
        }
    }
}

/// Penjaga RAII untuk berkas sementara di filesystem yang menghapus berkas secara non-blocking
/// via `tokio::task::spawn_blocking` saat di-drop kecuali sudah di-disarm setelah promosi atomik.
#[derive(Debug)]
pub struct TempUploadGuard {
    path: Mutex<Option<PathBuf>>,
}

impl TempUploadGuard {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path: Mutex::new(Some(path)),
        }
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.path.lock().ok().and_then(|g| g.clone())
    }

    /// Matikan auto-cleanup setelah berkas dipromosikan secara atomik ke tujuan akhir.
    pub fn disarm(&self) -> Option<PathBuf> {
        self.path.lock().ok().and_then(|mut g| g.take())
    }
}

impl Drop for TempUploadGuard {
    fn drop(&mut self) {
        if let Some(p) = self.path.get_mut().ok().and_then(Option::take) {
            spawn_remove_file(p);
        }
    }
}

/// Hapus berkas tanpa memblokir thread worker Tokio.
pub fn spawn_remove_file(path: PathBuf) {
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn_blocking(move || {
            let _ = std::fs::remove_file(&path);
        });
    } else {
        let _ = std::fs::remove_file(&path);
    }
}

/// Representasi berkas hasil streaming upload yang telah lolos pemeriksaan magic-bytes dan batas ukuran.
#[derive(Debug, Clone)]
pub struct Upload {
    temp: Arc<TempUploadGuard>,
    temp_path: PathBuf,
    storage_root: PathBuf,
    detected_mime: &'static str,
    verified_ext: &'static str,
    size_bytes: u64,
}

impl Serialize for Upload {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Meta<'a> {
            mime: &'a str,
            ext: &'a str,
            size_bytes: u64,
        }
        Meta {
            mime: self.detected_mime,
            ext: self.verified_ext,
            size_bytes: self.size_bytes,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Upload {
    fn deserialize<D: Deserializer<'de>>(_deserializer: D) -> Result<Self, D::Error> {
        Err(serde::de::Error::custom(
            "Upload hanya dapat dibaca dari request multipart/form-data",
        ))
    }
}

impl Upload {
    /// Buat `Upload` dari berkas sementara yang sudah diverifikasi (berguna untuk pengujian/internal).
    pub fn from_temp(
        temp_path: PathBuf,
        storage_root: PathBuf,
        detected_mime: &'static str,
        verified_ext: &'static str,
        size_bytes: u64,
    ) -> Self {
        let guard = Arc::new(TempUploadGuard::new(temp_path.clone()));
        Self {
            temp: guard,
            temp_path,
            storage_root,
            detected_mime,
            verified_ext,
            size_bytes,
        }
    }

    pub fn mime(&self) -> &'static str {
        self.detected_mime
    }

    pub fn extension(&self) -> &'static str {
        self.verified_ext
    }

    pub fn size_bytes(&self) -> u64 {
        self.size_bytes
    }

    pub fn temp_path(&self) -> &Path {
        &self.temp_path
    }

    /// Promosikan berkas sementara ke `<storage_root>/<prefix>/<uuidv7>.<verified_ext>` secara atomik
    /// dan daftarkan `tx_on_rollback` untuk menghapus berkas baru bila transaksi dibatalkan.
    pub async fn store_image(&self, prefix: &str) -> Result<String, AppError> {
        store_image_to_root(&self.storage_root, prefix, self).await
    }
}

/// Deteksi tipe MIME dan ekstensi terverifikasi dari 16-32 byte awal berkas (magic bytes).
///
/// Mengembalikan `None` jika signature tidak dikenal atau berpotensi spoofed.
pub fn sniff_upload_magic(header: &[u8]) -> Option<(&'static str, &'static str)> {
    if header.starts_with(b"\xFF\xD8\xFF") {
        Some(("image/jpeg", "jpg"))
    } else if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image/png", "png"))
    } else if header.len() >= 12 && &header[..4] == b"RIFF" && &header[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else if header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a") {
        Some(("image/gif", "gif"))
    } else if header.starts_with(b"%PDF-") {
        Some(("application/pdf", "pdf"))
    } else {
        None
    }
}

/// Validasi prefix direktori upload terhadap allowlist ketat `[a-z0-9_-/]` tanpa traversal.
pub fn validate_upload_prefix(prefix: &str) -> Result<&str, AppError> {
    let p = prefix.trim();
    if p.is_empty()
        || p.starts_with('/')
        || p.ends_with('/')
        || p.starts_with('\\')
        || p.ends_with('\\')
        || p.contains("..")
        || p.contains('\0')
        || !p
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-' || b == b'/')
    {
        return Err(AppError::ValidationError(format!(
            "Prefix upload '{}' tidak valid (hanya [a-z0-9_-/] tanpa '..' atau '/')",
            prefix
        )));
    }
    Ok(p)
}

/// Pastikan path relatif berada ketat di dalam `root` tanpa komponen `..`, root dir, atau symlink.
pub fn resolve_safe_storage_target(root: &Path, rel: &str) -> Result<PathBuf, AppError> {
    if rel.contains('\0') || rel.starts_with('/') || rel.starts_with('\\') {
        return Err(AppError::ValidationError("Path tujuan upload tidak valid".into()));
    }
    let rel_path = Path::new(rel);
    for comp in rel_path.components() {
        match comp {
            Component::Normal(_) => {}
            _ => {
                return Err(AppError::ValidationError(
                    "Path tujuan upload mengandung komponen terlarang".into(),
                ));
            }
        }
    }

    let joined = root.join(rel_path);
    // Cek symlink pada direktori induk yang sudah ada
    let mut cur = root.to_path_buf();
    if let Some(parent) = rel_path.parent() {
        for comp in parent.components() {
            cur.push(comp.as_os_str());
            if let Ok(meta) = std::fs::symlink_metadata(&cur) {
                if meta.file_type().is_symlink() {
                    return Err(AppError::ValidationError(
                        "Direktori tujuan upload tidak boleh berupa symlink".into(),
                    ));
                }
            }
        }
    }
    if let Ok(meta) = std::fs::symlink_metadata(&joined) {
        if meta.file_type().is_symlink() {
            return Err(AppError::ValidationError(
                "Berkas tujuan upload tidak boleh berupa symlink".into(),
            ));
        }
    }
    Ok(joined)
}

/// Promosikan `Upload` secara atomik ke `<root>/<prefix>/<uuidv7>.<verified_ext>` dan
/// daftarkan `tx_on_rollback` untuk membersihkan berkas baru jika transaksi gagal.
pub async fn store_image_to_root(
    root: &Path,
    prefix: &str,
    upload: &Upload,
) -> Result<String, AppError> {
    let clean_prefix = validate_upload_prefix(prefix)?;
    let filename = format!("{}.{}", uuid::Uuid::now_v7(), upload.verified_ext);
    let rel_path = format!("{}/{}", clean_prefix, filename);
    let dest_path = resolve_safe_storage_target(root, &rel_path)?;

    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| AppError::Generic(format!("Gagal membuat direktori upload: {e}")))?;
    }

    let src = upload
        .temp
        .path()
        .ok_or_else(|| AppError::BadRequest("Berkas upload sudah dipindahkan sebelumnya".into()))?;

    tokio::fs::rename(&src, &dest_path)
        .await
        .map_err(|e| AppError::Generic(format!("Gagal memindahkan berkas upload: {e}")))?;

    // Disarm guard hanya setelah rename atomik berhasil
    upload.temp.disarm();

    // Daftarkan pembersihan otomatis bila transaksi DB di sekitarnya mengalami rollback
    let rollback_path = dest_path;
    crate::database::ambient::tx_on_rollback(move || {
        spawn_remove_file(rollback_path);
    });

    Ok(rel_path)
}

/// Jadwalkan penghapusan berkas lama HANYA setelah commit transaksi DB terluar berhasil.
///
/// Jika tidak ada transaksi aktif, penghapusan langsung dijalankan via `spawn_blocking`.
pub fn storage_delete_after_commit(root: PathBuf, rel_path: Option<String>) {
    let Some(rel) = rel_path else {
        return;
    };
    let trimmed = rel.trim();
    if trimmed.is_empty() {
        return;
    }
    let Ok(target) = resolve_safe_storage_target(&root, trimmed) else {
        tracing::warn!(path = %trimmed, "Mengabaikan path hapus yang tidak aman");
        return;
    };
    crate::database::ambient::tx_on_commit(move || {
        spawn_remove_file(target);
    });
}

/// Hasil parsing multipart streaming (field teks + berkas `Upload` terverifikasi).
#[derive(Debug, Default)]
pub struct ParsedMultipart {
    pub fields: HashMap<String, String>,
    pub files: HashMap<String, Upload>,
}

/// Streaming parser untuk `axum::extract::Multipart` dengan batas ukuran per-file & total request,
/// serta magic-byte sniffing sebelum seluruh payload ditulis ke disk.
pub async fn stream_multipart(
    mut multipart: Multipart,
    storage_root: &Path,
    cfg: UploadConfig,
    per_file_max_kb: &HashMap<String, u64>,
) -> Result<ParsedMultipart, AppError> {
    let tmp_dir = storage_root.join(".tmp");
    tokio::fs::create_dir_all(&tmp_dir)
        .await
        .map_err(|e| AppError::Generic(format!("Gagal menyiapkan direktori sementara upload: {e}")))?;

    let mut out = ParsedMultipart::default();
    let mut total_bytes: u64 = 0;
    let mut field_count: usize = 0;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Multipart tidak valid: {e}")))?
    {
        field_count += 1;
        if field_count > cfg.max_fields {
            return Err(AppError::PayloadTooLarge(format!(
                "Jumlah field multipart melebihi batas {}",
                cfg.max_fields
            )));
        }

        let name = field.name().unwrap_or("file").to_string();
        let is_file = field.file_name().is_some();

        if !is_file {
            let mut text_buf = Vec::new();
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|e| AppError::BadRequest(format!("Gagal membaca field multipart: {e}")))?
            {
                total_bytes = total_bytes.saturating_add(chunk.len() as u64);
                if total_bytes > cfg.max_request_bytes || text_buf.len() + chunk.len() > 256 * 1024 {
                    return Err(AppError::PayloadTooLarge(
                        "Ukuran payload request melebihi batas maksimum".into(),
                    ));
                }
                text_buf.extend_from_slice(&chunk);
            }
            let val = String::from_utf8(text_buf)
                .map_err(|_| AppError::ValidationError(format!("Field '{}' bukan UTF-8 valid", name)))?;
            out.fields.insert(name, val);
            continue;
        }

        let file_limit_kb = per_file_max_kb.get(&name).copied().unwrap_or(cfg.max_kb);
        let file_limit_bytes = file_limit_kb.saturating_mul(1024);

        let mut header_buf: Vec<u8> = Vec::with_capacity(32);
        let mut detected: Option<(&'static str, &'static str)> = None;
        let mut file_handle: Option<tokio::fs::File> = None;
        let mut guard: Option<Arc<TempUploadGuard>> = None;
        let mut temp_path: Option<PathBuf> = None;
        let mut file_bytes: u64 = 0;

        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|e| AppError::BadRequest(format!("Gagal membaca stream berkas '{}': {e}", name)))?
        {
            let chunk_len = chunk.len() as u64;
            file_bytes = file_bytes.saturating_add(chunk_len);
            total_bytes = total_bytes.saturating_add(chunk_len);

            if file_bytes > file_limit_bytes || total_bytes > cfg.max_request_bytes {
                // Drop guard -> spawn_blocking unlink temp file otomatis
                drop(file_handle);
                drop(guard);
                return Err(AppError::PayloadTooLarge(format!(
                    "Ukuran berkas '{}' melebihi batas {} KB",
                    name, file_limit_kb
                )));
            }

            if detected.is_none() {
                let need = 32usize.saturating_sub(header_buf.len());
                let take = need.min(chunk.len());
                header_buf.extend_from_slice(&chunk[..take]);

                if header_buf.len() >= 12 || chunk.is_empty() {
                    if let Some((mime, ext)) = sniff_upload_magic(&header_buf) {
                        let allowed = (ext == "pdf" && cfg.allow_pdf)
                            || (ext != "pdf" && cfg.allow_images);
                        if !allowed {
                            return Err(AppError::ValidationError(format!(
                                "Tipe berkas '{}' ({}) tidak diizinkan",
                                name, mime
                            )));
                        }
                        detected = Some((mime, ext));

                        let tmp_file = tmp_dir.join(format!("{}.part", uuid::Uuid::now_v7()));
                        let mut f = tokio::fs::File::create(&tmp_file).await.map_err(|e| {
                            AppError::Generic(format!("Gagal membuat berkas sementara: {e}"))
                        })?;
                        f.write_all(&header_buf).await.map_err(|e| {
                            AppError::Generic(format!("Gagal menulis header berkas: {e}"))
                        })?;
                        if take < chunk.len() {
                            f.write_all(&chunk[take..]).await.map_err(|e| {
                                AppError::Generic(format!("Gagal menulis isi berkas: {e}"))
                            })?;
                        }
                        guard = Some(Arc::new(TempUploadGuard::new(tmp_file.clone())));
                        temp_path = Some(tmp_file);
                        file_handle = Some(f);
                        continue;
                    } else if header_buf.len() >= 32 {
                        return Err(AppError::ValidationError(format!(
                            "Signature berkas '{}' tidak valid atau tipe file tidak didukung",
                            name
                        )));
                    }
                }
            } else if let Some(ref mut f) = file_handle {
                f.write_all(&chunk)
                    .await
                    .map_err(|e| AppError::Generic(format!("Gagal menulis stream berkas: {e}")))?;
            }
        }

        // Jika stream habis sebelum 32 byte, cek signature header yang terkumpul
        if detected.is_none() {
            if let Some((mime, ext)) = sniff_upload_magic(&header_buf) {
                let allowed =
                    (ext == "pdf" && cfg.allow_pdf) || (ext != "pdf" && cfg.allow_images);
                if !allowed {
                    return Err(AppError::ValidationError(format!(
                        "Tipe berkas '{}' ({}) tidak diizinkan",
                        name, mime
                    )));
                }
                let tmp_file = tmp_dir.join(format!("{}.part", uuid::Uuid::now_v7()));
                let mut f = tokio::fs::File::create(&tmp_file).await.map_err(|e| {
                    AppError::Generic(format!("Gagal membuat berkas sementara: {e}"))
                })?;
                f.write_all(&header_buf).await.map_err(|e| {
                    AppError::Generic(format!("Gagal menulis berkas: {e}"))
                })?;
                f.flush().await.map_err(|e| {
                    AppError::Generic(format!("Gagal flush berkas: {e}"))
                })?;
                let g = Arc::new(TempUploadGuard::new(tmp_file.clone()));
                out.files.insert(
                    name,
                    Upload {
                        temp: g,
                        temp_path: tmp_file,
                        storage_root: storage_root.to_path_buf(),
                        detected_mime: mime,
                        verified_ext: ext,
                        size_bytes: file_bytes,
                    },
                );
                continue;
            }
            if !header_buf.is_empty() {
                return Err(AppError::ValidationError(format!(
                    "Signature berkas '{}' tidak valid atau tipe file tidak didukung",
                    name
                )));
            }
            // Field file kosong tanpa byte (misalnya input file opsional tidak diisi)
            continue;
        }

        if let Some(mut f) = file_handle {
            f.flush()
                .await
                .map_err(|e| AppError::Generic(format!("Gagal flush berkas: {e}")))?;
        }

        if let (Some((mime, ext)), Some(g), Some(tp)) = (detected, guard, temp_path) {
            out.files.insert(
                name,
                Upload {
                    temp: g,
                    temp_path: tp,
                    storage_root: storage_root.to_path_buf(),
                    detected_mime: mime,
                    verified_ext: ext,
                    size_bytes: file_bytes,
                },
            );
        }
    }

    Ok(out)
}

/// Parse multipart request dari [`Ctx`] untuk digunakan oleh macro `#[request]` yang memiliki field `Upload`.
pub async fn parse_multipart_from_ctx(
    ctx: &Ctx,
    per_file_max_kb: &HashMap<String, u64>,
) -> Result<ParsedMultipart, AppError> {
    let body = ctx.take_body().await?;
    let req = axum::http::Request::from_parts(ctx.parts().clone(), body);
    let multipart = Multipart::from_request(req, ctx.state())
        .await
        .map_err(|e| AppError::BadRequest(format!("Gagal membaca multipart request: {e}")))?;

    let root = ctx
        .state()
        .storage
        .default()
        .local_root()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("storage/app"));

    stream_multipart(multipart, &root, UploadConfig::default(), per_file_max_kb).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::ambient::run_transactional_on;
    use crate::testing::TestApp;
    use axum::{Router, body::Body, http::{Request as HttpRequest, StatusCode}, routing::post};
    use std::sync::Mutex;
    use tower::util::ServiceExt;

    fn build_multipart_body(
        boundary: &str,
        field_name: &str,
        filename: &str,
        content_type: &str,
        data: &[u8],
    ) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!(
                "Content-Disposition: form-data; name=\"{field_name}\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(data);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        body
    }

    #[tokio::test]
    async fn wave4_spoofed_oversized_and_path_traversal_uploads() {
        let tmp_root = std::env::temp_dir().join(format!("pakem_w4_up_{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&tmp_root).unwrap();

        let captured_paths: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let cap_clone = captured_paths.clone();
        let root_clone = tmp_root.clone();

        let app = Router::new().route(
            "/upload",
            post(move |mp: Multipart| {
                let root = root_clone.clone();
                let cap = cap_clone.clone();
                async move {
                    let mut limits = HashMap::new();
                    limits.insert("avatar".to_string(), 2_u64);
                    let parsed =
                        stream_multipart(mp, &root, UploadConfig::default(), &limits).await?;
                    if let Some(up) = parsed.files.get("avatar") {
                        let rel = store_image_to_root(&root, "avatars", up).await?;
                        cap.lock().unwrap().push(rel.clone());
                        Ok::<_, AppError>(axum::Json(serde_json::json!({ "path": rel })))
                    } else {
                        Err(AppError::BadRequest("missing".into()))
                    }
                }
            }),
        );

        let spoof_body = build_multipart_body(
            "BOUND1",
            "avatar",
            "shell.jpg",
            "image/jpeg",
            b"<?php system($_GET['cmd']); ?>",
        );
        let res1 = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/upload")
                    .header("content-type", "multipart/form-data; boundary=BOUND1")
                    .body(Body::from(spoof_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res1.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let mut big_png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
        big_png.resize(4096, 0xAA);
        let big_body = build_multipart_body("BOUND2", "avatar", "big.png", "image/png", &big_png);
        let res2 = app
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/upload")
                    .header("content-type", "multipart/form-data; boundary=BOUND2")
                    .body(Body::from(big_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res2.status(), StatusCode::PAYLOAD_TOO_LARGE);
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        let tmp_dir = tmp_root.join(".tmp");
        let leftover = std::fs::read_dir(&tmp_dir)
            .map(|it| it.count())
            .unwrap_or(0);
        assert_eq!(leftover, 0);

        let valid_png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00";
        let trav_body = build_multipart_body(
            "BOUND3",
            "avatar",
            "../../etc/passwd.png",
            "image/png",
            valid_png,
        );
        let res3 = app
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/upload")
                    .header("content-type", "multipart/form-data; boundary=BOUND3")
                    .body(Body::from(trav_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res3.status(), StatusCode::OK);
        let stored_rel = captured_paths.lock().unwrap()[0].clone();
        assert!(stored_rel.starts_with("avatars/"));
        assert!(stored_rel.ends_with(".png"));
        assert!(!stored_rel.contains(".."));
        assert!(tmp_root.join(&stored_rel).exists());

        let dummy_tmp = tmp_root.join("dummy.png");
        std::fs::write(&dummy_tmp, valid_png).unwrap();
        let up = Upload::from_temp(
            dummy_tmp,
            tmp_root.clone(),
            "image/png",
            "png",
            valid_png.len() as u64,
        );
        let bad_prefix = store_image_to_root(&tmp_root, "../secrets", &up).await;
        assert!(matches!(bad_prefix, Err(AppError::ValidationError(_))));

        let _ = std::fs::remove_dir_all(&tmp_root);
    }

    #[tokio::test]
    async fn wave4_atomic_store_image_lifecycle_with_tx_scope() {
        let tmp_root = std::env::temp_dir().join(format!("pakem_w4_tx_{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(tmp_root.join("covers")).unwrap();

        let app = TestApp::new().await;
        let pool = app.state.db().clone();

        let old_rel = "covers/old_cover.png".to_string();
        let old_abs = tmp_root.join(&old_rel);
        std::fs::write(&old_abs, b"\x89PNG\r\n\x1a\nOLD").unwrap();

        let tmp_new_1 = tmp_root.join("new1.png");
        std::fs::write(&tmp_new_1, b"\x89PNG\r\n\x1a\nNEW1").unwrap();
        let up1 = Upload::from_temp(tmp_new_1, tmp_root.clone(), "image/png", "png", 12);

        let mut stored_new_1 = String::new();
        let res_fail: Result<(), AppError> = run_transactional_on(&pool, || async {
            stored_new_1 = store_image_to_root(&tmp_root, "covers", &up1).await?;
            assert!(tmp_root.join(&stored_new_1).exists());
            storage_delete_after_commit(tmp_root.clone(), Some(old_rel.clone()));
            Err(AppError::BadRequest("Simulasi gagal DB".into()))
        })
        .await;
        assert!(res_fail.is_err());
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        assert!(!tmp_root.join(&stored_new_1).exists());
        assert!(old_abs.exists());

        let tmp_new_2 = tmp_root.join("new2.png");
        std::fs::write(&tmp_new_2, b"\x89PNG\r\n\x1a\nNEW2").unwrap();
        let up2 = Upload::from_temp(tmp_new_2, tmp_root.clone(), "image/png", "png", 12);

        let mut stored_new_2 = String::new();
        let res_ok: Result<(), AppError> = run_transactional_on(&pool, || async {
            stored_new_2 = store_image_to_root(&tmp_root, "covers", &up2).await?;
            storage_delete_after_commit(tmp_root.clone(), Some(old_rel.clone()));
            Ok(())
        })
        .await;
        assert!(res_ok.is_ok());
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        assert!(tmp_root.join(&stored_new_2).exists());
        assert!(!old_abs.exists());

        let _ = std::fs::remove_dir_all(&tmp_root);
    }
}
