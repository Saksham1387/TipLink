use crate::Store;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Balance {
    pub id: String,
    pub amount: i64,
    pub user_id: String,
    pub asset_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug)]
pub struct UpdateBalanceRequest {
    pub user_id: String,
    pub asset_id: String,
    pub amount: i64,
}

impl Store {
    pub async fn get_user_balances(&self, user_id: &str) -> Result<Vec<Balance>, sqlx::Error> {
        sqlx::query_as!(
            Balance,
            "SELECT id, amount, user_id, asset_id, created_at, updated_at FROM balances WHERE user_id = $1",
            user_id
        )
        .fetch_all(&self.pool)
        .await
    }

    pub async fn update_balance(&self, request: UpdateBalanceRequest) -> Result<Balance, sqlx::Error> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now();

        sqlx::query_as!(
            Balance,
            r#"
            INSERT INTO balances (id, user_id, asset_id, amount, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (user_id, asset_id) 
            DO UPDATE SET 
                amount = balances.amount + EXCLUDED.amount,
                updated_at = EXCLUDED.updated_at
            RETURNING id, amount, user_id, asset_id, created_at, updated_at
            "#,
            id,
            request.user_id,
            request.asset_id,
            request.amount,
            now,
            now
        )
        .fetch_one(&self.pool)
        .await
    }
}
