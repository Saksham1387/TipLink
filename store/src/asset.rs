use crate::Store;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Asset {
    pub id: String,
    pub mint_address: String,
    pub decimals: i32,
    pub name: String,
    pub symbol: String,
    pub logo_url: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug)]
pub struct CreateAssetRequest {
    pub mint_address: String,
    pub decimals: i32,
    pub name: String,
    pub symbol: String,
    pub logo_url: Option<String>,
}

impl Store {
    pub async fn create_asset(&self, request: CreateAssetRequest) -> Result<Asset, sqlx::Error> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now();

        sqlx::query!(
            "INSERT INTO assets (id, mint_address, decimals, name, symbol, logo_url, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            id,
            request.mint_address,
            request.decimals,
            request.name,
            request.symbol,
            request.logo_url,
            now,
            now
        )
        .execute(&self.pool)
        .await?;

        Ok(Asset {
            id,
            mint_address: request.mint_address,
            decimals: request.decimals,
            name: request.name,
            symbol: request.symbol,
            logo_url: request.logo_url,
            created_at: now,
            updated_at: now,
        })
    }

    pub async fn get_asset_by_mint(&self, mint_address: &str) -> Result<Option<Asset>, sqlx::Error> {
        sqlx::query_as!(
            Asset,
            "SELECT * FROM assets WHERE mint_address = $1",
            mint_address
        )
        .fetch_optional(&self.pool)
        .await
    }
}
