use crate::Store;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct KeyShare {
    pub user_id: String,
    pub public_key: String,
    pub private_key: String,
}

impl Store {
    pub async fn save_keyshare(&self, keyshare: KeyShare) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO keyshare (user_id, public_key, private_key) VALUES ($1, $2, $3)",
        )
        .bind(keyshare.user_id)
        .bind(keyshare.public_key)
        .bind(keyshare.private_key)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn get_keyshare(&self, user_id: &str) -> Result<Option<KeyShare>, sqlx::Error> {
        sqlx::query_as::<_, KeyShare>(
            "SELECT user_id, public_key, private_key FROM keyshare WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
    }
}
