use pakem::database::connection::DatabasePool;
use pakem::prelude::*;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Serialize, Deserialize, FromRow, Clone, Default, PakemModel)]
#[table("p1_users")]
pub struct P1User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub deleted_at: Option<String>,
}

async fn setup_p1_pool(name: &str) -> (DatabasePool, std::path::PathBuf) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db_path = std::path::PathBuf::from(format!("target/test_{}_{}.sqlite", name, nanos));
    let _ = std::fs::create_dir_all("target");
    let url = format!(
        "sqlite://{}?mode=rwc",
        db_path.display().to_string().replace('\\', "/")
    );
    let pool = DatabasePool::connect(&url).await.unwrap();
    sqlx::query(
        "CREATE TABLE p1_users (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, email TEXT NOT NULL, deleted_at TEXT)",
    )
    .execute(&pool.pool)
    .await
    .unwrap();
    (pool, db_path)
}

#[tokio::test]
async fn test_p1_typed_columns_query_and_crud() {
    let (pool, db_path) = setup_p1_pool("p1_typed").await;

    let id1 = P1User {
        id: 0,
        name: "Andi".to_string(),
        email: "andi@pakem.id".to_string(),
        deleted_at: None,
    }
    .save(&pool)
    .await
    .unwrap();

    let id2 = P1User {
        id: 0,
        name: "Siti".to_string(),
        email: "siti@pakem.id".to_string(),
        deleted_at: None,
    }
    .save(&pool)
    .await
    .unwrap();

    // Typed column filter + order + limit
    let found = P1User::query(&pool)
        .where_col(P1User::EMAIL.eq("siti@pakem.id"))
        .order_col(P1User::ID.desc())
        .limit(10)
        .get()
        .await
        .unwrap();

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, id2);
    assert_eq!(found[0].name, "Siti");

    // Typed OR + is_null + compile-time find/all
    let both = P1User::query(&pool)
        .where_col(P1User::ID.eq(id1))
        .or_where_col(P1User::EMAIL.eq("siti@pakem.id"))
        .order_col(P1User::ID.asc())
        .get()
        .await
        .unwrap();
    assert_eq!(both.len(), 2);

    let one = P1User::find(&pool, id1).await.unwrap().unwrap();
    assert_eq!(one.name, "Andi");

    let all = P1User::all(&pool).await.unwrap();
    assert_eq!(all.len(), 2);

    drop(pool);
    let _ = std::fs::remove_file(db_path);
}
