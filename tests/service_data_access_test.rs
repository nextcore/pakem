use axum::response::IntoResponse;
use pakem::prelude::*;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use validator::Validate;

#[derive(Debug, Serialize, Deserialize, FromRow, Clone, Default, PakemModel)]
#[table("wallets")]
struct Wallet {
    pub id: i64,
    pub owner: String,
    pub balance: i64,
}

#[derive(Debug, Deserialize, Validate)]
struct TransferInput {
    from_id: i64,
    to_id: i64,
    #[validate(range(min = 1, message = "Nominal transfer minimal 1."))]
    amount: i64,
}

struct WalletSummaryRepository<'a> {
    db: &'a DatabasePool,
}

impl<'a> WalletSummaryRepository<'a> {
    fn new(db: &'a DatabasePool) -> Self {
        Self { db }
    }

    async fn total_balance(&self) -> ServiceResult<i64> {
        let (total,): (i64,) = sqlx::query_as("SELECT COALESCE(SUM(balance), 0) FROM wallets")
            .fetch_one(&self.db.pool)
            .await?;
        Ok(total)
    }

    async fn balance_of(&self, id: i64) -> ServiceResult<i64> {
        let wallet = Wallet::find(self.db, id)
            .await?
            .or_404("Wallet tidak ditemukan")?;
        Ok(wallet.balance)
    }
}

struct TransferService;

impl TransferService {
    async fn transfer(db: &DatabasePool, input: TransferInput) -> ServiceResult<i64> {
        input.validate()?;

        let sender = Wallet::find(db, input.from_id)
            .await?
            .or_404("Wallet pengirim tidak ditemukan")?;

        DB::transaction(db, |tx| async move {
            if sender.balance < input.amount {
                return Err(AppError::BadRequest("Saldo tidak mencukupi".to_string()));
            }

            tx.table("wallets")
                .where_eq("id", input.from_id)
                .decrement("balance", input.amount)
                .await?;

            tx.table("wallets")
                .where_eq("id", input.to_id)
                .increment("balance", input.amount)
                .await?;

            Ok(sender.balance - input.amount)
        })
        .await
    }
}

async fn setup_db() -> DatabasePool {
    let _ = std::fs::remove_file("target/test_service_tx.db");
    let pool = DatabasePool::connect("sqlite:target/test_service_tx.db?mode=rwc")
        .await
        .expect("Failed to connect SQLite test DB");
    pool.execute_raw(
        "CREATE TABLE wallets (id INTEGER PRIMARY KEY, owner TEXT NOT NULL, balance INTEGER NOT NULL);",
    )
    .await
    .unwrap();
    pool.execute_raw(
        "INSERT INTO wallets (id, owner, balance) VALUES (1, 'Budi', 100000), (2, 'Sari', 50000);",
    )
    .await
    .unwrap();
    pool
}

#[tokio::test]
async fn service_transaction_commits_on_success_and_rolls_back_on_domain_error() {
    let db = setup_db().await;
    let repo = WalletSummaryRepository::new(&db);

    assert_eq!(repo.total_balance().await.unwrap(), 150000);

    // 1. Success path commits atomically
    let remaining = TransferService::transfer(
        &db,
        TransferInput {
            from_id: 1,
            to_id: 2,
            amount: 30000,
        },
    )
    .await
    .unwrap();
    assert_eq!(remaining, 70000);
    assert_eq!(repo.balance_of(1).await.unwrap(), 70000);
    assert_eq!(repo.balance_of(2).await.unwrap(), 80000);
    assert_eq!(repo.total_balance().await.unwrap(), 150000);

    // 2. Domain error rolls back and maps cleanly to AppError::BadRequest (HTTP 400)
    let err = TransferService::transfer(
        &db,
        TransferInput {
            from_id: 1,
            to_id: 2,
            amount: 999999,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(err.into_response().status(), axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(repo.balance_of(1).await.unwrap(), 70000);
    assert_eq!(repo.balance_of(2).await.unwrap(), 80000);

    // 3. Validation error inside service auto-converts to HTTP 422 via `?`
    let val_err = TransferService::transfer(
        &db,
        TransferInput {
            from_id: 1,
            to_id: 2,
            amount: 0,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(
        val_err.into_response().status(),
        axum::http::StatusCode::UNPROCESSABLE_ENTITY
    );
}
