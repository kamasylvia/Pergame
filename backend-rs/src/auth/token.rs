//! Personal API tokens (`pgm_…`): bearer credentials for the MCP endpoint and
//! for the REST content API a CLI needs.
//!
//! A token authenticates as its owner — same identity, narrower reach: only
//! content paths listed in [`token_path_allowed`] accept one. Account, token
//! management, admin, backup and plugin routes stay session-only, so a leaked
//! token cannot mint new tokens or change the password.

use axum::http::{HeaderMap, Method, header};
use sqlx::PgPool;
use uuid::Uuid;

/// Prefix so a leaked token is recognisable in logs and secret scanners.
pub const TOKEN_PREFIX: &str = "pgm_";

/// `last_used_timestamp` is refreshed at most once per minute per token.
const TOUCH_INTERVAL_MS: i64 = 60_000;

/// The acting identity for one token-authenticated request.
#[derive(Debug, Clone, Copy)]
pub struct ApiTokenActor {
    pub user_id: Uuid,
    pub role: i32,
    pub token_id: Uuid,
}

/// Raw `Authorization: Bearer …` value, if the header is present.
pub fn bearer_header(headers: &HeaderMap) -> Option<&str> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, value) = raw.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let value = value.trim();
    if value.is_empty() { None } else { Some(value) }
}

/// The presented token only when it has the Pergame shape.
pub fn api_token(headers: &HeaderMap) -> Option<&str> {
    bearer_header(headers).filter(|t| t.starts_with(TOKEN_PREFIX) && t.len() > TOKEN_PREFIX.len())
}

/// Mints a new token: `(plaintext, sha256_hex)`. The plaintext is returned to
/// the user once and never persisted.
///
/// # Examples
///
/// ```
/// use pergame_rs::auth::token::{TOKEN_PREFIX, generate_token, hash_token};
///
/// let (plaintext, hash) = generate_token();
/// assert!(plaintext.starts_with(TOKEN_PREFIX));
/// assert_eq!(hash.len(), 64);
/// assert_eq!(hash_token(&plaintext), hash);
/// ```
pub fn generate_token() -> (String, String) {
    use base64::Engine as _;
    use rand::RngExt;

    let mut bytes = [0u8; 32];
    rand::rng().fill(&mut bytes);
    let plaintext = format!(
        "{TOKEN_PREFIX}{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    );
    let hash = hash_token(&plaintext);
    (plaintext, hash)
}

/// SHA-256 hex of the presented token — the only form the database holds.
pub fn hash_token(token: &str) -> String {
    use sha2::{Digest, Sha256};

    let mut h = Sha256::new();
    h.update(token.as_bytes());
    hex::encode(h.finalize())
}

/// Resolves a presented token to its owner and user role.
pub async fn resolve_token(db: &PgPool, token: &str) -> Result<Option<ApiTokenActor>, sqlx::Error> {
    let hash = hash_token(token);
    let row: Option<(Uuid, Uuid, i32)> = sqlx::query_as(
        "SELECT t.id, t.user_id, u.role
         FROM api_tokens t JOIN users u ON u.id = t.user_id
         WHERE t.token_hash = $1",
    )
    .bind(&hash)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(token_id, user_id, role)| ApiTokenActor {
        user_id,
        role,
        token_id,
    }))
}

/// Write-on-use `last_used_timestamp` (best effort: a failed touch must not
/// fail the request), throttled to one write per minute per token.
pub async fn touch_token(db: &PgPool, token_id: Uuid) {
    let now = crate::auth::service::now_ms();
    let _ = sqlx::query(
        "UPDATE api_tokens SET last_used_timestamp = $1
         WHERE id = $2 AND (last_used_timestamp IS NULL OR last_used_timestamp < $3)",
    )
    .bind(now)
    .bind(token_id)
    .bind(now - TOUCH_INTERVAL_MS)
    .execute(db)
    .await;
}

/// REST paths a token may call. Everything else requires the session cookie.
///
/// Allowed: node CRUD/search/DQL (`/api/nodes…`), resource upload and file
/// reads (`/api/resources`, `/api/resources/{uuid}/…`), and `GET /api/users/@me`
/// for a cheap whoami.
pub fn token_path_allowed(method: &Method, path: &str) -> bool {
    if path == "/api/nodes" || path.starts_with("/api/nodes/") {
        // Sharing and invitation changes stay session-only.
        return !(path.contains("/permissions") || path.contains("/invitations"));
    }
    if path == "/api/resources" {
        return *method == Method::POST;
    }
    if let Some(rest) = path.strip_prefix("/api/resources/") {
        let segs: Vec<&str> = rest.split('/').collect();
        // `{uuid}` first segment: keeps `/api/resources/orphans` and
        // `/api/resources/imgbed/*` out of reach.
        if segs.first().is_none_or(|id| Uuid::parse_str(id).is_err()) {
            return false;
        }
        return matches!(segs.as_slice(), [_] | [_, "file"] | [_, "file", _]);
    }
    path == "/api/users/@me" && *method == Method::GET
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(value: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::AUTHORIZATION, value.parse().unwrap());
        h
    }

    #[test]
    fn bearer_parsing_is_case_insensitive_and_trimmed() {
        assert_eq!(bearer_header(&headers("Bearer pgm_abc")), Some("pgm_abc"));
        assert_eq!(
            bearer_header(&headers("bearer   pgm_abc ")),
            Some("pgm_abc")
        );
        assert_eq!(bearer_header(&headers("Basic pgm_abc")), None);
        assert_eq!(bearer_header(&headers("Bearer ")), None);
        assert!(api_token(&headers("Bearer pgm_abc")).is_some());
        assert!(api_token(&headers("Bearer jwt.value.here")).is_none());
    }

    #[test]
    fn tokens_reach_content_paths_only() {
        let get = Method::GET;
        let post = Method::POST;
        let patch = Method::PATCH;

        assert!(token_path_allowed(&get, "/api/nodes/search"));
        assert!(token_path_allowed(&post, "/api/nodes"));
        assert!(token_path_allowed(&post, "/api/nodes/query"));
        assert!(token_path_allowed(
            &get,
            "/api/nodes/0192abcd-1234-7abc-8def-0123456789ab"
        ));
        assert!(token_path_allowed(&post, "/api/resources"));
        assert!(token_path_allowed(
            &get,
            "/api/resources/0192abcd-1234-7abc-8def-0123456789ab/file/a.png"
        ));
        assert!(token_path_allowed(&get, "/api/users/@me"));

        assert!(!token_path_allowed(&get, "/api/resources/orphans"));
        assert!(!token_path_allowed(&post, "/api/resources/imgbed/migrate"));
        assert!(!token_path_allowed(
            &post,
            "/api/nodes/0192abcd-1234-7abc-8def-0123456789ab/permissions"
        ));
        assert!(!token_path_allowed(&post, "/api/nodes/invitations/join"));
        assert!(!token_path_allowed(&post, "/api/users/@me/api-tokens"));
        assert!(!token_path_allowed(&patch, "/api/users/@me"));
        assert!(!token_path_allowed(&post, "/api/auth/logout"));
        assert!(!token_path_allowed(&post, "/api/admin/plugins"));
        assert!(!token_path_allowed(&get, "/api/mcp"));
    }
}
