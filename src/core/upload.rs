#[cfg(feature = "multipart")]
use crate::core::application::AppState;
#[cfg(feature = "multipart")]
use axum::{body::Body, extract::{FromRequest, Multipart}, http::Request};
#[cfg(feature = "media")]
use image::ImageFormat;
#[cfg(feature = "multipart")]
use std::collections::HashMap;
#[cfg(feature = "media")]
use std::io::Cursor;

/// Abstraksi target storage agar `store`, `store_as`, dan `store_image`
/// dapat dipanggil dengan `req.storage()`, `req`, maupun `&req` tanpa `&`.
pub trait IntoStorage {
    fn as_storage(&self) -> &crate::core::storage::Storage;
}

impl IntoStorage for crate::core::storage::Storage {
    fn as_storage(&self) -> &crate::core::storage::Storage {
        self
    }
}

impl IntoStorage for &crate::core::storage::Storage {
    fn as_storage(&self) -> &crate::core::storage::Storage {
        self
    }
}

impl IntoStorage for crate::core::request::Request {
    fn as_storage(&self) -> &crate::core::storage::Storage {
        &self.state.storage
    }
}

impl IntoStorage for &crate::core::request::Request {
    fn as_storage(&self) -> &crate::core::storage::Storage {
        &self.state.storage
    }
}

/// UploadedFile — Membungkus data file hasil upload dengan helper methods.
#[derive(Clone)]
pub struct UploadedFile {
    pub name: String,
    pub original_name: String,
    pub content_type: String,
    pub data: Vec<u8>,
}

impl UploadedFile {
    pub fn extension(&self) -> String {
        std::path::Path::new(&self.original_name)
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_lowercase()
    }

    pub fn size(&self) -> usize {
        self.data.len()
    }

    pub fn is_image(&self) -> bool {
        self.content_type.starts_with("image/")
    }

    /// Simpan file ke storage dengan nama unik otomatis.
    pub async fn store<S: IntoStorage>(
        &self,
        target: S,
        directory: &str,
    ) -> Result<String, String> {
        let hash = uuid::Uuid::new_v4().to_string(); // Menggunakan UUID agar unik
        let filename = format!("{}.{}", hash, self.extension());
        let path = format!("{}/{}", directory.trim_end_matches('/'), filename);

        target.as_storage().put(&path, &self.data).await?;
        Ok(path)
    }

    /// Simpan file dengan nama spesifik.
    pub async fn store_as<S: IntoStorage>(
        &self,
        target: S,
        directory: &str,
        name: &str,
    ) -> Result<String, String> {
        let path = format!("{}/{}", directory.trim_end_matches('/'), name);
        target.as_storage().put(&path, &self.data).await?;
        Ok(path)
    }

    /// Resize gambar (mengubah ukuran data di memory). Memerlukan feature `media`.
    #[allow(unused_mut)]
    pub fn resize(mut self, width: u32, height: u32) -> Self {
        #[cfg(feature = "media")]
        if let Ok(img) = image::load_from_memory(&self.data) {
            let resized = img.resize(width, height, image::imageops::FilterType::Lanczos3);
            let mut buf = Cursor::new(Vec::new());
            let format = ImageFormat::from_extension(self.extension()).unwrap_or(ImageFormat::Png);
            if resized.write_to(&mut buf, format).is_ok() {
                self.data = buf.into_inner();
            }
        }
        #[cfg(not(feature = "media"))]
        let _ = (width, height);
        self
    }

    /// Buat thumbnail cepat (mengubah ukuran data di memory). Memerlukan feature `media`.
    #[allow(unused_mut)]
    pub fn thumbnail(mut self, width: u32, height: u32) -> Self {
        #[cfg(feature = "media")]
        if let Ok(img) = image::load_from_memory(&self.data) {
            let thumb = img.thumbnail(width, height);
            let mut buf = Cursor::new(Vec::new());
            let format = ImageFormat::from_extension(self.extension()).unwrap_or(ImageFormat::Png);
            if thumb.write_to(&mut buf, format).is_ok() {
                self.data = buf.into_inner();
            }
        }
        #[cfg(not(feature = "media"))]
        let _ = (width, height);
        self
    }

    /// Ubah gambar ke hitam putih. Memerlukan feature `media`.
    #[allow(unused_mut)]
    pub fn grayscale(mut self) -> Self {
        #[cfg(feature = "media")]
        if let Ok(img) = image::load_from_memory(&self.data) {
            let gray = img.grayscale();
            let mut buf = Cursor::new(Vec::new());
            let format = ImageFormat::from_extension(self.extension()).unwrap_or(ImageFormat::Png);
            if gray.write_to(&mut buf, format).is_ok() {
                self.data = buf.into_inner();
            }
        }
        self
    }
}

/// PakemMultipart — Extractor ramah Laravel untuk menangani multipart/form-data.
#[cfg(feature = "multipart")]
pub struct PakemMultipart {
    pub fields: HashMap<String, String>,
    pub files: HashMap<String, Vec<UploadedFile>>,
}

#[cfg(feature = "multipart")]
impl<S> FromRequest<S> for PakemMultipart
where
    S: Send + Sync,
    AppState: axum::extract::FromRef<S>,
{
    type Rejection = crate::core::error::AppError;

    async fn from_request(req: Request<Body>, state: &S) -> Result<Self, Self::Rejection> {
        let mut multipart = Multipart::from_request(req, state).await.map_err(|_| {
            crate::core::error::AppError::BadRequest("Format multipart tidak valid".into())
        })?;

        let mut fields = HashMap::new();
        let mut files: HashMap<String, Vec<UploadedFile>> = HashMap::new();

        while let Some(field) = multipart.next_field().await.map_err(|e| {
            crate::core::error::AppError::BadRequest(format!("Gagal membaca field: {}", e))
        })? {
            let name = field.name().unwrap_or_default().to_string();
            let file_name = field.file_name().map(|s| s.to_string());
            let content_type = field
                .content_type()
                .map(|s| s.to_string())
                .unwrap_or_default();

            if let Some(orig_name) = file_name {
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| {
                        crate::core::error::AppError::BadRequest(format!(
                            "Gagal membaca data file: {}",
                            e
                        ))
                    })?
                    .to_vec();

                if !data.is_empty() {
                    let uploaded = UploadedFile {
                        name: name.clone(),
                        original_name: orig_name,
                        content_type,
                        data,
                    };
                    files.entry(name).or_default().push(uploaded);
                }
            } else {
                let value = field.text().await.map_err(|e| {
                    crate::core::error::AppError::BadRequest(format!(
                        "Gagal membaca text field: {}",
                        e
                    ))
                })?;
                fields.insert(name, value);
            }
        }

        Ok(Self { fields, files })
    }
}

#[cfg(feature = "multipart")]
impl PakemMultipart {
    /// Ambil satu file berdasarkan nama field.
    pub fn file(&self, name: &str) -> Option<&UploadedFile> {
        self.files.get(name).and_then(|v| v.first())
    }

    /// Ambil banyak file (array) berdasarkan nama field.
    pub fn files(&self, name: &str) -> Vec<&UploadedFile> {
        self.files
            .get(name)
            .map(|v| v.iter().collect())
            .unwrap_or_default()
    }

    /// Ambil nilai text field.
    pub fn input(&self, name: &str) -> Option<&String> {
        self.fields.get(name)
    }

    /// Ambil nilai text field yang sudah di-trim (atau string kosong jika tidak ada).
    pub fn str(&self, name: &str) -> String {
        self.fields
            .get(name)
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    }

    /// Ambil nilai text field yang sudah di-trim, atau gunakan `default` jika kosong/tidak ada.
    pub fn str_or(&self, name: &str, default: &str) -> String {
        self.fields
            .get(name)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default.to_string())
    }

    /// Ambil nilai integer (`i64`) dari field, atau gunakan `default` jika kosong/tidak valid.
    pub fn i64_or(&self, name: &str, default: i64) -> i64 {
        self.fields
            .get(name)
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(default)
    }

    /// Cek checkbox / boolean field (`"1"`, `"true"`, `"on"`, `"yes"`).
    pub fn bool(&self, name: &str) -> bool {
        self.fields
            .get(name)
            .map(|v| matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "on" | "yes"))
            .unwrap_or(false)
    }

    /// Konversi checkbox / boolean field menjadi flag integer (`1` atau `0`) untuk database.
    pub fn flag(&self, name: &str) -> i64 {
        if self.bool(name) { 1 } else { 0 }
    }

    /// Cek apakah field file ada.
    pub fn has_file(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }

    /// Validasi dan simpan gambar upload dalam 1 baris:
    /// cek format gambar, cek ukuran maksimum (`max_mb`), opsional buat thumbnail,
    /// simpan ke `directory`, dan kembalikan URL publik (`/storage/<path>`).
    /// Menerima `req.storage()`, `req`, maupun `&req`.
    pub async fn store_image<S: IntoStorage>(
        &self,
        target: S,
        field: &str,
        directory: &str,
        max_mb: usize,
        thumbnail: Option<(u32, u32)>,
    ) -> Result<Option<String>, String> {
        let Some(file) = self.file(field) else {
            return Ok(None);
        };
        if !file.is_image() {
            return Err("File harus berupa gambar (PNG, JPG, WEBP, GIF).".to_string());
        }
        if file.size() > max_mb * 1024 * 1024 {
            return Err(format!("Ukuran gambar maksimal {} MB.", max_mb));
        }
        let processed = if let Some((w, h)) = thumbnail {
            file.clone().thumbnail(w, h)
        } else {
            file.clone()
        };
        let stored_path = processed.store(target.as_storage(), directory).await?;
        Ok(Some(format!("/storage/{}", stored_path)))
    }
}
