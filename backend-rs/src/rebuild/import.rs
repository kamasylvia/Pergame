//! Target-side apply: validate the bundle, replace scoped accounts, then run
//! the existing restore engine per workspace (attachments land in target S3).

use std::collections::HashSet;
use std::io::Read as _;

use sqlx::PgPool;
use uuid::Uuid;
use zip::ZipArchive;

use crate::error::ApiError;
use crate::state::AppState;

use super::token::TokenRow;
use super::{Account, BUNDLE_FORMAT, BundleManifest, RebuildReport};

fn read_member(archive: &mut ZipArchive<std::io::Cursor<Vec<u8>>>, name: &str) -> Option<Vec<u8>> {
    let mut f = archive.by_name(name).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// Replaces scoped accounts in one transaction. Returns the ids written.
async fn apply_accounts(
    sql: &PgPool,
    token: &TokenRow,
    accounts: &[Account],
) -> Result<HashSet<Uuid>, ApiError> {
    let mut selected_roles = Vec::new();
    if token.scopes.users {
        selected_roles.push(1i32);
    }
    if token.scopes.admins {
        selected_roles.push(2i32);
    }
    if !selected_roles.is_empty() {
        for account in accounts {
            if !selected_roles.contains(&account.role) {
                return Err(ApiError::BadRequest(
                    "bundle contains an account outside the token scopes".into(),
                ));
            }
        }
    }
    if token.scopes.admins {
        let admins = accounts.iter().filter(|a| a.role == 2).count();
        if admins != 1 {
            return Err(ApiError::BadRequest(
                "admin rebuild requires exactly one source admin".into(),
            ));
        }
    }

    let source_ids: Vec<Uuid> = accounts
        .iter()
        .map(|a| {
            Uuid::parse_str(&a.id)
                .map_err(|_| ApiError::BadRequest("account id is not a UUID".into()))
        })
        .collect::<Result<_, _>>()?;
    let source_set: HashSet<Uuid> = source_ids.iter().copied().collect();

    let mut tx = sql.begin().await?;
    // Full replacement of the selected account classes. Deleting target-only
    // accounts cascades their nodes: an accounts-only rebuild still removes
    // target-only users (per rebuild semantics), but does not import source
    // workspaces.
    if token.scopes.admins {
        sqlx::query("DELETE FROM users WHERE role = 2 AND NOT (id = ANY($1))")
            .bind(&source_ids)
            .execute(&mut *tx)
            .await?;
    }
    if token.scopes.users {
        // Selecting users replaces the regular-user set: target-only accounts
        // must not keep working after the rebuild. The include_content switch
        // only controls whether workspaces are imported, not account removal.
        sqlx::query("DELETE FROM users WHERE role = 1 AND NOT (id = ANY($1))")
            .bind(&source_ids)
            .execute(&mut *tx)
            .await?;
    }

    for account in accounts {
        let id = Uuid::parse_str(&account.id)
            .map_err(|_| ApiError::BadRequest("account id is not a UUID".into()))?;
        if !source_set.contains(&id) {
            continue;
        }
        // Unique username/email collisions inside the replaced classes are
        // stale target rows; drop them before the upsert.
        sqlx::query(
            "DELETE FROM users WHERE id <> $1 AND role = ANY($2) \
             AND (username = $3 OR ($4::text IS NOT NULL AND email = $4))",
        )
        .bind(id)
        .bind(&selected_roles)
        .bind(&account.username)
        .bind(&account.email)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            r#"INSERT INTO users (id, username, firstname, lastname, role, "type", avatar, email,
                                  password, totp_secret, totp_enabled, totp_forced,
                                  created_timestamp, updated_timestamp)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
               ON CONFLICT (id) DO UPDATE SET
                 username = EXCLUDED.username,
                 firstname = EXCLUDED.firstname,
                 lastname = EXCLUDED.lastname,
                 role = EXCLUDED.role,
                 "type" = EXCLUDED."type",
                 avatar = EXCLUDED.avatar,
                 email = EXCLUDED.email,
                 password = EXCLUDED.password,
                 totp_secret = EXCLUDED.totp_secret,
                 totp_enabled = EXCLUDED.totp_enabled,
                 totp_forced = EXCLUDED.totp_forced,
                 updated_timestamp = EXCLUDED.updated_timestamp"#,
        )
        .bind(id)
        .bind(&account.username)
        .bind(&account.firstname)
        .bind(&account.lastname)
        .bind(account.role)
        .bind(account.user_type)
        .bind(&account.avatar)
        .bind(&account.email)
        .bind(&account.password)
        .bind(&account.totp_secret)
        .bind(account.totp_enabled)
        .bind(account.totp_forced)
        .bind(account.created_timestamp)
        .bind(account.updated_timestamp)
        .execute(&mut *tx)
        .await?;

        // OIDC bindings and TOTP recovery codes travel with the account so
        // OIDC-only users can still sign in on the target.
        sqlx::query("DELETE FROM user_oidc_providers WHERE user_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        for link in &account.oidc {
            sqlx::query(
                "INSERT INTO user_oidc_providers (id, user_id, provider_name, provider_user_id, \
                 created_timestamp, updated_timestamp) VALUES ($1,$2,$3,$4,$5,$6)",
            )
            .bind(crate::types::new_id())
            .bind(id)
            .bind(&link.provider_name)
            .bind(&link.provider_user_id)
            .bind(link.created_timestamp)
            .bind(link.updated_timestamp)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("DELETE FROM user_totp_recovery_codes WHERE user_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        for code in &account.recovery_codes {
            sqlx::query(
                "INSERT INTO user_totp_recovery_codes (id, user_id, code, used, created_timestamp) \
                 VALUES ($1,$2,$3,$4,$5)",
            )
            .bind(crate::types::new_id())
            .bind(id)
            .bind(&code.code)
            .bind(code.used)
            .bind(code.created_timestamp)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(source_set)
}

/// Applies an outer bundle. The caller has already consumed the token.
pub async fn apply(
    state: &AppState,
    token: &TokenRow,
    bundle: Vec<u8>,
) -> Result<RebuildReport, ApiError> {
    let mut archive = ZipArchive::new(std::io::Cursor::new(bundle))
        .map_err(|e| ApiError::BadRequest(format!("invalid rebuild bundle: {e}")))?;
    let manifest: BundleManifest = read_member(&mut archive, "manifest.json")
        .ok_or_else(|| ApiError::BadRequest("rebuild manifest missing".into()))
        .and_then(|b| {
            serde_json::from_slice(&b)
                .map_err(|e| ApiError::BadRequest(format!("rebuild manifest: {e}")))
        })?;
    if manifest.format != BUNDLE_FORMAT {
        return Err(ApiError::BadRequest(
            "unsupported rebuild bundle format".into(),
        ));
    }
    if manifest.scopes != token.scopes {
        return Err(ApiError::BadRequest(
            "bundle scopes do not match the token".into(),
        ));
    }
    if manifest.include_content && !token.scopes.has_accounts() {
        return Err(ApiError::BadRequest(
            "include_content requires a users/admins scope".into(),
        ));
    }

    let accounts: Vec<Account> = match read_member(&mut archive, "accounts.json") {
        Some(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| ApiError::BadRequest(format!("accounts.json: {e}")))?,
        None => Vec::new(),
    };
    if token.scopes.has_accounts() && accounts.is_empty() {
        return Err(ApiError::BadRequest(
            "bundle has no accounts for an account rebuild".into(),
        ));
    }
    if !token.scopes.has_accounts() && !accounts.is_empty() {
        return Err(ApiError::BadRequest(
            "bundle contains accounts without an account scope".into(),
        ));
    }

    let source_ids = if token.scopes.has_accounts() {
        apply_accounts(&state.db, token, &accounts).await?
    } else {
        HashSet::new()
    };

    let mut report = RebuildReport {
        accounts: accounts.len(),
        ..Default::default()
    };

    // Collect the per-workspace entries before restoring: the zip archive is
    // borrowed while reading, and restore needs owned bytes.
    let mut workspaces: Vec<(Uuid, Vec<u8>)> = Vec::new();
    for i in 0..archive.len() {
        let name = match archive.by_index(i) {
            Ok(f) => f.name().ok().map(|n| n.to_string()).unwrap_or_default(),
            Err(_) => continue,
        };
        let Some(rest) = name.strip_prefix("workspaces/") else {
            continue;
        };
        let Some(id) = rest.strip_suffix(".zip") else {
            continue;
        };
        let Ok(source_id) = Uuid::parse_str(id) else {
            continue;
        };
        let mut f = archive
            .by_index(i)
            .map_err(|e| ApiError::BadRequest(format!("workspace entry: {e}")))?;
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes)
            .map_err(|_| ApiError::BadRequest("workspace entry unreadable".into()))?;
        workspaces.push((source_id, bytes));
    }

    let actor_id = Uuid::parse_str(&manifest.actor_id).ok();
    let _guard = crate::locks::global()
        .acquire_restore()
        .await
        .map_err(|_| ApiError::Conflict("another restore is already running".into()))?;

    for (source_id, bytes) in workspaces {
        let target_user = if token.scopes.has_accounts() {
            if source_ids.contains(&source_id) {
                source_id
            } else if Some(source_id) == actor_id {
                token.created_by
            } else {
                report.skipped.push(format!(
                    "{source_id}: workspace owner not in imported accounts"
                ));
                continue;
            }
        } else {
            token.created_by
        };
        let restored = crate::restore::restore_from_zip(
            state.db.clone(),
            state.storage.clone(),
            target_user,
            bytes,
            true,
        )
        .await?;
        report.workspaces += 1;
        report.nodes += restored.nodes;
        report.files += restored.files;
        report.permissions += restored.permissions;
        report.invitations += restored.invitations;
        report.skipped.extend(restored.warnings);
        report.skipped.extend(restored.files_skipped);
        report.skipped.extend(restored.permissions_skipped);
    }

    Ok(report)
}
