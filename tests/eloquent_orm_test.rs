use pakem::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel, PartialEq)]
#[pakem(table = "contacts")]
pub struct Contact {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub address: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub deleted_at: Option<String>,
}

#[tokio::test]
async fn test_eloquent_crud_and_query_builder() {
    let pool = DatabasePool::connect("sqlite:file:memdb_eloquent?mode=memory&cache=shared").await.unwrap();

    // 1. Setup table
    sqlx::query(
        r#"CREATE TABLE contacts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            email TEXT NOT NULL,
            phone TEXT NOT NULL,
            address TEXT,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
            deleted_at TEXT
        )"#,
    )
    .execute(&pool.pool)
    .await
    .unwrap();

    // 2. Active Record: INSERT using $contact.save(&pool)
    let mut c1 = Contact {
        name: "Budi Santoso".to_string(),
        email: "budi@example.com".to_string(),
        phone: "08123456789".to_string(),
        address: Some("Jakarta".to_string()),
        ..Default::default()
    };
    let id1 = c1.save(&pool).await.expect("Failed to insert c1");
    assert_eq!(id1, 1);
    c1.id = id1;

    let mut c2 = Contact {
        name: "Siti Rahma".to_string(),
        email: "siti@example.com".to_string(),
        phone: "08987654321".to_string(),
        address: Some("Bandung".to_string()),
        ..Default::default()
    };
    let id2 = c2.save(&pool).await.expect("Failed to insert c2");
    assert_eq!(id2, 2);
    c2.id = id2;

    // 3. Eloquent: Contact::count(&pool)
    let total = Contact::count(&pool).await.unwrap();
    assert_eq!(total, 2);

    // 4. Eloquent: Contact::all(&pool)
    let all = Contact::all(&pool).await.unwrap();
    assert_eq!(all.len(), 2);

    // 5. Eloquent: Contact::find(&pool, id)
    let found = Contact::find(&pool, id1).await.unwrap();
    assert!(found.is_some());
    let found = found.unwrap();
    assert_eq!(found.name, "Budi Santoso");
    assert_eq!(found.email, "budi@example.com");

    // 6. Active Record: UPDATE using $contact.save(&pool)
    let mut to_update = found;
    to_update.name = "Budi Santoso Updated".to_string();
    to_update.save(&pool).await.expect("Failed to update");

    let re_read = Contact::find(&pool, id1).await.unwrap().unwrap();
    assert_eq!(re_read.name, "Budi Santoso Updated");

    // 7. QueryBuilder / Where: Contact::where_eq(&pool, "email", "siti@example.com")
    let siti = Contact::where_eq(&pool, "email", "siti@example.com")
        .first()
        .await
        .unwrap()
        .expect("Contact Siti should exist");
    assert_eq!(siti.name, "Siti Rahma");

    // 8. Eloquent: Contact::paginate(&pool, page, per_page)
    let paginator = Contact::paginate(&pool, 1, 1).await.unwrap();
    assert_eq!(paginator.total, 2);
    assert_eq!(paginator.items.len(), 1);
    assert_eq!(paginator.per_page, 1);
    assert_eq!(paginator.current_page, 1);
    assert_eq!(paginator.last_page, 2);

    // 9. Eloquent: Contact::destroy(&pool, id) (Soft Delete)
    let deleted = Contact::destroy(&pool, id2).await.unwrap();
    assert!(deleted);

    // After soft delete, find should return None and all should have 1
    let find_deleted = Contact::find(&pool, id2).await.unwrap();
    assert!(find_deleted.is_none());

    let all_after_delete = Contact::all(&pool).await.unwrap();
    assert_eq!(all_after_delete.len(), 1);
    assert_eq!(all_after_delete[0].id, id1);

    // 10. Instance Soft Delete & Restore
    let c1_obj = Contact::find(&pool, id1).await.unwrap().unwrap();
    c1_obj.soft_delete(&pool).await.unwrap();
    assert!(Contact::find(&pool, id1).await.unwrap().is_none());

    // Restore c1 instance
    c1_obj.restore(&pool).await.unwrap();
    assert!(Contact::find(&pool, id1).await.unwrap().is_some());

    // 11. Static Restore by ID (restore c2)
    Contact::restore_by_id(&pool, id2).await.unwrap();
    assert!(Contact::find(&pool, id2).await.unwrap().is_some());

    // 12. Instance Force Delete (Permanently remove c1)
    c1_obj.force_delete(&pool).await.unwrap();
    assert!(Contact::find(&pool, id1).await.unwrap().is_none());
    // Even with with_trashed, c1 is permanently deleted
    let with_trashed = Contact::query(&pool).with_trashed().where_eq("id", id1).first().await.unwrap();
    assert!(with_trashed.is_none());
}

struct TestContactController;
impl TestContactController {
    /// GET /contacts — Hanya `req: Request` -> `PakemResult`
    async fn index(req: Request) -> PakemResult {
        let contacts = Contact::all(req.db()).await?;
        req.ok(contacts)
    }

    /// GET /contacts/paged — Paginasi otomatis dari `req.pagination()`
    async fn paginate(req: Request) -> PakemResult {
        let (page, per_page) = req.pagination();
        let paginator = Contact::paginate(req.db(), page, per_page).await?;
        req.paginate(paginator)
    }

    /// GET /contacts/:id — ID diambil langsung lewat `req.id_or_fail()?`
    async fn show(req: Request) -> PakemResult {
        let id = req.id_or_fail()?;
        match Contact::find(req.db(), id).await? {
            Some(contact) => req.ok(contact),
            None => req.not_found("Kontak tidak ditemukan"),
        }
    }

    /// DELETE /contacts/:id — Hapus data
    async fn destroy(req: Request) -> PakemResult {
        let id = req.id_or_fail()?;
        if Contact::destroy(req.db(), id).await? {
            req.success(serde_json::json!({ "id": id }), "Kontak berhasil dihapus")
        } else {
            req.not_found("Kontak tidak ditemukan")
        }
    }
}

#[tokio::test]
async fn test_beautiful_controller_routes() {
    let mut app = pakem::core::testing::TestApp::new().await;

    // Setup table contacts in app's test DB
    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS contacts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            email TEXT NOT NULL,
            phone TEXT NOT NULL,
            address TEXT,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
            deleted_at TEXT
        )"#,
    )
    .execute(app.state.db().get_pool())
    .await
    .unwrap();

    // Insert 2 records
    let c1 = Contact {
        name: "Budi Santoso".to_string(),
        email: "budi@example.com".to_string(),
        phone: "08123456789".to_string(),
        ..Default::default()
    };
    c1.save(app.state.db()).await.unwrap();

    let c2 = Contact {
        name: "Siti Rahma".to_string(),
        email: "siti@example.com".to_string(),
        phone: "08987654321".to_string(),
        ..Default::default()
    };
    c2.save(app.state.db()).await.unwrap();

    let api_router = Router::new()
        .get("/contacts", TestContactController::index)
        .get("/contacts/paged", TestContactController::paginate)
        .get("/contacts/:id", TestContactController::show)
        .delete("/contacts/:id", TestContactController::destroy);

    let application = pakem::core::application::Application::new().with_api(api_router);
    let session_store = pakem::core::session::store::PakemSessionStore::Memory(
        tower_sessions::MemoryStore::default(),
    );
    app.router = application.build_router(app.state.clone(), session_store);

    // 1. Test GET /api/contacts -> 200 OK
    let res = app.get("/api/contacts").await;
    res.assert_status(axum::http::StatusCode::OK);

    // 2. Test GET /api/contacts/paged?page=1&per_page=1 -> 200 OK dengan pagination
    let res = app.get("/api/contacts/paged?page=1&per_page=1").await;
    res.assert_status(axum::http::StatusCode::OK);

    // 3. Test GET /api/contacts/1 -> 200 OK
    let res = app.get("/api/contacts/1").await;
    res.assert_status(axum::http::StatusCode::OK);

    // 4. Test GET /api/contacts/9999 -> 404 Not Found
    let res = app.get("/api/contacts/9999").await;
    res.assert_status(axum::http::StatusCode::NOT_FOUND);

    // 5. Test DELETE /api/contacts/1 -> 200 OK
    let res = app.delete("/api/contacts/1").await;
    res.assert_status(axum::http::StatusCode::OK);
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel, PartialEq)]
#[pakem(table = "test_users")]
pub struct TestUser {
    pub id: i64,
    pub name: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel, PartialEq)]
#[pakem(table = "test_posts")]
pub struct TestPost {
    pub id: i64,
    pub user_id: i64,
    pub title: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel, PartialEq)]
#[pakem(table = "test_profiles")]
pub struct TestProfile {
    pub id: i64,
    pub user_id: i64,
    pub bio: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel, PartialEq)]
#[pakem(table = "test_tags")]
pub struct TestTag {
    pub id: i64,
    pub name: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub deleted_at: Option<String>,
}

impl TestUser {
    has_many!(posts: TestPost, "user_id");
    has_one!(profile: TestProfile, "user_id");
}

impl TestPost {
    belongs_to!(author: TestUser, user_id);
    belongs_to_many!(tags: TestTag, "test_post_tag", "post_id", "tag_id");
}

#[tokio::test]
async fn test_eloquent_relationships() {
    let pool = DatabasePool::connect("sqlite:file:memdb_relations?mode=memory&cache=shared")
        .await
        .unwrap();

    // 1. Create tables
    sqlx::query(
        r#"
        CREATE TABLE test_users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
            deleted_at TEXT
        );
        CREATE TABLE test_posts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL,
            title TEXT NOT NULL,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
            deleted_at TEXT
        );
        CREATE TABLE test_profiles (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL,
            bio TEXT NOT NULL,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
            deleted_at TEXT
        );
        CREATE TABLE test_tags (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
            deleted_at TEXT
        );
        CREATE TABLE test_post_tag (
            post_id INTEGER NOT NULL,
            tag_id INTEGER NOT NULL,
            PRIMARY KEY (post_id, tag_id)
        );
        "#,
    )
    .execute(&pool.pool)
    .await
    .unwrap();

    // 2. Insert Users
    let mut u1 = TestUser { name: "Ahmad".to_string(), ..Default::default() };
    u1.id = u1.save(&pool).await.unwrap();

    let mut u2 = TestUser { name: "Zul".to_string(), ..Default::default() };
    u2.id = u2.save(&pool).await.unwrap();

    // 3. Insert Posts for User 1
    let mut p1 = TestPost { user_id: u1.id, title: "Belajar Rust Pakem".to_string(), ..Default::default() };
    p1.id = p1.save(&pool).await.unwrap();

    let mut p2 = TestPost { user_id: u1.id, title: "Eloquent di Rust".to_string(), ..Default::default() };
    p2.id = p2.save(&pool).await.unwrap();

    // 4. Insert Profile for User 1
    let mut prof = TestProfile { user_id: u1.id, bio: "Software Engineer".to_string(), ..Default::default() };
    prof.id = prof.save(&pool).await.unwrap();

    // 5. Insert Tags for Post 1
    let mut t1 = TestTag { name: "Rust".to_string(), ..Default::default() };
    t1.id = t1.save(&pool).await.unwrap();

    let mut t2 = TestTag { name: "Web Framework".to_string(), ..Default::default() };
    t2.id = t2.save(&pool).await.unwrap();

    sqlx::query("INSERT INTO test_post_tag (post_id, tag_id) VALUES (?, ?), (?, ?)")
        .bind(p1.id)
        .bind(t1.id)
        .bind(p1.id)
        .bind(t2.id)
        .execute(&pool.pool)
        .await
        .unwrap();

    // =========================================================================
    //  TEST RELATIONSHIPS
    // =========================================================================

    // A. Has Many: u1.has_many::<TestPost> & macro method u1.posts(&pool)
    let u1_posts = u1.posts(&pool).await.unwrap();
    assert_eq!(u1_posts.len(), 2);
    assert_eq!(u1_posts[0].title, "Belajar Rust Pakem");
    assert_eq!(u1_posts[1].title, "Eloquent di Rust");

    // B. Belongs To: p1.belongs_to::<TestUser> & macro method p1.author(&pool)
    let author = p1.author(&pool).await.unwrap();
    assert_eq!(author.id, u1.id);
    assert_eq!(author.name, "Ahmad");

    // C. Has One: u1.has_one::<TestProfile> & macro method u1.profile(&pool)
    let profile = u1.profile(&pool).await.unwrap();
    assert_eq!(profile.bio, "Software Engineer");

    // D. Belongs To Many: p1.belongs_to_many::<TestTag> & macro method p1.tags(&pool)
    let post_tags = p1.tags(&pool).await.unwrap();
    assert_eq!(post_tags.len(), 2);

    // E. Subquery Relationship: where_has (User who has posts)
    let users_with_posts = TestUser::where_has(&pool, "test_posts", "user_id", "id").get().await.unwrap();
    assert_eq!(users_with_posts.len(), 1);
    assert_eq!(users_with_posts[0].name, "Ahmad");

    // F. Subquery Relationship: where_doesnt_have (User without posts)
    let users_without_posts = TestUser::where_doesnt_have(&pool, "test_posts", "user_id", "id").get().await.unwrap();
    assert_eq!(users_without_posts.len(), 1);
    assert_eq!(users_without_posts[0].name, "Zul");
}

#[tokio::test]
async fn test_model_create_returns_populated_id_and_matches_find() {
    let pool = DatabasePool::connect("sqlite:file:memdb_model_create?mode=memory&cache=shared")
        .await
        .unwrap();

    sqlx::query(
        r#"CREATE TABLE contacts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            email TEXT NOT NULL,
            phone TEXT NOT NULL,
            address TEXT,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
            deleted_at TEXT
        )"#,
    )
    .execute(&pool.pool)
    .await
    .unwrap();

    let created = Contact::create(
        &pool,
        Contact {
            name: "Siti Aminah".to_string(),
            email: "siti@pakem.dev".to_string(),
            phone: "08199887766".to_string(),
            address: Some("Pekalongan".to_string()),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    assert!(created.id > 0);
    assert_eq!(created.name, "Siti Aminah");
    assert_eq!(created.email, "siti@pakem.dev");
    assert_eq!(created.phone, "08199887766");
    assert_eq!(created.address.as_deref(), Some("Pekalongan"));

    let fetched = Contact::find(&pool, created.id).await.unwrap().unwrap();
    assert_eq!(fetched.id, created.id);
    assert_eq!(fetched.name, created.name);
    assert_eq!(fetched.email, created.email);
    assert_eq!(fetched.phone, created.phone);
    assert_eq!(fetched.address, created.address);
}

