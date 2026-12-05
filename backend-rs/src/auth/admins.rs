//! Startup admin bootstrap.
//!
//! `ADMIN_ACCOUNT` (one UUID) is an **additive** bootstrap: that user is
//! promoted to admin (2) at startup and nobody is ever demoted. Unset/blank is
//! a no-op, so dashboard-granted roles persist. `ADMIN_ACCOUNTS` (plural) is
//! still read as a deprecated fallback but only its first entry is used.
//! Bit-flag values mirror `permissions/constants.go`:
//! RoleAdministrator = 1<<1 = 2.

use toasty::Db;
use uuid::Uuid;

const ROLE_ADMIN: i32 = 2; // 1 << 1

/// One configured admin ID; trims and, for the legacy list, takes the first entry.
fn parse_admin_account(raw: Option<&str>) -> Option<String> {
    let first = raw?.split(',').next()?.trim();
    if first.is_empty() {
        None
    } else {
        Some(first.to_string())
    }
}

fn configured_admin() -> Option<String> {
    if let Ok(value) = std::env::var("ADMIN_ACCOUNT") {
        return parse_admin_account(Some(&value));
    }
    if let Ok(value) = std::env::var("ADMIN_ACCOUNTS") {
        tracing::warn!("ADMIN_ACCOUNTS is deprecated; set ADMIN_ACCOUNT with a single user ID");
        return parse_admin_account(Some(&value));
    }
    None
}

/// Promotes the configured account at startup; never demotes anyone.
pub async fn load_app_admins(db: &mut Db) {
    let Some(id_str) = configured_admin() else {
        tracing::info!("app-admins: ADMIN_ACCOUNT unset/blank; keeping current roles");
        return;
    };
    let Ok(id) = Uuid::parse_str(&id_str) else {
        tracing::warn!(%id_str, "app-admins: invalid admin user ID");
        return;
    };
    match crate::models::User::filter_by_id(id).first().exec(db).await {
        Ok(Some(user)) => {
            if user.role != ROLE_ADMIN {
                match crate::models::User::filter_by_id(user.id)
                    .update()
                    .role(ROLE_ADMIN)
                    .exec(db)
                    .await
                {
                    Ok(_) => {
                        tracing::info!("app-admins: user {} granted admin role", user.username)
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, username = %user.username, "failed to promote user")
                    }
                }
            }
        }
        _ => {
            tracing::warn!(%id_str, "app-admins: failed to load admin user (check ID and existence)")
        }
    }
}
#[cfg(test)]
mod tests {
    use super::parse_admin_account;

    #[test]
    fn unset_or_blank_is_none() {
        assert_eq!(parse_admin_account(None), None);
        assert_eq!(parse_admin_account(Some("")), None);
        assert_eq!(parse_admin_account(Some("  ")), None);
    }

    #[test]
    fn single_account_is_trimmed_and_legacy_list_takes_first() {
        assert_eq!(parse_admin_account(Some(" abc ")), Some("abc".into()));
        assert_eq!(parse_admin_account(Some("a, b")), Some("a".into()));
    }
}
