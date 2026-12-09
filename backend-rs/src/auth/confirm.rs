//! Step-up confirmation for destructive admin actions: MFA-first (TOTP or
//! recovery code) with a local-password fallback. The factor is derived from
//! the acting admin's account, never from the request.

use uuid::Uuid;

use crate::error::ApiError;
use crate::state::AppState;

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

/// Verifies the acting admin proved possession of their second factor (or
/// their local password when MFA is off). Call last: a recovery code is
/// single-use, so invalid input must not consume it.
pub async fn verify_admin_confirmation(
    state: &AppState,
    user_id: Uuid,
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
            "enable MFA or set a local password before confirming".into(),
        )),
    }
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
