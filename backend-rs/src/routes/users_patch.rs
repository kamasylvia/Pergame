//! PATCH /users/{id} and PATCH /users/{id}/password (Go UpdateUser /
//! UpdatePassword parity: self-or-admin access, admin-only fields, password
//! change rules).

use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::json;

use crate::AppState;
use crate::auth::AuthUser;
use crate::auth::service::now_ms;
use crate::error::ApiError;
use crate::models::User;
use crate::response::ApiOk;
use uuid::Uuid;

/// Go `utils.GetTargetId`: "@me" resolves to the actor, else UUID parse.
pub fn resolve_target(param: &str, auth: &AuthUser) -> Result<Uuid, ApiError> {
    if param.is_empty() {
        return Err(ApiError::BadRequest("parameter is empty".into()));
    }
    if param == "@me" {
        return Ok(auth.id);
    }
    Uuid::parse_str(param).map_err(|_| ApiError::BadRequest("invalid parameter".into()))
}

/// Go `RequireUserAccess`: the actor may act on themselves or be an app admin.
pub fn require_user_access(auth: &AuthUser, target: Uuid) -> Result<(), ApiError> {
    if auth.id == target || auth.role == 2 {
        Ok(())
    } else {
        Err(ApiError::Forbidden("forbidden".into()))
    }
}

/// App-admin role value.
pub const ROLE_ADMIN: i32 = 2;

#[derive(Debug, Deserialize)]
/// PATCH /users/{id} body (profile; type/TOTP-forced/quotas are admin-only).
pub struct UpdateUserBody {
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub role: Option<i32>,
    #[serde(default)]
    pub firstname: Option<String>,
    #[serde(default)]
    pub lastname: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub user_type: Option<i32>,
    #[serde(default)]
    pub totp_forced: Option<bool>,
    /// Per-user single-file cap (bytes); null = fall back to [Cdn] config.
    #[serde(default)]
    pub max_file_size: Option<Option<i64>>,
    /// Per-user total cap (bytes); null = fall back to [Cdn] config.
    #[serde(default)]
    pub max_total_size: Option<Option<i64>>,
}

/// PATCH /users/{id} — self-or-admin profile update.
pub async fn update_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(param): Path<String>,
    Json(body): Json<UpdateUserBody>,
) -> Result<ApiOk<User>, ApiError> {
    let target = resolve_target(&param, &auth)?;
    require_user_access(&auth, target)?;

    let mut db = state.toasty.clone();
    let db_user = User::filter_by_id(target)
        .first()
        .exec(&mut db)
        .await
        .ok()
        .flatten()
        .ok_or(ApiError::NotFound("not found".into()))?;

    let is_admin = auth.role == ROLE_ADMIN;

    // Username: self-service or admin, signup bounds, uniqueness.
    let mut username = db_user.username.clone();
    if let Some(raw) = body.username.as_deref() {
        username = validate_username(raw)?;
        if username != db_user.username {
            let taken: Option<(Uuid,)> =
                sqlx::query_as("SELECT id FROM users WHERE username = $1 AND id <> $2")
                    .bind(&username)
                    .bind(db_user.id)
                    .fetch_optional(&state.db)
                    .await?;
            if taken.is_some() {
                return Err(ApiError::Conflict("username already taken".into()));
            }
        }
    }

    // Role: admins only, and the instance has exactly one administrator.
    // Promoting someone transfers the role: the previous admin is demoted in
    // the same transaction. Demoting the only admin is rejected.
    let mut role = db_user.role;
    if is_admin && let Some(new_role) = body.role {
        if !valid_role(new_role) {
            return Err(ApiError::BadRequest("invalid role".into()));
        }
        if new_role != db_user.role {
            if new_role == ROLE_ADMIN {
                let mut tx = state.db.begin().await?;
                sqlx::query("UPDATE users SET role = 1 WHERE role = 2 AND id <> $1")
                    .bind(db_user.id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("UPDATE users SET role = 2 WHERE id = $1")
                    .bind(db_user.id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
            } else {
                let (admins,): (i64,) = sqlx::query_as("SELECT count(*) FROM users WHERE role = 2")
                    .fetch_one(&state.db)
                    .await?;
                if admins <= 1 {
                    return Err(ApiError::BadRequest(
                        "cannot demote the last admin account".into(),
                    ));
                }
            }
            role = new_role;
        }
    }

    // Only admins may change type / TOTP-forced / quotas; type must be 0 or 1.
    // Quotas use double-Option: absent = keep, null = clear to config fallback.
    let (user_type, totp_forced, max_file_size, max_total_size) = if auth.role == ROLE_ADMIN {
        if let Some(t) = body.user_type
            && t != 0
            && t != 1
        {
            return Err(ApiError::BadRequest("invalid user type".into()));
        }
        if let Some(Some(v)) = body.max_file_size
            && v < 0
        {
            return Err(ApiError::BadRequest("max_file_size must be >= 0".into()));
        }
        if let Some(Some(v)) = body.max_total_size
            && v < 0
        {
            return Err(ApiError::BadRequest("max_total_size must be >= 0".into()));
        }
        (
            body.user_type.unwrap_or(db_user.user_type),
            body.totp_forced.unwrap_or(db_user.totp_forced),
            body.max_file_size.unwrap_or(db_user.max_file_size),
            body.max_total_size.unwrap_or(db_user.max_total_size),
        )
    } else {
        (
            db_user.user_type,
            db_user.totp_forced,
            db_user.max_file_size,
            db_user.max_total_size,
        )
    };

    User::filter_by_id(db_user.id)
        .update()
        .username(username)
        .role(role)
        .firstname(body.firstname.or(db_user.firstname.clone()))
        .lastname(body.lastname.or(db_user.lastname.clone()))
        .avatar(body.avatar.or(db_user.avatar.clone()))
        .email(body.email.or(db_user.email.clone()))
        .user_type(user_type)
        .totp_forced(totp_forced)
        .max_file_size(max_file_size)
        .max_total_size(max_total_size)
        .updated_timestamp(now_ms())
        .exec(&mut db)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "user update failed");
            ApiError::BadRequest("failed to update user".into())
        })?;

    let updated = User::filter_by_id(db_user.id)
        .first()
        .exec(&mut db)
        .await
        .ok()
        .flatten()
        .ok_or(ApiError::NotFound("not found".into()))?;
    Ok(ApiOk::ok(updated))
}

#[derive(Debug, Deserialize)]
/// PATCH /users/{id}/password body.
pub struct UpdatePasswordBody {
    #[serde(default)]
    pub current_password: String,
    #[serde(default)]
    pub password: String,
}

/// PATCH /users/{id}/password — change password (current required unless admin).
pub async fn update_password(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(param): Path<String>,
    Json(body): Json<UpdatePasswordBody>,
) -> Result<ApiOk<serde_json::Value>, ApiError> {
    let target = resolve_target(&param, &auth)?;
    require_user_access(&auth, target)?;

    if body.password.is_empty() {
        return Err(ApiError::BadRequest("password is required".into()));
    }

    let mut db = state.toasty.clone();
    let db_user = User::filter_by_id(target)
        .first()
        .exec(&mut db)
        .await
        .ok()
        .flatten()
        .ok_or(ApiError::NotFound("not found".into()))?;

    // Current-password confirmation applies only when changing one's own
    // password; admins resetting another user's password are exempt (account
    // recovery). First-time setters (OAuth-only accounts) skip the check too.
    if auth.id == target
        && let Some(hash) = &db_user.password
    {
        if body.current_password.is_empty() {
            return Err(ApiError::BadRequest("current password is required".into()));
        }
        if !bcrypt::verify(&body.current_password, hash).unwrap_or(false) {
            return Err(ApiError::Unauthorized(
                "current password is incorrect".into(),
            ));
        }
    }

    let new_hash = bcrypt::hash(&body.password, bcrypt::DEFAULT_COST)
        .map_err(|_| ApiError::BadRequest("failed to hash password".into()))?;

    User::filter_by_id(db_user.id)
        .update()
        .password(Some(new_hash))
        .updated_timestamp(now_ms())
        .exec(&mut db)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "password update failed");
            ApiError::BadRequest("failed to update password".into())
        })?;

    Ok(ApiOk::ok(json!("Password updated successfully")))
}

fn validate_username(raw: &str) -> Result<String, ApiError> {
    let name = raw.trim();
    if name.len() < 5 || name.len() > 30 {
        return Err(ApiError::BadRequest(
            "Username must be between 5 and 30 characters.".into(),
        ));
    }
    Ok(name.to_string())
}

fn valid_role(role: i32) -> bool {
    role == 1 || role == ROLE_ADMIN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_me_or_uuid() {
        let auth = AuthUser {
            id: Uuid::now_v7(),
            role: 1,
        };
        assert_eq!(resolve_target("@me", &auth).unwrap(), auth.id);
        assert!(resolve_target("", &auth).is_err());
        assert!(resolve_target("nope", &auth).is_err());
        let other = Uuid::now_v7();
        assert_eq!(resolve_target(&other.to_string(), &auth).unwrap(), other);
        // Self passes, strangers fail, admins pass.
        assert!(require_user_access(&auth, auth.id).is_ok());
        assert!(require_user_access(&auth, other).is_err());
        let admin = AuthUser {
            id: Uuid::nil(),
            role: ROLE_ADMIN,
        };
        assert!(require_user_access(&admin, other).is_ok());
    }

    #[test]
    fn username_and_role_validation() {
        assert_eq!(validate_username("  alice  ").unwrap(), "alice");
        assert!(validate_username("abcd").is_err());
        assert!(validate_username(&"a".repeat(31)).is_err());
        assert!(valid_role(1));
        assert!(valid_role(ROLE_ADMIN));
        assert!(!valid_role(0));
        assert!(!valid_role(3));
    }
}
