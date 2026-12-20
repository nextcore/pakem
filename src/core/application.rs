// use crate::app::controllers::error_controller::ErrorController;
use crate::core::container::Container;
use crate::core::router::Router;
use crate::core::security::csrf;
use crate::core::session::store::PakemSessionStore;
use crate::core::view::ViewEngine;
use crate::database::{connection::DatabasePool, migration};
use crate::http::middleware::logger;
use crate::http::server::Server;
use axum::{
    extract::State,
    middleware::{from_fn, from_fn_with_state},
    response::{IntoResponse, Response},
    Router as AxumRouter,
};
use axum_csrf::CsrfLayer;
use std::sync::Arc;
use time::Duration;
use tower_http::catch_panic::CatchPanicLayer;
#[cfg(feature = "static-files")]
use tower_http::services::ServeDir;
use tower_sessions::{Expiry, MemoryStore, SessionManagerLayer};
#[cfg(feature = "mysql")]
use tower_sessions_sqlx_store::MySqlStore;
#[cfg(feature = "postgres")]
use tower_sessions_sqlx_store::PostgresStore;
#[cfg(feature = "sqlite")]
use tower_sessions_sqlx_store::SqliteStore;

use axum::extract::FromRef;
use axum_csrf::CsrfConfig;

/// State global yang dibagikan ke semua handler.
#[derive(Clone)]
pub struct AppState {
    pub db: Option<Arc<DatabasePool>>,
    pub view: ViewEngine,

    /// Pesan error database yang akan ditampilkan di halaman whoops.
    pub db_error: Option<String>,
    pub csrf_config: CsrfConfig,
    pub storage: Arc<crate::core::storage::Storage>,
    pub config: crate::core::config::Config,
    pub queue: Arc<crate::core::queue::QueueManager>,
    pub cache: Arc<crate::core::cache::CacheManager>,
    pub mail: Arc<crate::core::mail::Mail>,
    pub registry: Arc<crate::core::queue::JobRegistry>,
    pub events: Arc<crate::core::event::EventDispatcher>,
    pub telescope: Arc<crate::core::telescope::TelescopeManager>,
    pub lang: Arc<crate::core::i18n::LangManager>,
    pub echo: Arc<crate::core::echo::EchoManager>,
    pub socialite: Arc<crate::core::auth::socialite::SocialiteManager>,
    pub sandbox: Arc<crate::core::sandbox::PakemPluginManager>,
}

impl AppState {
    /// Akses cepat untuk mengeksekusi file Indonesian Script (.is) di sandbox
    pub fn script(&self, path: &str) -> crate::core::sandbox::ScriptHandle {
        crate::core::sandbox::ScriptHandle::new(self.sandbox.clone(), path)
    }

    /// Akses cepat ke Database Pool.
    /// Panik jika database tidak terhubung (seharusnya ditangani oleh db_guard).
    pub fn db(&self) -> &DatabasePool {
        self.db
            .as_ref()
            .expect("Database connection is not available")
    }

    /// Akses cepat ke CacheManager (in-memory).
    pub fn cache(&self) -> &crate::core::cache::CacheManager {
        &self.cache
    }
}


impl FromRef<AppState> for CsrfConfig {
    fn from_ref(state: &AppState) -> Self {
        state.csrf_config.clone()
    }
}

type AppMiddlewareFn = Arc<dyn Fn(Router<AppState>) -> Router<AppState> + Send + Sync>;

#[allow(dead_code)]
pub struct Application {
    container: Container,
    web_router: Option<Router<AppState>>,
    api_router: Option<Router<AppState>>,
    global_middlewares: Vec<AppMiddlewareFn>,
    web_middlewares: Vec<AppMiddlewareFn>,
    api_middlewares: Vec<AppMiddlewareFn>,
    extra_routers: Vec<axum::Router<AppState>>,
    minimal_mode: bool,
    verify_views: bool,
    views_dir: Option<std::path::PathBuf>,
}

impl Application {
    pub fn new() -> Self {
        Self {
            container: Container::new(),
            web_router: None,
            api_router: None,
            global_middlewares: Vec::new(),
            web_middlewares: Vec::new(),
            api_middlewares: Vec::new(),
            extra_routers: Vec::new(),
            minimal_mode: false,
            verify_views: false,
            views_dir: None,
        }
    }

    /// Aktifkan verifikasi statis template Blade (`analyze_dir`) saat boot aplikasi.
    pub fn verify_views(mut self) -> Self {
        self.verify_views = true;
        self
    }

    /// Aktifkan atau nonaktifkan verifikasi statis template Blade saat boot.
    pub fn with_verify_views(mut self, enabled: bool) -> Self {
        self.verify_views = enabled;
        self
    }

    /// Tetapkan direktori views kustom dan aktifkan verifikasi statis template saat boot.
    pub fn verify_views_dir(mut self, dir: impl Into<std::path::PathBuf>) -> Self {
        self.verify_views = true;
        self.views_dir = Some(dir.into());
        self
    }

    /// Matikan seluruh middleware bawaan (Session, CSRF, rate limiter, i18n, compression, telescope, logger)
    /// untuk mode API ultra-ringan / benchmark apples-to-apples.
    pub fn without_default_middleware(mut self) -> Self {
        self.minimal_mode = true;
        self
    }

    /// Aktifkan atau nonaktifkan middleware bawaan secara eksplisit (`true` = default batteries-included).
    pub fn with_default_middleware(mut self, enabled: bool) -> Self {
        self.minimal_mode = !enabled;
        self
    }

    pub fn with_web(mut self, router: Router<AppState>) -> Self {
        self.web_router = Some(router);
        self
    }

    pub fn with_api(mut self, router: Router<AppState>) -> Self {
        self.api_router = Some(router);
        self
    }

    /// Tambahkan global middleware ke seluruh request aplikasi (web, api, sub-routes).
    pub fn with_global_middleware<L>(mut self, layer: L) -> Self
    where
        L: tower::Layer<axum::routing::Route> + Clone + Send + Sync + 'static,
        L::Service: tower::Service<axum::extract::Request> + Clone + Send + Sync + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Response:
            axum::response::IntoResponse + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Error:
            Into<std::convert::Infallible> + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Future: Send + 'static,
    {
        self.global_middlewares
            .push(Arc::new(move |r| r.layer(layer.clone())));
        self
    }

    /// Alias untuk `with_global_middleware` agar praktis.
    pub fn with_middleware<L>(self, layer: L) -> Self
    where
        L: tower::Layer<axum::routing::Route> + Clone + Send + Sync + 'static,
        L::Service: tower::Service<axum::extract::Request> + Clone + Send + Sync + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Response:
            axum::response::IntoResponse + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Error:
            Into<std::convert::Infallible> + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Future: Send + 'static,
    {
        self.with_global_middleware(layer)
    }

    /// Pasang router Axum tambahan dari ekstensi modular (misal: pakem-live).
    pub fn with_raw_router(mut self, router: axum::Router<AppState>) -> Self {
        self.extra_routers.push(router);
        self
    }

    /// Pasang controller yang menggunakan `#[controller]` secara eksplisit (`app.mount(PostController)`).
    pub fn mount<C: crate::core::runtime::PakemController>(mut self, _controller: C) -> Self {
        match C::routes().into_axum_router() {
            Ok(router) => self.extra_routers.push(router),
            Err(msg) => panic!("{}", msg),
        }
        self
    }

    /// Kumpulkan dan daftarkan seluruh controller bertanda `#[controller]` secara otomatis via `inventory`.
    /// Menghentikan start dengan pesan error jika ditemukan rute duplikat antar controller.
    pub fn discover(mut self) -> Self {
        match crate::core::runtime::discover_routes() {
            Ok((router, _meta)) => self.extra_routers.push(router),
            Err(msg) => panic!("{}", msg),
        }
        self
    }

    /// Tambahkan middleware khusus untuk pipeline Web (semua route di `with_web`).
    pub fn with_web_middleware<L>(mut self, layer: L) -> Self
    where
        L: tower::Layer<axum::routing::Route> + Clone + Send + Sync + 'static,
        L::Service: tower::Service<axum::extract::Request> + Clone + Send + Sync + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Response:
            axum::response::IntoResponse + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Error:
            Into<std::convert::Infallible> + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Future: Send + 'static,
    {
        self.web_middlewares
            .push(Arc::new(move |r| r.layer(layer.clone())));
        self
    }

    /// Tambahkan middleware khusus untuk pipeline API (semua route di bawah `/api`).
    pub fn with_api_middleware<L>(mut self, layer: L) -> Self
    where
        L: tower::Layer<axum::routing::Route> + Clone + Send + Sync + 'static,
        L::Service: tower::Service<axum::extract::Request> + Clone + Send + Sync + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Response:
            axum::response::IntoResponse + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Error:
            Into<std::convert::Infallible> + 'static,
        <L::Service as tower::Service<axum::extract::Request>>::Future: Send + 'static,
    {
        self.api_middlewares
            .push(Arc::new(move |r| r.layer(layer.clone())));
        self
    }

    pub fn build_router(&self, state: AppState, session_store: PakemSessionStore) -> AxumRouter {
        let kernel = crate::http::kernel::HttpKernel::new();

        let auth_cfg = crate::config::auth();
        let session_layer = SessionManagerLayer::new(session_store)
            .with_secure(auth_cfg.session_secure_cookie)
            .with_expiry(Expiry::OnInactivity(Duration::minutes(
                auth_cfg.session_lifetime_minutes,
            )));

        let csrf_layer = CsrfLayer::new(csrf::config());

        let mut web = self.web_router.clone().unwrap_or_default();
        for mw in &self.web_middlewares {
            web = mw(web);
        }
        web = kernel.middleware_groups(web, "web");

        let mut api = self.api_router.clone().unwrap_or_default();
        for mw in &self.api_middlewares {
            api = mw(api);
        }
        api = kernel.middleware_groups(api, "api");

        let mut router = Router::new().merge(web).nest("/api", api);

        // Terapkan custom Global Middleware yang didaftarkan ke Application
        for mw in &self.global_middlewares {
            router = mw(router);
        }

        // Terapkan Global Middleware dari Kernel
        let router = kernel.global_middleware(router);

        let mut axum_app = router
            .into_axum()
            .route(
                "/up",
                axum::routing::get(crate::http::health::health_check_handler),
            )
            .route(
                "/health",
                axum::routing::get(crate::http::health::health_check_handler),
            );

        #[cfg(feature = "echo")]
        {
            axum_app = axum_app
                .route(
                    "/pakem/echo",
                    axum::routing::get(crate::core::echo::handler::echo_handler),
                )
                .route(
                    "/pakem/echo/auth",
                    axum::routing::post(crate::core::echo::handler::echo_auth_handler),
                );
        }

        #[cfg(feature = "monitor")]
        {
            axum_app = axum_app
                .route(
                    "/_pakem/monitor",
                    axum::routing::get(crate::core::monitor::dashboard::monitor_page_handler),
                )
                .route(
                    "/_pakem/telemetry",
                    axum::routing::get(crate::core::monitor::dashboard::telemetry_handler),
                )
                .route(
                    "/_pakem/waf/mode",
                    axum::routing::post(crate::core::monitor::dashboard::set_waf_mode_handler),
                )
                .route(
                    "/_pakem/waf/block-ip",
                    axum::routing::post(crate::core::monitor::dashboard::block_ip_handler),
                )
                .route(
                    "/_pakem/waf/unblock-ip",
                    axum::routing::post(crate::core::monitor::dashboard::unblock_ip_handler),
                );
        }

        #[cfg(feature = "static-files")]
        {
            axum_app = axum_app
                .nest_service("/js", ServeDir::new("resources/js"))
                .nest_service("/images", ServeDir::new("resources/images"))
                .nest_service("/img", ServeDir::new("public/img"))
                .nest_service("/assets", ServeDir::new("public/assets"))
                .nest_service("/fonts", ServeDir::new("public/fonts"))
                .nest_service("/lib", ServeDir::new("public/lib"))
                .nest_service("/sound", ServeDir::new("public/sound"))
                .nest_service(
                    "/storage",
                    tower_http::services::ServeDir::new("storage/app/public"),
                );

            if std::path::Path::new("public").exists() {
                axum_app = axum_app.fallback_service(ServeDir::new("public"));
            }
        }

        for extra in self.extra_routers.clone() {
            axum_app = axum_app.merge(extra);
        }

        if self.minimal_mode {
            return axum_app.with_state(state.clone());
        }

        #[allow(unused_mut)]
        let mut router = axum_app
            // .fallback(ErrorController::not_found)
            .with_state(state.clone());

        #[cfg(feature = "compression")]
        {
            router = router.layer(tower_http::compression::CompressionLayer::new());
        }

        let router = router
            .layer(from_fn_with_state(
                state.clone(),
                crate::core::rate_limit::rate_limit_middleware,
            ))
            .layer(from_fn_with_state(
                state.clone(),
                crate::core::i18n::localization_middleware,
            ))
            .layer(from_fn_with_state(
                state.clone(),
                crate::core::telescope::telescope_middleware,
            ))
            .layer(from_fn(logger))
            .layer(CatchPanicLayer::custom(crate::support::debug::handle_panic))
            .layer(from_fn_with_state(state.clone(), db_guard))
            .layer(csrf_layer)
            .layer(session_layer);

        #[cfg(feature = "monitor")]
        let router = router.layer(from_fn(crate::core::monitor::dashboard::waf_middleware));

        #[cfg(debug_assertions)]
        let router = router.layer(from_fn(dev_query_telemetry_middleware));

        let cors_cfg = crate::config::cors();
        if cors_cfg.is_active() {
            use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, CorsLayer};
            let mut cors = CorsLayer::new()
                .allow_methods(AllowMethods::mirror_request())
                .allow_headers(AllowHeaders::mirror_request());

            if cors_cfg.allowed_origins.iter().any(|o| o == "*") {
                cors = cors.allow_origin(AllowOrigin::any());
            } else {
                let origins: Vec<axum::http::HeaderValue> = cors_cfg
                    .allowed_origins
                    .iter()
                    .filter_map(|o| axum::http::HeaderValue::from_str(o).ok())
                    .collect();
                cors = cors.allow_origin(AllowOrigin::list(origins));
            }
            if cors_cfg.allow_credentials {
                cors = cors.allow_credentials(true);
            }
            router.layer(cors)
        } else {
            router
        }
    }

    async fn prepare_router(self) -> AxumRouter {
        // ── 0. Optional Static View Analysis Guard ─────────────────────────
        #[cfg(feature = "blade")]
        if self.verify_views {
            let views_root = self
                .views_dir
                .clone()
                .unwrap_or_else(|| std::path::PathBuf::from("resources/views"));
            let analysis = tokio::task::spawn_blocking(move || pakem_blade::analyze_dir(&views_root))
                .await
                .expect("Blade static analyzer task panicked");

            for diag in &analysis.diagnostics.items {
                if diag.severity == pakem_blade::Severity::Warning {
                    tracing::warn!("{}", diag.format_with_table(&analysis.table));
                }
            }
            if analysis.diagnostics.has_errors() {
                let report = analysis.diagnostics.format_all(&analysis.table);
                tracing::error!("Blade view verification failed:\n{}", report);
                panic!("Pakem Blade view verification failed:\n{}", report);
            }
        }

        // ── 1. Inisialisasi Config & View Engine ───────────────────────────
        let _ = crate::config::init();
        let config = Arc::new(crate::core::config::ConfigManager::new());
        let lang = Arc::new(crate::core::i18n::LangManager::new(
            config.get_or("APP_LOCALE", "en"),
        ));
        let view = ViewEngine::new(Some(lang.clone()));
        let cache = Arc::new(crate::core::cache::CacheManager::from_env());
        crate::core::cache::CacheManager::set_global(cache.clone());
        let events = Arc::new(crate::core::event::EventDispatcher::new());
        // crate::app::providers::event_service_provider::register_events(&events);
        let telescope = Arc::new(crate::core::telescope::TelescopeManager::new());
        
        let broadcast_driver = std::env::var("BROADCAST_DRIVER").unwrap_or_else(|_| "log".to_string());
        let echo = if broadcast_driver == "redis" {
            #[cfg(feature = "redis")]
            {
                let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".to_string());
                match crate::core::echo::EchoManager::with_redis(&redis_url) {
                    Ok(em) => {
                        let echo_arc = Arc::new(em);
                        echo_arc.start_redis_subscriber(&redis_url);
                        echo_arc
                    }
                    Err(e) => {
                        eprintln!("⚠️  [Pakem Echo] Redis gagal: {}. Fallback ke in-memory.", e);
                        Arc::new(crate::core::echo::EchoManager::new())
                    }
                }
            }
            #[cfg(not(feature = "redis"))]
            {
                eprintln!("⚠️  [Pakem Echo] Feature 'redis' belum aktif. Fallback ke in-memory.");
                Arc::new(crate::core::echo::EchoManager::new())
            }
        } else {
            Arc::new(crate::core::echo::EchoManager::new())
        };

        #[allow(unused_mut)]
        let mut socialite = crate::core::auth::socialite::SocialiteManager::new();
        #[cfg(feature = "socialite")]
        if let (Some(id), Some(secret), Some(url)) = (
            config.get("GOOGLE_CLIENT_ID"),
            config.get("GOOGLE_CLIENT_SECRET"),
            config.get("GOOGLE_REDIRECT_URL"),
        ) {
            socialite.register(Arc::new(crate::core::auth::socialite::GoogleProvider::new(
                id, secret, url,
            )));
        }
        let socialite = Arc::new(socialite);

        // ── 2. Inisialisasi Job Registry ──────────────────────────────────
        let registry = crate::core::queue::JobRegistry::new();
        // Daftarkan job global di sini jika ada
        let registry = Arc::new(registry);

        // ── 3. Coba connect ke database ───────────────────────────────────
        let db_url = config.get_db_url();

        let (db_pool, db_error) = match DatabasePool::connect(&db_url).await {
            Ok(pool) => {
                // ── 3a. Koneksi sukses → jalankan migrasi ─────────────────
                println!("🔄 Running migrations...");
                match migration::run_migrations(&pool.pool, pool.kind).await {
                    Ok(_) => println!("✅ Migrations done."),
                    Err(e) => {
                        eprintln!("⚠️  Migration gagal: {}. Server tetap lanjut...", e);
                    }
                }

                let pool_arc = Arc::new(pool);
                (Some(pool_arc), None)
            }
            Err(e) => {
                // ── 3b. Koneksi gagal → server tetap lanjut, catat error ──
                let msg = format!("{}", e);
                eprintln!();
                eprintln!("╔══════════════════════════════════════════════════════╗");
                eprintln!("║  ⚠️  DATABASE TIDAK TERSEDIA                         ║");
                eprintln!("╠══════════════════════════════════════════════════════╣");
                let truncated = if msg.len() > 52 {
                    format!("{}...", &msg[..49])
                } else {
                    msg.clone()
                };
                eprintln!("║  {:<52}  ║", truncated);
                eprintln!("╠══════════════════════════════════════════════════════╣");
                eprintln!("║  Server tetap berjalan — buka browser untuk detail.  ║");
                eprintln!("╚══════════════════════════════════════════════════════╝");
                eprintln!();
                (None, Some(msg))
            }
        };

        // ── 4. Bangun Queue Manager ─────────────────────────────────────────
        let queue_connection = std::env::var("QUEUE_CONNECTION")
            .or_else(|_| std::env::var("QUEUE_DRIVER"))
            .unwrap_or_else(|_| "database".to_string());

        let queue_manager = if queue_connection == "redis" {
            #[cfg(feature = "redis")]
            {
                let redis_url = std::env::var("REDIS_URL")
                    .unwrap_or_else(|_| "redis://127.0.0.1:6379".to_string());
                match crate::core::queue::QueueManager::new_with_redis(&redis_url) {
                    Ok(qm) => Arc::new(qm),
                    Err(e) => {
                        eprintln!("⚠️  [Pakem Queue] Koneksi Redis gagal: {}. Fallback ke Database.", e);
                        match db_pool.as_ref() {
                            Some(pool) => Arc::new(crate::core::queue::QueueManager::new_with_pool(pool.clone())),
                            None => Arc::new(crate::core::queue::QueueManager::noop()),
                        }
                    }
                }
            }
            #[cfg(not(feature = "redis"))]
            {
                eprintln!("⚠️  [Pakem Queue] Feature 'redis' belum aktif. Fallback ke Database.");
                match db_pool.as_ref() {
                    Some(pool) => Arc::new(crate::core::queue::QueueManager::new_with_pool(pool.clone())),
                    None => Arc::new(crate::core::queue::QueueManager::noop()),
                }
            }
        } else {
            match db_pool.as_ref() {
                Some(pool) => Arc::new(crate::core::queue::QueueManager::new_with_pool(pool.clone())),
                None => Arc::new(crate::core::queue::QueueManager::noop()),
            }
        };

        let worker = crate::core::queue::QueueWorker::new(registry.clone());

        // ── 4. Bangun Storage Manager ──────────────────────────────────────
        let default_disk = crate::config::filesystem().disk.as_str();
        let mut storage_manager = crate::core::storage::Storage::new(default_disk);

        // Disk Lokal ("local" dan alias "public")
        let local_driver = Arc::new(crate::core::storage::LocalStorage::new(
            "storage/app/public",
            "/storage",
        ));
        storage_manager.add_disk("local", local_driver.clone());
        storage_manager.add_disk("public", local_driver);

        // Disk S3 (AWS S3, Cloudflare R2, MinIO)
        #[cfg(feature = "http-client")]
        if let Some(s3_config) = crate::core::storage::S3Config::from_env() {
            storage_manager.add_disk(
                "s3",
                Arc::new(crate::core::storage::S3Storage::new(s3_config)),
            );
        }

        let storage_manager = Arc::new(storage_manager);
        crate::core::storage::Storage::set_global(storage_manager.clone());

        // ── 5. Bangun Mailer ──────────────────────────────────────────────
        let mail_driver_str = std::env::var("MAIL_DRIVER").unwrap_or_else(|_| "log".to_string());
        let mail_driver: Arc<dyn crate::core::mail::MailDriver> = if mail_driver_str == "smtp" {
            Arc::new(crate::core::mail::SmtpDriver)
        } else {
            Arc::new(crate::core::mail::LogDriver)
        };
        let mail_manager = Arc::new(crate::core::mail::Mail::new(mail_driver, view.clone()));

        let state = AppState {
            db: db_pool.clone(),
            view,

            db_error,
            csrf_config: csrf::config(),
            storage: storage_manager,
            config: config.clone(),
            queue: queue_manager,
            cache,
            mail: mail_manager,
            registry: registry.clone(),
            events: events.clone(),
            telescope,
            lang,
            echo,
            socialite,
            sandbox: {
                let s = Arc::new(crate::core::sandbox::PakemPluginManager::new());
                let _ = s.load_directory("plugins");
                let _ = s.load_directory("resources/plugins");
                s
            },
        };


        let state_arc = Arc::new(state);

        // ── 5. Inisialisasi Session Store (Persistent) ──────────────────────
        #[allow(unused_variables)]
        let session_db_url = config.get_db_url();
        #[allow(unused_mut)]
        let mut session_store = PakemSessionStore::Memory(MemoryStore::default());

        if db_pool.is_some() {
            #[cfg(feature = "mysql")]
            if session_db_url.starts_with("mysql:") {
                if let Ok(pool) = sqlx::MySqlPool::connect(&session_db_url).await {
                    let store = MySqlStore::new(pool);
                    let _ = store.migrate().await;
                    session_store = PakemSessionStore::MySql(store);
                    println!("💾 Session Store: Persistent (MySQL)");
                }
            }
            #[cfg(feature = "postgres")]
            if session_db_url.starts_with("postgres:")
                || session_db_url.starts_with("postgresql:")
            {
                if let Ok(pool) = sqlx::PgPool::connect(&session_db_url).await {
                    let store = PostgresStore::new(pool);
                    let _ = store.migrate().await;
                    session_store = PakemSessionStore::Postgres(store);
                    println!("💾 Session Store: Persistent (PostgreSQL)");
                }
            }
            #[cfg(feature = "sqlite")]
            if session_db_url.starts_with("sqlite:") {
                if let Ok(pool) = sqlx::SqlitePool::connect(&session_db_url).await {
                    let store = SqliteStore::new(pool);
                    let _ = store.migrate().await;
                    session_store = PakemSessionStore::Sqlite(store);
                    println!("💾 Session Store: Persistent (SQLite)");
                }
            }
        }

        // ── 6. Jalankan Background Worker ──────────────────────────────────
        tokio::spawn(worker.run(state_arc.clone()));

        // ── 6a. Jalankan Task Scheduler ────────────────────────────────────
        // crate::app::console::kernel::run(state_arc.clone()).await;

        self.build_router((*state_arc).clone(), session_store)
    }

    pub async fn serve(self, addr: &str) {
        let bind_addr = resolve_bind_addr(addr);
        println!("🌐 Listening on http://{}", bind_addr);
        let router = self.prepare_router().await;
        let server = Server::new(bind_addr);
        server.start(router).await;
    }

    /// Jalankan aplikasi menggunakan `tokio::net::TcpListener` yang sudah di-bind (dipakai mode Desktop `wry`).
    pub async fn serve_listener(self, listener: tokio::net::TcpListener) {
        if let Ok(local) = listener.local_addr() {
            println!("🌐 Listening on http://{}", local);
        }
        let router = self.prepare_router().await;
        Server::start_listener(listener, router).await;
    }
}

fn resolve_bind_addr(default_addr: &str) -> String {
    let env_host = std::env::var("APP_HOST")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let env_port = std::env::var("APP_PORT")
        .ok()
        .and_then(|s| s.trim().parse::<u16>().ok());

    if env_host.is_none() && env_port.is_none() {
        return default_addr.to_string();
    }

    let (default_host, default_port) = default_addr
        .rsplit_once(':')
        .unwrap_or(("127.0.0.1", "8000"));
    let host = env_host.unwrap_or_else(|| default_host.to_string());
    let port = env_port
        .map(|p| p.to_string())
        .unwrap_or_else(|| default_port.to_string());
    format!("{}:{}", host, port)
}

impl Default for Application {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(debug_assertions)]
async fn dev_query_telemetry_middleware(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let (mut resp, telemetry) =
        crate::database::ambient::scope_query_telemetry(next.run(req)).await;
    let headers = resp.headers_mut();
    if let Ok(val) = axum::http::HeaderValue::from_str(&telemetry.query_count.to_string()) {
        headers.insert("X-Pakem-Queries", val);
    }
    let ms = telemetry.total_duration.as_secs_f64() * 1000.0;
    if let Ok(val) = axum::http::HeaderValue::from_str(&format!("{ms:.2}")) {
        headers.insert("X-Pakem-Query-Ms", val);
    }
    resp
}

// ─── Middleware: db_guard ─────────────────────────────────────────────────────

/// Middleware yang mengecek ketersediaan database sebelum meneruskan request.
pub async fn db_guard(
    State(state): State<AppState>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if state.db.is_some() {
        return next.run(req).await;
    }

    // DB tidak tersedia — render halaman Whoops (HTTP 503) via ErrorController
    let error_msg = state
        .db_error
        .clone()
        .unwrap_or_else(|| "Unknown database error".to_string());

    // let is_api = ErrorController::is_api_request(&req);
    // ErrorController::render_db_error(&state, &error_msg, is_api).into_response()
    axum::response::Html(format!("<h1>Database Error</h1><p>{}</p>", error_msg)).into_response()
}
