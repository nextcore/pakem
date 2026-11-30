use pakem::database::connection::DatabasePool;
use pakem::prelude::*;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Serialize, Deserialize, FromRow, Clone, Default, PakemModel)]
#[table("p0_users")]
pub struct P0User {
    pub id: i64,
    pub name: String,
    pub email: String,
}

async fn setup_temp_pool(name: &str) -> (DatabasePool, std::path::PathBuf) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db_path = std::path::PathBuf::from(format!("target/test_{}_{}.sqlite", name, nanos));
    let _ = std::fs::create_dir_all("target");
    let url = format!("sqlite://{}?mode=rwc", db_path.display().to_string().replace('\\', "/"));
    let pool = DatabasePool::connect(&url).await.unwrap();
    sqlx::query("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;")
        .execute(&pool.pool)
        .await
        .unwrap();
    sqlx::query(
        "CREATE TABLE p0_users (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, email TEXT NOT NULL)",
    )
    .execute(&pool.pool)
    .await
    .unwrap();
    (pool, db_path)
}

#[tokio::test]
async fn test_p0_rejects_sql_injection_in_order_by_and_filter() {
    let (pool, db_path) = setup_temp_pool("p0_inj").await;

    let u = P0User {
        id: 0,
        name: "Budi".to_string(),
        email: "budi@pakem.id".to_string(),
    };
    let id = u.save(&pool).await.unwrap();
    assert!(id > 0);

    // 1. SQL injection di order_by harus ditolak (bukan dieksekusi)
    let err = P0User::query(&pool)
        .order_by("id; DROP TABLE p0_users", "asc")
        .get()
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("Invalid SQL column identifier"),
        "Unexpected error: {}",
        err
    );

    // 2. Direction tidak valid harus ditolak
    let err_dir = P0User::query(&pool)
        .order_by("id", "ASC; DROP TABLE p0_users")
        .get()
        .await
        .unwrap_err();
    assert!(err_dir.to_string().contains("Invalid ORDER BY direction"));

    // 3. Operator tidak valid harus ditolak
    let err_op = P0User::query(&pool)
        .filter("name", "= 'x' OR 1=1 --", "Budi")
        .get()
        .await
        .unwrap_err();
    assert!(err_op.to_string().contains("Invalid SQL operator"));

    // 4. Kolom yang tidak ada pada model harus ditolak
    let err_col = P0User::query(&pool)
        .where_eq("non_existent_column", "Budi")
        .get()
        .await
        .unwrap_err();
    assert!(err_col.to_string().contains("Unknown model column"));

    // 5. Tabel masih utuh dan query valid tetap berjalan normal
    let users = P0User::query(&pool)
        .where_eq("email", "budi@pakem.id")
        .order_by("id", "DESC")
        .get()
        .await
        .unwrap();
    assert_eq!(users.len(), 1);
    assert_eq!(users[0].name, "Budi");

    drop(pool);
    let _ = std::fs::remove_file(db_path);
}

#[tokio::test]
async fn test_p0_concurrent_inserts_return_distinct_ids() {
    let (pool, db_path) = setup_temp_pool("p0_conc").await;

    let mut handles = Vec::new();
    for i in 0..30 {
        let p = pool.clone();
        handles.push(tokio::spawn(async move {
            let u = P0User {
                id: 0,
                name: format!("User {}", i),
                email: format!("user{}@pakem.id", i),
            };
            u.save(&p).await.unwrap()
        }));
    }

    let mut ids = std::collections::HashSet::new();
    for h in handles {
        let id = h.await.unwrap();
        assert!(id > 0);
        assert!(ids.insert(id), "Duplicate ID {} returned!", id);
    }
    assert_eq!(ids.len(), 30);

    drop(pool);
    let _ = std::fs::remove_file(db_path);
}
