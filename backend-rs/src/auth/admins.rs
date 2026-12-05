//! Startup admin bootstrap.
//!
//! `ADMIN_ACCOUNT` (one UUID) is a **bootstrap**: if the instance has no
//! administrator yet, that user is promoted to admin (2). Once an admin exists
//! the env var is ignored, so dashboard-managed roles persist. Unset/blank is
//! a no-op. Bit-flag values mirror `permissions/constants.go`:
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
    parse_admin_account(std::env::var("ADMIN_ACCOUNT").ok().as_deref())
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

    // The instance owns the role once an admin exists; ADMIN_ACCOUNT is only a
    // way back in for a fresh install (or an instance with no admin).
    match crate::models::User::all()
        .filter(crate::models::User::fields().role().eq(ROLE_ADMIN))
        .count()
        .exec(db)
        .await
    {
        Ok(0) => {}
        Ok(_) => {
            tracing::info!("app-admins: administrator already set; ADMIN_ACCOUNT ignored");
            return;
        }
        Err(e) => {
            tracing::warn!(error = %e, "app-admins: failed to count admins");
            return;
        }
    }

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
