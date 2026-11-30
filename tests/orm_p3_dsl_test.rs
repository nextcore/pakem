use pakem::database::connection::DatabasePool;
use pakem::prelude::*;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Serialize, Deserialize, FromRow, Clone, Default, PakemModel)]
#[table("p3_authors")]
pub struct P3Author {
    pub id: i64,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Serialize, Deserialize, FromRow, Clone, Default, PakemModel)]
#[table("p3_books")]
pub struct P3Book {
    pub id: i64,
    pub author_id: i64,
    pub title: String,
}

async fn setup_p3_pool(name: &str) -> (DatabasePool, std::path::PathBuf) {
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
    let sqlite = pool.sqlite_pool.as_ref().unwrap();
    sqlx::query(
        "CREATE TABLE p3_authors (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, role TEXT NOT NULL)",
    )
    .execute(sqlite)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE p3_books (id INTEGER PRIMARY KEY AUTOINCREMENT, author_id INTEGER NOT NULL, title TEXT NOT NULL)",
    )
    .execute(sqlite)
    .await
    .unwrap();
    (pool, db_path)
}

#[tokio::test]
async fn test_p3_native_or_groups_keyset_chunking_and_batched_eager_load() {
    let (pool, db_path) = setup_p3_pool("p3_dsl").await;

    // Seed 5 authors
    let mut author_ids = Vec::new();
    for (i, role) in ["admin", "editor", "user", "user", "editor"].iter().enumerate() {
        let id = P3Author {
            id: 0,
            name: format!("Author {}", i + 1),
            role: (*role).to_string(),
        }
        .save(&pool)
        .await
        .unwrap();
        author_ids.push(id);
    }

    // Seed 25 books (5 per author)
    for (idx, &aid) in author_ids.iter().enumerate() {
        for b in 0..5 {
            P3Book {
                id: 0,
                author_id: aid,
                title: format!("Book {}-{}", idx + 1, b + 1),
            }
            .save(&pool)
            .await
            .unwrap();
        }
    }

    // 1. NativeQueryBuilder + OR group: (role = 'admin' OR role = 'editor')
    let privileged = P3Author::native(&pool)
        .where_group(|g| {
            g.where_col(P3Author::ROLE.eq("admin"))
                .or_where_col(P3Author::ROLE.eq("editor"))
        })
        .order_col(P3Author::ID.asc())
        .get()
        .await
        .unwrap();
    assert_eq!(privileged.len(), 3);
    assert_eq!(privileged[0].role, "admin");
    assert_eq!(privileged[1].role, "editor");
    assert_eq!(privileged[2].role, "editor");

    let count = P3Author::native(&pool)
        .where_col(P3Author::ROLE.eq("user"))
        .count()
        .await
        .unwrap();
    assert_eq!(count, 2);

    // 2. Keyset chunk_by_id: 25 books in chunks of 7 -> [7, 7, 7, 4]
    let mut chunk_sizes = Vec::new();
    let mut all_book_ids = Vec::new();
    P3Book::native(&pool)
        .chunk_by_id(7, |batch| {
            chunk_sizes.push(batch.len());
            for b in batch {
                all_book_ids.push(b.id);
            }
            async { Ok(()) }
        })
        .await
        .unwrap();
    assert_eq!(chunk_sizes, vec![7, 7, 7, 4]);
    assert_eq!(all_book_ids.len(), 25);
    assert!(all_book_ids.windows(2).all(|w| w[0] < w[1]));

    // 3. Batched eager loading: has_many & belongs_to
    #[derive(Debug)]
    struct AuthorWithBooks {
        author: P3Author,
        books: Vec<P3Book>,
    }

    let mut wrapped: Vec<AuthorWithBooks> = privileged
        .into_iter()
        .map(|a| AuthorWithBooks {
            author: a,
            books: Vec::new(),
        })
        .collect();

    batch_load_has_many(
        &pool,
        &mut wrapped,
        "author_id",
        |aw| aw.author.id,
        |b: &P3Book| b.author_id,
        |aw, books| aw.books = books,
    )
    .await
    .unwrap();

    assert_eq!(wrapped.len(), 3);
    for aw in &wrapped {
        assert_eq!(aw.books.len(), 5);
        assert!(aw.books.iter().all(|b| b.author_id == aw.author.id));
    }

    // Batched belongs_to
    #[derive(Debug)]
    struct BookWithAuthor {
        book: P3Book,
        author: Option<P3Author>,
    }
    let books = P3Book::native(&pool).limit(10).get().await.unwrap();
    let mut bwa: Vec<BookWithAuthor> = books
        .into_iter()
        .map(|b| BookWithAuthor { book: b, author: None })
        .collect();
    batch_load_belongs_to(
        &pool,
        &mut bwa,
        "id",
        |bw| bw.book.author_id,
        |a: &P3Author| a.id,
        |bw, author| bw.author = author,
    )
    .await
    .unwrap();
    assert!(bwa.iter().all(|bw| bw.author.is_some()));

    drop(pool);
    let _ = std::fs::remove_file(db_path);
}
