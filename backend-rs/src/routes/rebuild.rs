//! Rebuild API: target token generation + import, source-side push.

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::middleware::AuthUser;
use crate::error::ApiError;
use crate::response::ApiOk;
use crate::state::AppState;

use crate::rebuild::export;
use crate::rebuild::import;
use crate::rebuild::token;
use crate::rebuild::{MAX_TTL_SECONDS, MIN_TTL_SECONDS, RebuildReport, Scopes};

fn require_admin(auth: &AuthUser) -> Result<(), ApiError> {
    if auth.role == 2 {
        Ok(())
    } else {
        Err(ApiError::Forbidden("admin only".into()))
    }
}

fn bearer(headers: &HeaderMap) -> Result<String, ApiError> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|v| v.starts_with("rbt_"))
        .map(str::to_string)
        .ok_or_else(|| ApiError::Unauthorized("missing rebuild token".into()))
}

#[derive(Deserialize)]
pub struct CreateTokenBody {
    pub scopes: Scopes,
    /// Caller-selected lifetime; clamped to 5 min .. 24 h.
    pub ttl_seconds: i64,
    /// MFA path: 6-digit TOTP or 8-digit recovery code.
    #[serde(default)]
    pub totp_code: String,
    /// Fallback path for admins without MFA.
    #[serde(default)]
    pub password: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Confirmation {
    Totp,
    Password,
    Unavailable,
}

fn confirmation_for(mfa_enabled: bool, has_password: bool) -> Confirmation {
    if mfa_enabled {
        Confirmation::Totp
    } else if has_password {
        Confirmation::Password
    } else {
        Confirmation::Unavailable
    }
}

async fn verify_admin_confirmation(
    state: &AppState,
    user_id: uuid::Uuid,
    totp_code: &str,
    password: &str,
) -> Result<(), ApiError> {
    let mut db = state.toasty.clone();
    let user = crate::models::User::filter_by_id(user_id)
        .first()
        .exec(&mut db)
        .await
        .ok()
        .flatten()
        .ok_or(ApiError::Unauthorized("admin account not found".into()))?;
    match confirmation_for(
        user.totp_enabled || user.totp_forced,
        user.password.is_some(),
    ) {
        Confirmation::Totp => {
            if totp_code.trim().is_empty() {
                return Err(ApiError::BadRequest(
                    "authenticator code is required".into(),
                ));
            }
            if crate::auth::totp::validate_code(&mut db, &user, totp_code.trim()).await {
                Ok(())
            } else {
                Err(ApiError::Unauthorized(
                    "invalid authenticator or recovery code".into(),
                ))
            }
        }
        Confirmation::Password => {
            if password.is_empty() {
                return Err(ApiError::BadRequest("admin password is required".into()));
            }
            let hash = user.password.as_deref().unwrap_or_default();
            if bcrypt::verify(password, hash).unwrap_or(false) {
                Ok(())
            } else {
                Err(ApiError::Unauthorized("admin password is incorrect".into()))
            }
        }
        Confirmation::Unavailable => Err(ApiError::Forbidden(
            "enable MFA or set a local password before generating a rebuild token".into(),
        )),
    }
}

pub async fn create_token(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateTokenBody>,
) -> Result<ApiOk<Value>, ApiError> {
    require_admin(&auth)?;
    body.scopes.validate()?;
    let ttl = body.ttl_seconds;
    if !(MIN_TTL_SECONDS..=MAX_TTL_SECONDS).contains(&ttl) {
        return Err(ApiError::BadRequest(format!(
            "ttl_seconds must be between {MIN_TTL_SECONDS} and {MAX_TTL_SECONDS}"
        )));
    }
    // Confirm last: a recovery code is single-use, so invalid input must not
    // consume it.
    verify_admin_confirmation(&state, auth.user_id(), &body.totp_code, &body.password).await?;
    let instance = crate::target::owner::instance_id();
    let (token, expires_at) =
        token::create(&state.db, auth.user_id(), &body.scopes, ttl, &instance).await?;
    Ok(ApiOk::ok(json!({
        "token": token,
        "expires_at": expires_at,
        "instance_id": instance,
        "scopes": body.scopes,
    })))
}

pub async fn introspect(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<ApiOk<Value>, ApiError> {
    let token = bearer(&headers)?;
    let row = token::peek(&state.db, &token).await?;
    Ok(ApiOk::ok(json!({
        "instance_id": row.instance_id,
        "expires_at": row.expires_at,
        "scopes": row.scopes,
    })))
}

pub async fn import_bundle(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<ApiOk<RebuildReport>, ApiError> {
    let token = bearer(&headers)?;
    let row = token::consume(&state.db, &token).await?;
    let report = import::apply(&state, &row, body.to_vec()).await?;
    Ok(ApiOk::ok(report))
}

#[derive(Deserialize)]
pub struct PushBody {
    pub target_url: String,
    /// Target-generated `rbt_` token.
    pub token: String,
    /// Only meaningful for users/admins scopes: also rebuild each account's
    /// notes/attachments/teams. Defaults to true.
    #[serde(default)]
    pub include_content: Option<bool>,
}

fn validate_target(url: &reqwest::Url) -> Result<(), ApiError> {
    match url.scheme() {
        "https" => Ok(()),
        "http" => {
            let host = url.host_str().unwrap_or_default();
            // Plain HTTP is a deployment choice already signalled by
            // ALLOW_UNSECURE (cookies); honour it for test/Tailscale setups.
            if !crate::auth::cookies::secure_cookies()
                || host == "localhost"
                || host == "127.0.0.1"
                || host == "::1"
            {
                Ok(())
            } else {
                Err(ApiError::BadRequest(
                    "target_url must use https unless ALLOW_UNSECURE=true".into(),
                ))
            }
        }
        _ => Err(ApiError::BadRequest(
            "target_url must be an http(s) URL".into(),
        )),
    }
}

pub async fn push(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<PushBody>,
) -> Result<ApiOk<Value>, ApiError> {
    require_admin(&auth)?;
    let base = reqwest::Url::parse(&body.target_url)
        .map_err(|_| ApiError::BadRequest("invalid target_url".into()))?;
    validate_target(&base)?;
    let base = body.target_url.trim_end_matches('/').to_string();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30 * 60))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| ApiError::Internal(Box::new(e)))?;

    let auth_header = format!("Bearer {}", body.token);
    let intro = client
        .post(format!("{base}/api/rebuild/introspect"))
        .header(reqwest::header::AUTHORIZATION, &auth_header)
        .send()
        .await
        .map_err(|e| ApiError::BadRequest(format!("target unreachable: {e}")))?;
    let status = intro.status();
    let intro_json: Value = intro
        .json()
        .await
        .map_err(|e| ApiError::BadRequest(format!("target introspect: {e}")))?;
    if !status.is_success() {
        return Err(ApiError::BadRequest(format!(
            "target rejected the token: {}",
            intro_json
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error")
        )));
    }
    let result = intro_json.get("result").cloned().unwrap_or(Value::Null);
    let scopes: Scopes = serde_json::from_value(
        result
            .get("scopes")
            .cloned()
            .ok_or_else(|| ApiError::BadRequest("target introspect: scopes missing".into()))?,
    )
    .map_err(|_| ApiError::BadRequest("target introspect: invalid scopes".into()))?;

    // Content only travels with account scopes; content-only rebuilds always
    // carry the acting admin's workspace.
    let include_content = body.include_content.unwrap_or(true) && scopes.has_accounts();
    let (bundle, export_report) = export::export_bundle(
        &state.db,
        state.storage.as_ref(),
        auth.user_id(),
        &scopes,
        include_content,
    )
    .await?;

    let push = client
        .post(format!("{base}/api/rebuild/import"))
        .header(reqwest::header::AUTHORIZATION, &auth_header)
        .header(reqwest::header::CONTENT_TYPE, "application/zip")
        .body(bundle)
        .send()
        .await
        .map_err(|e| ApiError::BadRequest(format!("target upload failed: {e}")))?;
    let status = push.status();
    let push_json: Value = push
        .json()
        .await
        .map_err(|e| ApiError::BadRequest(format!("target response: {e}")))?;
    if !status.is_success() {
        return Err(ApiError::BadRequest(format!(
            "target import failed: {}",
            push_json
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error")
        )));
    }
    Ok(ApiOk::ok(json!({
        "target": push_json.get("result").cloned().unwrap_or(Value::Null),
        "export": export_report,
    })))
}

#[cfg(test)]
mod tests {
    use super::{Confirmation, confirmation_for};

    #[test]
    fn mfa_wins_over_password_fallback() {
        assert_eq!(confirmation_for(true, true), Confirmation::Totp);
        assert_eq!(confirmation_for(true, false), Confirmation::Totp);
        assert_eq!(confirmation_for(false, true), Confirmation::Password);
        assert_eq!(confirmation_for(false, false), Confirmation::Unavailable);
    }
}
