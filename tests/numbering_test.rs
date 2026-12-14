use chrono::NaiveDate;
use pakem::core::error::AppError;
use pakem::core::runtime::Ctx;
use pakem::core::service_tx::run_transactional;
use pakem::database::connection::DatabasePool;
use pakem::helpers::Number;
use pakem::testing::{with_context, TestApp};

async fn setup_sqlite_pool(label: &str) -> (DatabasePool, std::path::PathBuf) {
    let db_path = std::env::temp_dir().join(format!(
        "pakem_wp4_{}_{}.sqlite",
        label,
        std::process::id()
    ));
    let _ = std::fs::remove_file(&db_path);
    let _ = std::fs::File::create(&db_path).expect("create temp sqlite");
    let url = format!(
        "sqlite:{}?mode=rwc",
        db_path.to_string_lossy().replace('\\', "/")
    );
    let pool = DatabasePool::connect(&url).await.expect("connect sqlite");
    // Aktifkan WAL & busy_timeout agar 50 koneksi paralel pada SQLite berjalan mulus
    let tx = pool.begin_transaction().await.unwrap();
    let _ = tx.execute_raw("PRAGMA journal_mode=WAL;").await;
    let _ = tx.execute_raw("PRAGMA busy_timeout=5000;").await;
    tx.commit().await.unwrap();

    Number::ensure_table_on(&pool).await.unwrap();
    (pool, db_path)
}

#[tokio::test]
async fn wp4_number_50_parallel_tasks_no_duplicates_or_gaps() {
    let (pool, db_path) = setup_sqlite_pool("parallel50").await;

    let mut handles = Vec::with_capacity(50);
    for _ in 0..50 {
        let p = pool.clone();
        handles.push(tokio::spawn(async move {
            loop {
                match Number::next_on(&p, "uji").await {
                    Ok(n) => return n,
                    Err(_) => tokio::task::yield_now().await,
                }
            }
        }));
    }

    let mut results = Vec::with_capacity(50);
    for h in handles {
        results.push(h.await.expect("task join"));
    }
    results.sort_unstable();
    let expected: Vec<i64> = (1..=50).collect();
    assert_eq!(results, expected);

    drop(pool);
    let _ = std::fs::remove_file(&db_path);
}

#[tokio::test]
async fn wp4_number_scope_resets_on_new_year_and_new_month() {
    let (pool, db_path) = setup_sqlite_pool("scopes").await;

    let dec_05 = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
    let dec_10 = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
    let jan_01 = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();

    // Pola bulanan ({bulan_romawi})
    assert_eq!(
        Number::format_at_on(&pool, "spj_bulanan", "{seq:04}/SPJ/{bulan_romawi}/{tahun}", dec_05)
            .await
            .unwrap(),
        "0001/SPJ/XII/2026"
    );
    assert_eq!(
        Number::format_at_on(&pool, "spj_bulanan", "{seq:04}/SPJ/{bulan_romawi}/{tahun}", dec_10)
            .await
            .unwrap(),
        "0002/SPJ/XII/2026"
    );
    assert_eq!(
        Number::format_at_on(&pool, "spj_bulanan", "{seq:04}/SPJ/{bulan_romawi}/{tahun}", jan_01)
            .await
            .unwrap(),
        "0001/SPJ/I/2027"
    );

    // Pola tahunan ({tahun})
    assert_eq!(
        Number::format_at_on(&pool, "spj_tahunan", "{seq:04}/SPJ/{tahun}", dec_05)
            .await
            .unwrap(),
        "0001/SPJ/2026"
    );
    assert_eq!(
        Number::format_at_on(&pool, "spj_tahunan", "{seq:04}/SPJ/{tahun}", jan_01)
            .await
            .unwrap(),
        "0001/SPJ/2027"
    );

    // Seed dari data lama
    Number::seed_on(&pool, "spj_tahunan", "2026", 19).await.unwrap();
    assert_eq!(
        Number::format_at_on(&pool, "spj_tahunan", "{seq:04}/SPJ/{tahun}", dec_10)
            .await
            .unwrap(),
        "0020/SPJ/2026"
    );

    drop(pool);
    let _ = std::fs::remove_file(&db_path);
}

#[tokio::test]
async fn wp4_number_inside_transaction_rollback_leaves_no_gap() {
    let app = TestApp::new().await;
    let pool = app.state.db().clone();
    Number::ensure_table_on(&pool).await.unwrap();
    let ctx = Ctx::for_test(app.state.clone());

    with_context(ctx, async move {
        // 1. Di dalam transaksi yang di-rollback: nomor 1 dibatalkan (tidak meninggalkan celah)
        let res: Result<(), AppError> = run_transactional(|| async {
            let n = Number::next("dok").await?;
            assert_eq!(n, 1);
            Err(AppError::BadRequest("simulasi gagal bisnis".into()))
        })
        .await;
        assert!(res.is_err());

        // Panggilan berikutnya harus tetap mendapat 1
        let after_tx_rollback = Number::next("dok").await.unwrap();
        assert_eq!(after_tx_rollback, 1);

        // 2. Di luar transaksi: kenaikan langsung permanen; rollback bisnis di luar transaksi meninggalkan celah
        let outside = Number::next("dok").await.unwrap();
        assert_eq!(outside, 2);
        let next_after_outside = Number::next("dok").await.unwrap();
        assert_eq!(next_after_outside, 3);
    })
    .await;
}
