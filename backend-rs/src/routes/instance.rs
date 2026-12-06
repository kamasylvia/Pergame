//! Instance configuration: public feature flags plus admin-managed settings.
//!
//! `disable_signup` has two sources: the deployment env `CONFIG_DISABLE_SIGNUP`
//! (the default, kept for existing installs) and the `app_settings` row written
//! by an app admin. A stored value wins, so the dashboard can re-enable
//! registration without a redeploy.

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::json;

use crate::AppState;
use crate::auth::AuthUser;
use crate::auth::guard;
use crate::error::ApiError;
use crate::repo::app_settings;
use crate::response::ApiOk;

const DISABLE_SIGNUP: &str = "disable_signup";

/// GET /api/config — public flags the frontend needs before login.
pub async fn get_public_config(
    State(state): State<AppState>,
) -> Result<ApiOk<serde_json::Value>, ApiError> {
    Ok(ApiOk::ok(json!({
        "disable_signup": signup_disabled(&state.db).await?,
    })))
}

/// GET /api/admin/config — admin view of the instance settings.
pub async fn get_admin_config(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<ApiOk<serde_json::Value>, ApiError> {
    require_admin(&auth)?;
    let factors: Option<(bool, bool, bool)> = sqlx::query_as(
        "SELECT totp_enabled, totp_forced, password IS NOT NULL FROM users WHERE id = $1",
    )
    .bind(auth.user_id())
    .fetch_optional(&state.db)
    .await?;
    let (mfa_enabled, has_password) = factors
        .map(|(enabled, forced, has_password)| (enabled || forced, has_password))
        .unwrap_or((false, false));
    Ok(ApiOk::ok(json!({
        "disable_signup": signup_disabled(&state.db).await?,
        "instance_id": crate::target::owner::instance_id(),
        "mfa_enabled": mfa_enabled,
        "has_password": has_password,
    })))
}

#[derive(Debug, Deserialize)]
/// PUT /api/admin/config body; omitted fields stay unchanged.
pub struct UpdateConfigBody {
    #[serde(default)]
    pub disable_signup: Option<bool>,
}

/// PUT /api/admin/config — persists the admin override.
pub async fn update_admin_config(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<UpdateConfigBody>,
) -> Result<ApiOk<serde_json::Value>, ApiError> {
    require_admin(&auth)?;
    if let Some(value) = body.disable_signup {
        app_settings::set_bool(&state.db, DISABLE_SIGNUP, value).await?;
    }
    Ok(ApiOk::ok(json!({
        "disable_signup": signup_disabled(&state.db).await?,
    })))
}

/// True when new registrations are closed (stored override, else env).
pub async fn signup_disabled(db: &sqlx::PgPool) -> Result<bool, ApiError> {
    let stored = app_settings::get_bool(db, DISABLE_SIGNUP).await?;
    let env_value = std::env::var("CONFIG_DISABLE_SIGNUP").ok();
    Ok(resolve_signup_disabled(stored, env_value.as_deref()))
}

fn resolve_signup_disabled(stored: Option<bool>, env_value: Option<&str>) -> bool {
    stored.unwrap_or(matches!(env_value, Some("true")))
}

fn require_admin(auth: &AuthUser) -> Result<(), ApiError> {
    if guard::is_app_admin(auth.role) {
        Ok(())
    } else {
        Err(ApiError::Forbidden("admin only".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_signup_disabled;

    #[test]
    fn stored_value_overrides_env() {
        assert!(resolve_signup_disabled(Some(true), Some("false")));
        assert!(!resolve_signup_disabled(Some(false), Some("true")));
    }

    #[test]
    fn env_is_the_default() {
        assert!(resolve_signup_disabled(None, Some("true")));
        assert!(!resolve_signup_disabled(None, Some("false")));
        assert!(!resolve_signup_disabled(None, None));
    }
}
