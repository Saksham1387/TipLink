use crate::Store;
use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct User {
    pub id: String,
    pub email: String,
    pub public_key: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserPassword {
    pub id: String,
    pub email: String,
    pub password: String,
    pub public_key: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug)]
pub struct CreateUserRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug)]
pub enum UserError {
    UserExists,
    UserNotFound,
    InvalidInput(String),
    DatabaseError(String),
}

impl std::fmt::Display for UserError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UserError::UserExists => write!(f, "User already exists"),
            UserError::UserNotFound => write!(f, "User not found"),
            UserError::InvalidInput(msg) => write!(f, "Invalid input: {}", msg),
            UserError::DatabaseError(msg) => write!(f, "Database error: {}", msg),
        }
    }
}

impl std::error::Error for UserError {}

impl Store {
    pub async fn create_user(&self, request: CreateUserRequest) -> Result<User, UserError> {
        // Validate email format
        if !request.email.contains('@') {
            return Err(UserError::InvalidInput("Invalid email format".to_string()));
        }

        // Validate password length
        if request.password.len() < 6 {
            return Err(UserError::InvalidInput(
                "Password must be at least 6 characters".to_string(),
            ));
        }

        // Check if user already exists
        let existing_user = sqlx::query!("SELECT id FROM users WHERE email = $1", request.email)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| UserError::DatabaseError(e.to_string()))?;

        if existing_user.is_some() {
            return Err(UserError::UserExists);
        }

        // Hash the password
        let password_hash = bcrypt::hash(&request.password, bcrypt::DEFAULT_COST)
            .map_err(|e| UserError::DatabaseError(format!("Password hashing failed: {}", e)))?;

        // Generate user ID and timestamp
        let user_id = Uuid::new_v4().to_string();
        let now = Utc::now();

        // Insert user into database
        sqlx::query!(
            "INSERT INTO users (id, email, password, created_at, updated_at) VALUES ($1, $2, $3, $4, $5)",
            user_id,
            request.email,
            password_hash,
            now,
            now
        )
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::DatabaseError(e.to_string()))?;

        // Return the created user
        let user = User {
            id: user_id,
            email: request.email,
            public_key: None,
            created_at: now,
            updated_at: now,
        };

        Ok(user)
    }

    pub async fn update_user_public_key(
        &self,
        user_id: &str,
        public_key: &str,
    ) -> Result<(), UserError> {
        let result = sqlx::query!(
            "UPDATE users SET public_key = $1, updated_at = $2 WHERE id = $3",
            public_key,
            Utc::now(),
            user_id
        )
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::DatabaseError(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::UserNotFound);
        }

        Ok(())
    }

    pub async fn get_all_pubkeys(&self) -> Result<Vec<String>, UserError> {
        // Only get non-null public keys
        let pubkeys = sqlx::query_scalar::<_, String>(
            "SELECT public_key FROM users WHERE public_key IS NOT NULL",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| UserError::DatabaseError(e.to_string()))?;

        Ok(pubkeys)
    }

    pub async fn get_user_by_pubkey(&self, pubkey: &str) -> Result<Option<User>, UserError> {
        sqlx::query_as::<_, User>(
            "SELECT id, email, public_key, created_at, updated_at FROM users WHERE public_key = $1",
        )
        .bind(pubkey)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::DatabaseError(e.to_string()))
    }

    pub async fn get_user_by_id(&self, user_id: String) -> Result<User, UserError> {
        let user = sqlx::query_as::<_, User>(
            "SELECT id, email, public_key, created_at, updated_at FROM users WHERE id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::DatabaseError(e.to_string()))?;

        match user {
            Some(u) => Ok(u),
            None => Err(UserError::UserNotFound),
        }
    }

    pub async fn get_user(&self, email: String) -> Result<User, UserError> {
        let user = sqlx::query_as::<_, User>(
            "SELECT id, email, public_key, created_at, updated_at FROM users WHERE email = $1",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::DatabaseError(e.to_string()))?;

        match user {
            Some(u) => Ok(u),
            None => Err(UserError::UserNotFound),
        }
    }

    pub async fn get_user_with_password(&self, email: String) -> Result<UserPassword, UserError> {
        let user = sqlx::query_as::<_, UserPassword>(
            "SELECT id, email, public_key, password,created_at, updated_at,password FROM users WHERE email = $1",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::DatabaseError(e.to_string()))?;

        match user {
            Some(u) => Ok(u),
            None => Err(UserError::UserNotFound),
        }
    }
}
