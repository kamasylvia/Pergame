//! One-time rebuild token lifecycle (SHA-256 at rest, single use).

use rand::RngExt;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ApiError;

use super::{MAX_TTL_SECONDS, MIN_TTL_SECONDS, Scopes};

#[derive(Debug, Clone)]
pub struct TokenRow {
    pub id: Uuid,
    pub scopes: Scopes,
    pub expires_at: i64,
    pub created_by: Uuid,
    pub instance_id: String,
}

fn hash(token: &str) -> String {
    let mut h = Sha256::new();
    h.update(token.as_bytes());
    hex::encode(h.finalize())
}

/// Creates a token and returns `(plaintext, expires_at)`. The plaintext is
/// never stored or logged.
pub async fn create(
    pool: &PgPool,
    created_by: Uuid,
    scopes: &Scopes,
    ttl_seconds: i64,
    instance_id: &str,
) -> Result<(String, i64), ApiError> {
    let ttl = ttl_seconds.clamp(MIN_TTL_SECONDS, MAX_TTL_SECONDS);
    let now = crate::auth::service::now_ms();
    let expires_at = now + ttl * 1000;
    let mut bytes = [0u8; 32];
    rand::rng().fill(&mut bytes);
    let token = format!("rbt_{}", hex::encode(bytes));
    sqlx::query(
        "INSERT INTO rebuild_tokens (id, token_hash, scopes, expires_at, created_by, created_timestamp, instance_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(crate::types::new_id())
    .bind(hash(&token))
    .bind(serde_json::to_value(scopes).unwrap_or(Value::Null))
    .bind(expires_at)
    .bind(created_by)
    .bind(now)
    .bind(instance_id)
    .execute(pool)
    .await?;
    Ok((token, expires_at))
}

fn row_from(value: Option<(Uuid, Value, i64, Uuid, String)>) -> Result<Option<TokenRow>, ApiError> {
    let Some((id, scopes, expires_at, created_by, instance_id)) = value else {
        return Ok(None);
    };
    let scopes: Scopes = serde_json::from_value(scopes).map_err(|e| {
        ApiError::Internal(Box::new(std::io::Error::other(format!(
            "invalid stored rebuild scopes: {e}"
        ))))
    })?;
    Ok(Some(TokenRow {
        id,
        scopes,
        expires_at,
        created_by,
        instance_id,
    }))
}

/// Looks a token up without consuming it (introspection / preflight).
pub async fn peek(pool: &PgPool, token: &str) -> Result<TokenRow, ApiError> {
    let now = crate::auth::service::now_ms();
    let row = sqlx::query_as::<_, (Uuid, Value, i64, Uuid, String)>(
        "SELECT id, scopes, expires_at, created_by, instance_id FROM rebuild_tokens \
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > $2",
    )
    .bind(hash(token))
    .bind(now)
    .fetch_optional(pool)
    .await?;
    row_from(row)?.ok_or_else(|| ApiError::Unauthorized("invalid or expired rebuild token".into()))
}

/// Atomically consumes a token. A failed import still burns the token: the
/// operator must generate a new one, which avoids replay ambiguity.
pub async fn consume(pool: &PgPool, token: &str) -> Result<TokenRow, ApiError> {
    let now = crate::auth::service::now_ms();
    let row = sqlx::query_as::<_, (Uuid, Value, i64, Uuid, String)>(
        "UPDATE rebuild_tokens SET used_at = $2 \
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > $2 \
         RETURNING id, scopes, expires_at, created_by, instance_id",
    )
    .bind(hash(token))
    .bind(now)
    .fetch_optional(pool)
    .await?;
    row_from(row)?.ok_or_else(|| ApiError::Unauthorized("invalid or expired rebuild token".into()))
}
