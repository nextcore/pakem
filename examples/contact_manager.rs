//! Contoh Aplikasi Lengkap: KontakManajer (ContactManager) dengan Pakem Framework.
//!
//! Menampilkan:
//! - Basic Auth (Login, Register, Logout, Session, Password Hashing, `Router::auth()`)
//! - Semua jenis form input HTML (text, email, tel, select, radio, date, checkbox,
//!   range, color, textarea, dan upload gambar/avatar via `PakemMultipart`)
//! - CRUD lengkap berbasis `PakemModel` + SQLite (`target/contact_manager_demo/`)
//! - Desain UI modern dengan Native Blade (`View::make(...).render(req).await`)
//!
//! Jalankan:
//!   cargo run --example contact_manager
//! Lalu buka browser ke: http://127.0.0.1:8080

use axum::response::{IntoResponse, Response};
use pakem::core::auth::{Auth, AuthUser};
use pakem::core::router::Router;
use pakem::core::upload::PakemMultipart;
use pakem::core::validation::ValidatedForm;
use pakem::database::connection::DatabasePool;
use pakem::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use validator::Validate;

// ─── 1. Models ───────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]
#[pakem(table = "users", naming = "snake_plural")]
pub struct ContactUser {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub password: String,
    pub role: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]
#[pakem(table = "contacts", naming = "snake_plural")]
pub struct Contact {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub company: String,
    pub category: String,
    pub gender: String,
    pub birthday: String,
    pub is_favorite: i64,
    pub priority: i64,
    pub badge_color: String,
    pub tags: String,
    pub notes: String,
    pub avatar: String,
    pub created_at: Option<String>,
}

// ─── 2. Form Validation Requests ─────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, Validate)]
pub struct LoginRequest {
    #[validate(email(message = "Format email tidak valid"))]
    pub email: String,
    #[validate(length(min = 6, message = "Password minimal 6 karakter"))]
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize, Validate)]
pub struct RegisterRequest {
    #[validate(length(min = 2, message = "Nama minimal 2 karakter"))]
    pub name: String,
    #[validate(email(message = "Format email tidak valid"))]
    pub email: String,
    #[validate(length(min = 6, message = "Password minimal 6 karakter"))]
    pub password: String,
    pub password_confirmation: String,
}

// ─── 3. Auth Controller ──────────────────────────────────────────────────────

pub struct AuthController;

impl AuthController {
    pub async fn show_login(req: Request) -> Response {
        if let Some(res) = req.redirect_if_authenticated("/contacts").await {
            return res;
        }
        req.view("auth.login")
            .with("title", "Masuk — KontakManajer")
            .render()
            .await
            .into_response()
    }

    pub async fn login(req: Request, form: ValidatedForm<LoginRequest>) -> Response {
        let f = &form.0;
        let found = ContactUser::native(req.db())
            .where_col(ContactUser::EMAIL.eq(f.email.trim().to_lowercase()))
            .first()
            .await;

        if let Ok(Some(user)) = found {
            if Auth::verify(&f.password, &user.password) {
                let auth_user = AuthUser::with_name(
                    user.id,
                    user.name.clone(),
                    user.email.clone(),
                    user.role.clone(),
                    vec![],
                    24,
                );
                let _ = Auth::login(&req.session, auth_user).await;
                return req
                    .redirect("/contacts")
                    .with_success("Selamat datang kembali di KontakManajer!")
                    .go()
                    .await
                    .into_response();
            }
        }

        req.redirect("/login")
            .with_error("Email atau password salah.")
            .go()
            .await
            .into_response()
    }

    pub async fn show_register(req: Request) -> Response {
        if let Some(res) = req.redirect_if_authenticated("/contacts").await {
            return res;
        }
        req.view("auth.register")
            .with("title", "Daftar Akun — KontakManajer")
            .render()
            .await
            .into_response()
    }

    pub async fn register(req: Request, form: ValidatedForm<RegisterRequest>) -> Response {
        let f = &form.0;
        if f.password != f.password_confirmation {
            return req
                .redirect("/register")
                .with_error("Konfirmasi password tidak cocok.")
                .go()
                .await
                .into_response();
        }

        let email = f.email.trim().to_lowercase();
        let existing = ContactUser::native(req.db())
            .where_col(ContactUser::EMAIL.eq(email.clone()))
            .first()
            .await;

        if let Ok(Some(_)) = existing {
            return req
                .redirect("/register")
                .with_error("Email sudah terdaftar.")
                .go()
                .await
                .into_response();
        }

        let new_user = ContactUser {
            id: 0,
            name: f.name.trim().to_string(),
            email,
            password: Auth::make_hash(&f.password),
            role: "user".to_string(),
        };

        if new_user.save(req.db()).await.is_ok() {
            return req
                .redirect("/login")
                .with_success("Akun berhasil dibuat! Silakan masuk.")
                .go()
                .await
                .into_response();
        }

        req.redirect("/register")
            .with_error("Gagal membuat akun.")
            .go()
            .await
            .into_response()
    }

    pub async fn logout(req: Request) -> Response {
        Auth::logout(&req.session).await;
        req.redirect("/login")
            .with_info("Anda telah keluar dari sesi.")
            .go()
            .await
            .into_response()
    }
}

// ─── 4. Contact Controller ───────────────────────────────────────────────────

pub struct ContactController;

impl ContactController {
    pub async fn index(req: Request) -> impl IntoResponse {
        let Some(uid) = req.user_id() else {
            return req.redirect("/login").go().await.into_response();
        };

        let search = req.query_val("q").unwrap_or_default().trim().to_string();
        let category = req
            .query_val("category")
            .unwrap_or_default()
            .trim()
            .to_string();
        let only_fav = req.query_val("favorite").as_deref() == Some("1");

        let all_contacts = Contact::native(req.db())
            .where_col(Contact::USER_ID.eq(uid))
            .order_col(Contact::IS_FAVORITE.desc())
            .order_col(Contact::ID.desc())
            .get()
            .await
            .unwrap_or_default();

        let total_count = all_contacts.len();
        let favorite_count = all_contacts.iter().filter(|c| c.is_favorite == 1).count();
        let work_count = all_contacts
            .iter()
            .filter(|c| c.category == "Kerja" || c.category == "Klien")
            .count();

        let search_lower = search.to_lowercase();
        let contacts: Vec<Contact> = all_contacts
            .into_iter()
            .filter(|c| {
                let match_search = search_lower.is_empty()
                    || c.name.to_lowercase().contains(&search_lower)
                    || c.email.to_lowercase().contains(&search_lower)
                    || c.phone.to_lowercase().contains(&search_lower)
                    || c.company.to_lowercase().contains(&search_lower)
                    || c.tags.to_lowercase().contains(&search_lower);

                let match_cat = category.is_empty() || category == "Semua" || c.category == category;
                let match_fav = !only_fav || c.is_favorite == 1;
                match_search && match_cat && match_fav
            })
            .collect();

        req.view("contacts.index")
            .with("title", "Daftar Kontak — KontakManajer")
            .with("contacts", contacts)
            .with("total_count", total_count)
            .with("favorite_count", favorite_count)
            .with("work_count", work_count)
            .with("search", search)
            .with("category", category)
            .with("only_fav", only_fav)
            .render()
            .await
            .into_response()
    }

    pub async fn create(req: Request) -> impl IntoResponse {
        let contact = Contact {
            category: "Kerja".to_string(),
            gender: "Laki-laki".to_string(),
            priority: 3,
            badge_color: "#4f46e5".to_string(),
            ..Default::default()
        };

        req.view("contacts.form")
            .with("title", "Tambah Kontak Baru — KontakManajer")
            .with("is_edit", false)
            .with("form_action", "/contacts")
            .with("avatar_preview", "https://ui-avatars.com/api/?name=Kontak&background=4f46e5&color=fff")
            .with("contact", contact)
            .render()
            .await
    }

    pub async fn store(req: Request, form: PakemMultipart) -> Response {
        let Some(uid) = req.user_id() else {
            return req.redirect("/login").go().await.into_response();
        };

        let name = form.str("name");
        let email = form.str("email");
        if name.is_empty() || email.is_empty() {
            return req
                .redirect("/contacts/create")
                .with_error("Nama dan Email wajib diisi.")
                .go()
                .await
                .into_response();
        }

        let avatar = match form.store_image(&req, "avatar", "avatars", 2, Some((300, 300))).await {
            Ok(url) => url.unwrap_or_default(),
            Err(msg) => {
                return req.redirect("/contacts/create").with_error(&msg).go().await.into_response();
            }
        };

        let contact = Contact {
            user_id: uid,
            name,
            email,
            phone: form.str_or("phone", "-"),
            company: form.str_or("company", "-"),
            category: form.str_or("category", "Lainnya"),
            gender: form.str_or("gender", "Lainnya"),
            birthday: form.str("birthday"),
            is_favorite: form.flag("is_favorite"),
            priority: form.i64_or("priority", 3).clamp(1, 5),
            badge_color: form.str_or("badge_color", "#4f46e5"),
            tags: form.str("tags"),
            notes: form.str("notes"),
            avatar,
            ..Default::default()
        };

        if contact.save(req.db()).await.is_ok() {
            return req
                .redirect("/contacts")
                .with_success("Kontak baru berhasil disimpan!")
                .go()
                .await
                .into_response();
        }

        req.redirect("/contacts/create")
            .with_error("Gagal menyimpan kontak.")
            .go()
            .await
            .into_response()
    }

    pub async fn edit(req: Request) -> Response {
        let Some(uid) = req.user_id() else {
            return req.redirect("/login").go().await.into_response();
        };
        let Ok(id) = req.id_or_fail() else {
            return req
                .redirect("/contacts")
                .with_error("ID kontak tidak valid.")
                .go()
                .await
                .into_response();
        };

        let found = Contact::native(req.db())
            .where_col(Contact::ID.eq(id))
            .where_col(Contact::USER_ID.eq(uid))
            .first()
            .await;

        let Ok(Some(contact)) = found else {
            return req
                .redirect("/contacts")
                .with_error("Kontak tidak ditemukan.")
                .go()
                .await
                .into_response();
        };

        let form_action = format!("/contacts/{}", contact.id);
        let avatar_preview = if contact.avatar.is_empty() {
            "https://ui-avatars.com/api/?name=Kontak&background=4f46e5&color=fff".to_string()
        } else {
            contact.avatar.clone()
        };

        req.view("contacts.form")
            .with("title", format!("Edit {} — KontakManajer", contact.name))
            .with("is_edit", true)
            .with("form_action", form_action)
            .with("avatar_preview", avatar_preview)
            .with("contact", contact)
            .render()
            .await
            .into_response()
    }

    pub async fn update(req: Request, form: PakemMultipart) -> Response {
        let Some(uid) = req.user_id() else {
            return req.redirect("/login").go().await.into_response();
        };
        let Ok(id) = req.id_or_fail() else {
            return req
                .redirect("/contacts")
                .with_error("ID kontak tidak valid.")
                .go()
                .await
                .into_response();
        };

        let Ok(Some(existing)) = Contact::native(req.db())
            .where_col(Contact::ID.eq(id))
            .where_col(Contact::USER_ID.eq(uid))
            .first()
            .await
        else {
            return req
                .redirect("/contacts")
                .with_error("Kontak tidak ditemukan.")
                .go()
                .await
                .into_response();
        };

        let avatar_url = match form.store_image(&req, "avatar", "avatars", 2, Some((300, 300))).await {
            Ok(Some(new_url)) => new_url,
            Ok(None) => existing.avatar.clone(),
            Err(msg) => {
                return req.redirect(&format!("/contacts/{}/edit", id)).with_error(&msg).go().await.into_response();
            }
        };

        let res = pakem::sqlx::query(
            "UPDATE contacts SET
                name = ?, email = ?, phone = ?, company = ?, category = ?,
                gender = ?, birthday = ?, is_favorite = ?, priority = ?,
                badge_color = ?, tags = ?, notes = ?, avatar = ?
             WHERE id = ? AND user_id = ?",
        )
        .bind(form.str_or("name", &existing.name))
        .bind(form.str_or("email", &existing.email))
        .bind(form.str_or("phone", "-"))
        .bind(form.str_or("company", "-"))
        .bind(form.str_or("category", &existing.category))
        .bind(form.str_or("gender", &existing.gender))
        .bind(form.str("birthday"))
        .bind(form.flag("is_favorite"))
        .bind(form.i64_or("priority", existing.priority).clamp(1, 5))
        .bind(form.str_or("badge_color", &existing.badge_color))
        .bind(form.str("tags"))
        .bind(form.str("notes"))
        .bind(avatar_url)
        .bind(id)
        .bind(uid)
        .execute(&req.db().pool)
        .await;

        if res.is_ok() {
            return req
                .redirect("/contacts")
                .with_success("Perubahan kontak berhasil disimpan!")
                .go()
                .await
                .into_response();
        }

        req.redirect(&format!("/contacts/{}/edit", id))
            .with_error("Gagal memperbarui kontak.")
            .go()
            .await
            .into_response()
    }

    pub async fn destroy(req: Request) -> Response {
        let Some(uid) = req.user_id() else {
            return req.redirect("/login").go().await.into_response();
        };
        let Ok(id) = req.id_or_fail() else {
            return req.redirect("/contacts").go().await.into_response();
        };

        let _ = pakem::sqlx::query("DELETE FROM contacts WHERE id = ? AND user_id = ?")
            .bind(id)
            .bind(uid)
            .execute(&req.db().pool)
            .await;

        req.redirect("/contacts")
            .with_info("Kontak telah dihapus.")
            .go()
            .await
            .into_response()
    }
}

// ─── 5. Bootstrap Demo Workspace & Database ──────────────────────────────────

async fn prepare_demo_workspace() -> Result<(), Box<dyn std::error::Error>> {
    let demo_dir = PathBuf::from("target/contact_manager_demo");
    std::fs::create_dir_all(demo_dir.join("resources/views/layouts"))?;
    std::fs::create_dir_all(demo_dir.join("resources/views/auth"))?;
    std::fs::create_dir_all(demo_dir.join("resources/views/contacts"))?;
    std::fs::create_dir_all(demo_dir.join("storage/app/public/avatars"))?;
    std::fs::create_dir_all(demo_dir.join("storage/logs"))?;

    std::env::set_current_dir(&demo_dir)?;

    if !std::path::Path::new(".env").exists() {
        std::fs::write(
            ".env",
            "APP_NAME=KontakManajer\nAPP_ENV=development\nAPP_KEY=pakem-contact-manager-demo-key-32bytes\nJWT_SECRET=pakem-contact-manager-jwt-secret-key!\nDB_CONNECTION=sqlite\nDB_DATABASE=contact_manager.sqlite\n",
        )?;
    }
    dotenvy::dotenv().ok();

    // Tulis template Blade profesional ke resources/views/
    std::fs::write("resources/views/layouts/app.blade.rs", LAYOUT_BLADE)?;
    std::fs::write("resources/views/auth/login.blade.rs", LOGIN_BLADE)?;
    std::fs::write("resources/views/auth/register.blade.rs", REGISTER_BLADE)?;
    std::fs::write("resources/views/contacts/index.blade.rs", INDEX_BLADE)?;
    std::fs::write("resources/views/contacts/form.blade.rs", FORM_BLADE)?;

    // Inisialisasi SQLite & seed user demo
    let pool = DatabasePool::connect("sqlite://contact_manager.sqlite?mode=rwc").await?;
    pakem::sqlx::query(
        "CREATE TABLE IF NOT EXISTS users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            email TEXT NOT NULL UNIQUE,
            password TEXT NOT NULL,
            role TEXT NOT NULL DEFAULT 'user',
            created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
            deleted_at TEXT NULL
        )",
    )
    .execute(&pool.pool)
    .await?;

    pakem::sqlx::query(
        "CREATE TABLE IF NOT EXISTS contacts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL,
            name TEXT NOT NULL,
            email TEXT NOT NULL,
            phone TEXT NOT NULL DEFAULT '-',
            company TEXT NOT NULL DEFAULT '-',
            category TEXT NOT NULL DEFAULT 'Kerja',
            gender TEXT NOT NULL DEFAULT 'Lainnya',
            birthday TEXT NOT NULL DEFAULT '',
            is_favorite INTEGER NOT NULL DEFAULT 0,
            priority INTEGER NOT NULL DEFAULT 3,
            badge_color TEXT NOT NULL DEFAULT '#4f46e5',
            tags TEXT NOT NULL DEFAULT '',
            notes TEXT NOT NULL DEFAULT '',
            avatar TEXT NOT NULL DEFAULT '',
            created_at TEXT DEFAULT CURRENT_TIMESTAMP
        )",
    )
    .execute(&pool.pool)
    .await?;

    let demo_exists = ContactUser::native(&pool)
        .where_col(ContactUser::EMAIL.eq("demo@pakem.my.id"))
        .first()
        .await?;

    if demo_exists.is_none() {
        let uid = ContactUser {
            id: 0,
            name: "Batik Pekalongan".to_string(),
            email: "demo@pakem.my.id".to_string(),
            password: Auth::make_hash("password123"),
            role: "user".to_string(),
        }
        .save(&pool)
        .await?;

        let sample = Contact {
            id: 0,
            user_id: uid,
            name: "Raka Pradipta".to_string(),
            email: "raka@pakem.my.id".to_string(),
            phone: "+62 812-3456-7890".to_string(),
            company: "Studio Canting Digital".to_string(),
            category: "Kerja".to_string(),
            gender: "Laki-laki".to_string(),
            birthday: "1996-08-17".to_string(),
            is_favorite: 1,
            priority: 5,
            badge_color: "#4f46e5".to_string(),
            tags: "rust, architect, pekalongan".to_string(),
            notes: "Lead maintainer Pakem Framework & Pakem ORM.".to_string(),
            avatar: String::new(),
            created_at: None,
        };
        let _ = sample.save(&pool).await;
    }

    Ok(())
}

// ─── 6. Main Server ──────────────────────────────────────────────────────────

#[tokio::main]
async fn main() {
    if let Err(e) = prepare_demo_workspace().await {
        eprintln!("Gagal menyiapkan workspace demo KontakManajer: {}", e);
        std::process::exit(1);
    }

    let _log_guard = pakem::core::logging::init();

    // Route publik (Auth)
    let public_routes = Router::new()
        .get("/", |req: Request| async move {
            if req.is_authenticated() {
                req.redirect("/contacts").go().await
            } else {
                req.redirect("/login").go().await
            }
        })
        .get("/login", AuthController::show_login)
        .post("/login", AuthController::login)
        .get("/register", AuthController::show_register)
        .post("/register", AuthController::register);

    // Route terproteksi (Wajib Login via .auth())
    let protected_routes = Router::new()
        .post("/logout", AuthController::logout)
        .get("/contacts", ContactController::index)
        .get("/contacts/create", ContactController::create)
        .post("/contacts", ContactController::store)
        .get("/contacts/{id}/edit", ContactController::edit)
        .post("/contacts/{id}", ContactController::update)
        .post("/contacts/{id}/delete", ContactController::destroy)
        .auth();

    let web = Router::new().merge(public_routes).merge(protected_routes);

    println!("✨ KontakManajer (Pakem Framework Example)");
    println!("🚀 Buka browser: http://127.0.0.1:8080");
    println!("🔑 Akun Demo   : demo@pakem.my.id / password123");

    Application::new()
        .with_web(web)
        .serve("127.0.0.1:8080")
        .await;
}

// ─── 7. Embedded Blade Templates ─────────────────────────────────────────────

const LAYOUT_BLADE: &str = r#"<!DOCTYPE html>
<html lang="id">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{{ $title ?? 'KontakManajer — Pakem' }}</title>
    <link rel="preconnect" href="https://fonts.googleapis.com">
    <link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700;800&display=swap" rel="stylesheet">
    <style>
        :root {
            --bg: #f8fafc;
            --surface: #ffffff;
            --border: #e2e8f0;
            --text: #0f172a;
            --muted: #64748b;
            --primary: #4f46e5;
            --primary-hover: #4338ca;
            --danger: #dc2626;
            --success: #059669;
        }
        * { box-sizing: border-box; }
        body {
            margin: 0;
            font-family: 'Inter', system-ui, -apple-system, sans-serif;
            background: var(--bg);
            color: var(--text);
            line-height: 1.5;
        }
        .navbar {
            background: rgba(255, 255, 255, 0.9);
            backdrop-filter: blur(12px);
            border-bottom: 1px solid var(--border);
            position: sticky;
            top: 0;
            z-index: 20;
        }
        .nav-inner {
            max-width: 1120px;
            margin: 0 auto;
            padding: 14px 20px;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 16px;
        }
        .brand {
            display: flex;
            align-items: center;
            gap: 10px;
            text-decoration: none;
            color: var(--text);
            font-weight: 800;
            font-size: 1.1rem;
            letter-spacing: -0.02em;
        }
        .brand-badge {
            width: 34px;
            height: 34px;
            border-radius: 10px;
            background: linear-gradient(135deg, #4f46e5, #7c3aed);
            color: #fff;
            display: grid;
            place-items: center;
            font-weight: 800;
            font-size: 0.95rem;
        }
        .container {
            max-width: 1120px;
            margin: 0 auto;
            padding: 28px 20px 64px;
        }
        .card {
            background: var(--surface);
            border: 1px solid var(--border);
            border-radius: 16px;
            box-shadow: 0 1px 3px rgba(15, 23, 42, 0.04);
        }
        .btn {
            display: inline-flex;
            align-items: center;
            justify-content: center;
            gap: 8px;
            padding: 10px 16px;
            border-radius: 10px;
            font-weight: 600;
            font-size: 0.875rem;
            border: 1px solid transparent;
            cursor: pointer;
            text-decoration: none;
            transition: all 0.15s ease;
        }
        .btn-primary { background: var(--primary); color: #fff; }
        .btn-primary:hover { background: var(--primary-hover); }
        .btn-outline { background: #fff; border-color: var(--border); color: var(--text); }
        .btn-outline:hover { background: #f1f5f9; }
        .btn-danger { background: #fef2f2; color: var(--danger); border-color: #fecaca; }
        .btn-danger:hover { background: #fee2e2; }
        .alert {
            padding: 12px 16px;
            border-radius: 12px;
            margin-bottom: 20px;
            font-size: 0.9rem;
            font-weight: 500;
        }
        .alert-success { background: #ecfdf5; border: 1px solid #a7f3d0; color: #065f46; }
        .alert-error { background: #fef2f2; border: 1px solid #fecaca; color: #991b1b; }
        .alert-info { background: #eff6ff; border: 1px solid #bfdbfe; color: #1e40af; }
        .input, .select, .textarea {
            width: 100%;
            padding: 10px 12px;
            border: 1px solid var(--border);
            border-radius: 10px;
            font: inherit;
            font-size: 0.92rem;
            background: #fff;
            color: var(--text);
            transition: border-color 0.15s ease, box-shadow 0.15s ease;
        }
        .input:focus, .select:focus, .textarea:focus {
            outline: none;
            border-color: var(--primary);
            box-shadow: 0 0 0 3px rgba(79, 70, 229, 0.12);
        }
        .label {
            display: block;
            font-size: 0.84rem;
            font-weight: 600;
            margin-bottom: 6px;
            color: #334155;
        }
    </style>
</head>
<body>
    <header class="navbar">
        <div class="nav-inner">
            <a href="/contacts" class="brand">
                <span class="brand-badge">K</span>
                <span>KontakManajer <span style="font-weight:500;color:#64748b;font-size:0.85rem;">by Pakem</span></span>
            </a>
            @auth
            <div style="display:flex;align-items:center;gap:12px;">
                <span style="font-size:0.875rem;color:#475569;">Halo, <strong>{{ $user_name }}</strong></span>
                <a href="/contacts/create" class="btn btn-primary">+ Tambah Kontak</a>
                <form method="POST" action="/logout" style="margin:0;">
                    @csrf
                    <button type="submit" class="btn btn-outline">Keluar</button>
                </form>
            </div>
            @endauth
        </div>
    </header>

    <main class="container">
        @if($flash_success)
            <div class="alert alert-success">{{ $flash_success }}</div>
        @endif
        @if($flash_error)
            <div class="alert alert-error">{{ $flash_error }}</div>
        @endif
        @if($flash_info)
            <div class="alert alert-info">{{ $flash_info }}</div>
        @endif

        @yield('content')
    </main>
</body>
</html>
"#;

const LOGIN_BLADE: &str = r#"@extends('layouts.app')

@section('content')
<div style="max-width:420px;margin:40px auto;">
    <div class="card" style="padding:32px;">
        <div style="margin-bottom:24px;">
            <h1 style="margin:0 0 6px;font-size:1.5rem;font-weight:800;">Masuk ke KontakManajer</h1>
            <p style="margin:0;color:var(--muted);font-size:0.9rem;">Kelola jejaring profesional Anda dengan aman.</p>
        </div>

        <div style="background:#f1f5f9;border-radius:10px;padding:12px 14px;margin-bottom:20px;font-size:0.82rem;color:#334155;">
            <strong>Akun Demo:</strong><br>
            Email: <code>demo@pakem.my.id</code> &middot; Password: <code>password123</code>
        </div>

        <form method="POST" action="/login" style="display:grid;gap:16px;">
            @csrf
            <div>
                <label class="label" for="email">Email</label>
                <input class="input" id="email" type="email" name="email" value="demo@pakem.my.id" required placeholder="nama@domain.com">
            </div>
            <div>
                <label class="label" for="password">Password</label>
                <input class="input" id="password" type="password" name="password" value="password123" required placeholder="Minimal 6 karakter">
            </div>
            <button type="submit" class="btn btn-primary" style="width:100%;padding:12px;">Masuk Sekarang</button>
        </form>

        <p style="margin:20px 0 0;text-align:center;font-size:0.875rem;color:var(--muted);">
            Belum punya akun? <a href="/register" style="color:var(--primary);font-weight:600;text-decoration:none;">Daftar gratis</a>
        </p>
    </div>
</div>
@endsection
"#;

const REGISTER_BLADE: &str = r#"@extends('layouts.app')

@section('content')
<div style="max-width:440px;margin:32px auto;">
    <div class="card" style="padding:32px;">
        <div style="margin-bottom:24px;">
            <h1 style="margin:0 0 6px;font-size:1.5rem;font-weight:800;">Buat Akun Baru</h1>
            <p style="margin:0;color:var(--muted);font-size:0.9rem;">Mulai rapikan daftar kontak pribadi & bisnis Anda.</p>
        </div>

        <form method="POST" action="/register" style="display:grid;gap:15px;">
            @csrf
            <div>
                <label class="label" for="name">Nama Lengkap</label>
                <input class="input" id="name" type="text" name="name" required placeholder="Contoh: Siti Rahmawati">
            </div>
            <div>
                <label class="label" for="email">Email</label>
                <input class="input" id="email" type="email" name="email" required placeholder="siti@perusahaan.id">
            </div>
            <div>
                <label class="label" for="password">Password</label>
                <input class="input" id="password" type="password" name="password" required minlength="6" placeholder="Minimal 6 karakter">
            </div>
            <div>
                <label class="label" for="password_confirmation">Konfirmasi Password</label>
                <input class="input" id="password_confirmation" type="password" name="password_confirmation" required minlength="6">
            </div>
            <button type="submit" class="btn btn-primary" style="width:100%;padding:12px;">Daftar Akun</button>
        </form>

        <p style="margin:20px 0 0;text-align:center;font-size:0.875rem;color:var(--muted);">
            Sudah terdaftar? <a href="/login" style="color:var(--primary);font-weight:600;text-decoration:none;">Masuk di sini</a>
        </p>
    </div>
</div>
@endsection
"#;

const INDEX_BLADE: &str = r#"@extends('layouts.app')

@section('content')
<div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(200px,1fr));gap:16px;margin-bottom:24px;">
    <div class="card" style="padding:20px;">
        <div style="font-size:0.82rem;color:var(--muted);font-weight:600;">Total Kontak</div>
        <div style="font-size:1.9rem;font-weight:800;margin-top:4px;">{{ $total_count }}</div>
    </div>
    <div class="card" style="padding:20px;">
        <div style="font-size:0.82rem;color:var(--muted);font-weight:600;">Kontak Favorit</div>
        <div style="font-size:1.9rem;font-weight:800;margin-top:4px;color:#eab308;">{{ $favorite_count }}</div>
    </div>
    <div class="card" style="padding:20px;">
        <div style="font-size:0.82rem;color:var(--muted);font-weight:600;">Jejaring Kerja & Klien</div>
        <div style="font-size:1.9rem;font-weight:800;margin-top:4px;color:var(--primary);">{{ $work_count }}</div>
    </div>
</div>

<div class="card" style="padding:18px;margin-bottom:24px;">
    <form method="GET" action="/contacts" style="display:flex;flex-wrap:wrap;gap:12px;align-items:center;">
        <input class="input" type="text" name="q" value="{{ $search }}" placeholder="Cari nama, email, perusahaan, atau tag..." style="flex:1;min-width:220px;">
        <select class="select" name="category" style="width:170px;">
            <option value="Semua">Semua Kategori</option>
            <option value="Keluarga">Keluarga</option>
            <option value="Kerja">Kerja</option>
            <option value="Teman">Teman</option>
            <option value="Klien">Klien</option>
            <option value="Lainnya">Lainnya</option>
        </select>
        <label style="display:inline-flex;align-items:center;gap:6px;font-size:0.875rem;font-weight:500;cursor:pointer;">
            <input type="checkbox" name="favorite" value="1" @if($only_fav) checked @endif>
            Hanya Favorit
        </label>
        <button type="submit" class="btn btn-primary">Filter</button>
        <a href="/contacts" class="btn btn-outline">Reset</a>
    </form>
</div>

<div style="display:grid;grid-template-columns:repeat(auto-fill,minmax(320px,1fr));gap:18px;">
    @foreach($contacts as $contact)
    <div class="card" style="padding:20px;display:flex;flex-direction:column;justify-content:space-between;gap:16px;border-top:4px solid {{ $contact.badge_color }};">
        <div>
            <div style="display:flex;align-items:center;gap:14px;margin-bottom:14px;">
                @if($contact.avatar != '')
                    <img src="{{ $contact.avatar }}" alt="{{ $contact.name }}" style="width:56px;height:56px;border-radius:14px;object-fit:cover;border:1px solid var(--border);">
                @else
                    <div style="width:56px;height:56px;border-radius:14px;background:{{ $contact.badge_color }};color:#fff;display:grid;place-items:center;font-weight:800;font-size:1.25rem;">
                        {{ $contact.name | uppercase }}
                    </div>
                @endif
                <div style="min-width:0;flex:1;">
                    <div style="display:flex;align-items:center;gap:6px;">
                        <h3 style="margin:0;font-size:1.05rem;font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">{{ $contact.name }}</h3>
                        @if($contact.is_favorite == 1)
                            <span title="Favorit" style="color:#eab308;font-size:1rem;">★</span>
                        @endif
                    </div>
                    <div style="font-size:0.82rem;color:var(--muted);">{{ $contact.company }} &middot; {{ $contact.category }}</div>
                </div>
            </div>

            <div style="display:grid;gap:6px;font-size:0.86rem;color:#334155;">
                <div>📧 {{ $contact.email }}</div>
                <div>📱 {{ $contact.phone }}</div>
                @if($contact.birthday != '')
                    <div>🎂 {{ $contact.birthday }} ({{ $contact.gender }})</div>
                @else
                    <div>👤 {{ $contact.gender }}</div>
                @endif
                <div>⭐ Prioritas: <strong>{{ $contact.priority }}/5</strong></div>
            </div>

            @if($contact.tags != '')
                <div style="margin-top:10px;font-size:0.78rem;color:var(--primary);font-weight:600;">
                    🏷️ {{ $contact.tags }}
                </div>
            @endif

            @if($contact.notes != '')
                <p style="margin:10px 0 0;font-size:0.84rem;color:var(--muted);background:#f8fafc;padding:10px;border-radius:8px;">
                    {{ $contact.notes }}
                </p>
            @endif
        </div>

        <div style="display:flex;gap:8px;padding-top:12px;border-top:1px solid var(--border);">
            <a href="/contacts/{{ $contact.id }}/edit" class="btn btn-outline" style="flex:1;">Edit</a>
            <form method="POST" action="/contacts/{{ $contact.id }}/delete" style="margin:0;" onsubmit="return confirm('Hapus kontak ini?');">
                @csrf
                <button type="submit" class="btn btn-danger">Hapus</button>
            </form>
        </div>
    </div>
    @endforeach
</div>
@endsection
"#;

const FORM_BLADE: &str = r#"@extends('layouts.app')

@section('content')
<div style="max-width:780px;margin:0 auto;">
    <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:18px;">
        <div>
            <h1 style="margin:0;font-size:1.5rem;font-weight:800;">
                @if($is_edit) Edit Kontak @else Tambah Kontak Baru @endif
            </h1>
            <p style="margin:4px 0 0;color:var(--muted);font-size:0.9rem;">Lengkapi informasi kontak termasuk foto profil/avatar.</p>
        </div>
        <a href="/contacts" class="btn btn-outline">← Kembali</a>
    </div>

    <div class="card" style="padding:28px;">
        <form method="POST"
              action="{{ $form_action }}"
              enctype="multipart/form-data"
              style="display:grid;gap:20px;">
            @csrf

            <!-- Upload Image + Preview -->
            <div style="display:flex;align-items:center;gap:18px;padding:16px;background:#f8fafc;border:1px dashed #cbd5e1;border-radius:14px;">
                <img id="avatarPreview"
                     src="{{ $avatar_preview }}"
                     alt="Preview Avatar"
                     style="width:72px;height:72px;border-radius:16px;object-fit:cover;border:2px solid #fff;box-shadow:0 2px 6px rgba(0,0,0,0.08);">
                <div style="flex:1;">
                    <label class="label" for="avatar">Foto Profil / Avatar (Image Upload, maks 2MB)</label>
                    <input id="avatar" type="file" name="avatar" accept="image/*" onchange="previewAvatar(event)">
                </div>
            </div>

            <!-- Text & Email -->
            <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:16px;">
                <div>
                    <label class="label" for="name">Nama Lengkap *</label>
                    <input class="input" id="name" type="text" name="name" value="{{ $contact.name }}" required placeholder="Contoh: Raka Pradipta">
                </div>
                <div>
                    <label class="label" for="email">Alamat Email *</label>
                    <input class="input" id="email" type="email" name="email" value="{{ $contact.email }}" required placeholder="raka@pakem.my.id">
                </div>
            </div>

            <!-- Tel & Text -->
            <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:16px;">
                <div>
                    <label class="label" for="phone">Nomor Telepon / WhatsApp</label>
                    <input class="input" id="phone" type="tel" name="phone" value="{{ $contact.phone }}" placeholder="+62 812-3456-7890">
                </div>
                <div>
                    <label class="label" for="company">Perusahaan / Instansi</label>
                    <input class="input" id="company" type="text" name="company" value="{{ $contact.company }}" placeholder="Studio Canting Digital">
                </div>
            </div>

            <!-- Select & Date -->
            <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:16px;">
                <div>
                    <label class="label" for="category">Kategori Kontak (Select)</label>
                    <select class="select" id="category" name="category">
                        <option value="Kerja" @if($contact.category == 'Kerja') selected @endif>Kerja</option>
                        <option value="Klien" @if($contact.category == 'Klien') selected @endif>Klien</option>
                        <option value="Keluarga" @if($contact.category == 'Keluarga') selected @endif>Keluarga</option>
                        <option value="Teman" @if($contact.category == 'Teman') selected @endif>Teman</option>
                        <option value="Lainnya" @if($contact.category == 'Lainnya') selected @endif>Lainnya</option>
                    </select>
                </div>
                <div>
                    <label class="label" for="birthday">Tanggal Lahir (Date)</label>
                    <input class="input" id="birthday" type="date" name="birthday" value="{{ $contact.birthday }}">
                </div>
            </div>

            <!-- Radio & Color & Range -->
            <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:16px;align-items:start;">
                <div>
                    <span class="label">Jenis Kelamin (Radio)</span>
                    <div style="display:flex;gap:14px;padding-top:6px;">
                        <label style="display:flex;align-items:center;gap:6px;font-size:0.9rem;">
                            <input type="radio" name="gender" value="Laki-laki" @if($contact.gender == 'Laki-laki') checked @endif> Laki-laki
                        </label>
                        <label style="display:flex;align-items:center;gap:6px;font-size:0.9rem;">
                            <input type="radio" name="gender" value="Perempuan" @if($contact.gender == 'Perempuan') checked @endif> Perempuan
                        </label>
                        <label style="display:flex;align-items:center;gap:6px;font-size:0.9rem;">
                            <input type="radio" name="gender" value="Lainnya" @if($contact.gender == 'Lainnya') checked @endif> Lainnya
                        </label>
                    </div>
                </div>
                <div>
                    <label class="label" for="priority">Skala Prioritas (Range: <span id="prioVal">{{ $contact.priority }}</span>/5)</label>
                    <input id="priority" type="range" name="priority" min="1" max="5" value="{{ $contact.priority }}"
                           oninput="document.getElementById('prioVal').textContent=this.value" style="width:100%;">
                </div>
                <div>
                    <label class="label" for="badge_color">Warna Aksen Kartu (Color)</label>
                    <input id="badge_color" type="color" name="badge_color" value="{{ $contact.badge_color }}" style="width:100%;height:40px;border:1px solid var(--border);border-radius:8px;padding:2px;">
                </div>
            </div>

            <!-- Tags & Checkbox -->
            <div style="display:grid;grid-template-columns:2fr 1fr;gap:16px;align-items:end;">
                <div>
                    <label class="label" for="tags">Label / Tags (pisahkan koma)</label>
                    <input class="input" id="tags" type="text" name="tags" value="{{ $contact.tags }}" placeholder="rust, partner, pekalongan">
                </div>
                <label style="display:flex;align-items:center;gap:8px;padding:10px 12px;border:1px solid var(--border);border-radius:10px;cursor:pointer;font-size:0.9rem;font-weight:600;">
                    <input type="checkbox" name="is_favorite" value="1" @if($contact.is_favorite == 1) checked @endif>
                    ★ Tandai Favorit
                </label>
            </div>

            <!-- Textarea -->
            <div>
                <label class="label" for="notes">Catatan Tambahan (Textarea)</label>
                <textarea class="textarea" id="notes" name="notes" rows="3" placeholder="Catatan pertemuan, proyek, atau preferensi komunikasi...">{{ $contact.notes }}</textarea>
            </div>

            <div style="display:flex;justify-content:flex-end;gap:10px;padding-top:8px;">
                <a href="/contacts" class="btn btn-outline">Batal</a>
                <button type="submit" class="btn btn-primary">
                    @if($is_edit) Simpan Perubahan @else Simpan Kontak @endif
                </button>
            </div>
        </form>
    </div>
</div>

<script>
function previewAvatar(event) {
    const file = event.target.files[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = function(e) {
        document.getElementById('avatarPreview').src = e.target.result;
    };
    reader.readAsDataURL(file);
}
</script>
@endsection
"#;
