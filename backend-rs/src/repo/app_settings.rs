//! Instance-wide settings (app admins only), stored as JSONB values.

use sqlx::PgPool;

/// Reads a boolean setting; `None` means "never set" (callers fall back to env).
pub async fn get_bool(db: &PgPool, key: &str) -> Result<Option<bool>, sqlx::Error> {
    let value: Option<serde_json::Value> =
        sqlx::query_scalar("SELECT value FROM app_settings WHERE key = $1")
            .bind(key)
            .fetch_optional(db)
            .await?;
    Ok(value.and_then(|v| v.as_bool()))
}

/// Upserts a boolean setting.
pub async fn set_bool(db: &PgPool, key: &str, value: bool) -> Result<(), sqlx::Error> {
    let now = crate::auth::service::now_ms();
    sqlx::query(
        "INSERT INTO app_settings (key, value, updated_timestamp) VALUES ($1, $2, $3)
         ON CONFLICT (key) DO UPDATE
         SET value = EXCLUDED.value, updated_timestamp = EXCLUDED.updated_timestamp",
    )
    .bind(key)
    .bind(serde_json::Value::Bool(value))
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}
