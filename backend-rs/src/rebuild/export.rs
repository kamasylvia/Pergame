//! Source-side collection: per-user restore zips + outer rebuild bundle.

use serde::Serialize;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::backup::SimpleArchive;
use crate::error::ApiError;
use crate::storage::S3Storage;

use super::{
    Account, BUNDLE_FORMAT, BundleManifest, OidcLink, RebuildReport, RecoveryCode, Scopes,
};

#[derive(Debug, Serialize, sqlx::FromRow)]
struct LinkRow {
    id: String,
    parent_id: String,
    node_id: String,
    created_timestamp: i64,
    order: i32,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
struct PermissionRow {
    node_id: String,
    grantee: String,
    permission: i32,
    created_timestamp: i64,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
struct InvitationRow {
    invitation_code: String,
    permission_level: i32,
    node_id: String,
    created_timestamp: i64,
}

/// Builds a v1-shaped restore zip (`documents.json` + members + files) for one
/// user. Reuses the restore engine on the target; attachment bytes are copied,
/// so the target writes them into its own S3.
pub async fn export_user_zip(
    sql: &PgPool,
    storage: Option<&S3Storage>,
    user_id: Uuid,
) -> Result<(Vec<u8>, Vec<String>), ApiError> {
    let nodes: Vec<crate::models::NodeRow> = sqlx::query_as::<_, crate::models::NodeRow>(
        "SELECT id, user_id, parent_id, name, description, tags, role, color, icon, thumbnail, \
         theme, accessibility, access, display, \"order\" AS node_order, content, content_compiled, size, \
         metadata, created_timestamp, updated_timestamp FROM nodes WHERE user_id = $1 \
         AND deleted_at IS NULL",
    )
    .bind(user_id)
    .fetch_all(sql)
    .await?;

    let links: Vec<LinkRow> = sqlx::query_as(
        "SELECT nl.id::text, nl.parent_id::text, nl.node_id::text, nl.created_timestamp, nl.\"order\" \
         FROM node_links nl JOIN nodes n ON n.id = nl.node_id \
         WHERE n.user_id = $1 AND n.deleted_at IS NULL ORDER BY nl.id",
    )
    .bind(user_id)
    .fetch_all(sql)
    .await
    .unwrap_or_default();

    let permissions: Vec<PermissionRow> = sqlx::query_as(
        "SELECT p.node_id::text AS node_id, u.username AS grantee, p.permission, p.created_timestamp \
         FROM permissions p JOIN nodes n ON n.id = p.node_id JOIN users u ON u.id = p.user_id \
         WHERE n.user_id = $1 AND n.deleted_at IS NULL ORDER BY p.node_id",
    )
    .bind(user_id)
    .fetch_all(sql)
    .await
    .unwrap_or_default();

    let invitations: Vec<InvitationRow> = sqlx::query_as(
        "SELECT ni.invitation_code, ni.permission_level, ni.node_id::text AS node_id, ni.created_timestamp \
         FROM node_invitations ni JOIN nodes n ON n.id = ni.node_id \
         WHERE n.user_id = $1 AND n.deleted_at IS NULL ORDER BY ni.node_id",
    )
    .bind(user_id)
    .fetch_all(sql)
    .await
    .unwrap_or_default();

    let mut archive = SimpleArchive::new();
    archive.add(
        "manifest.json",
        &serde_json::to_vec_pretty(&json!({ "version": "1.2.0", "user_id": user_id }))
            .unwrap_or_default(),
    );
    archive.add(
        "documents.json",
        &serde_json::to_vec_pretty(&json!({ "nodes": nodes, "links": links })).unwrap_or_default(),
    );
    archive.add(
        "permissions.json",
        &serde_json::to_vec_pretty(&permissions).unwrap_or_default(),
    );
    archive.add(
        "invitations.json",
        &serde_json::to_vec_pretty(&invitations).unwrap_or_default(),
    );
    if let Some((g, e, a)) =
        sqlx::query_as::<_, (serde_json::Value, serde_json::Value, serde_json::Value)>(
            "SELECT general, editor, advanced FROM user_settings WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(sql)
        .await
        .ok()
        .flatten()
    {
        archive.add(
            "user_settings.json",
            &serde_json::to_vec_pretty(
                &json!({ "user_id": user_id, "general": g, "editor": e, "advanced": a }),
            )
            .unwrap_or_default(),
        );
    }

    let mut warnings = Vec::new();
    let resources: Vec<crate::backup::ResourceRow> = sqlx::query_as(
        "SELECT id, metadata, content, size FROM nodes \
         WHERE user_id = $1 AND role = 4 AND deleted_at IS NULL",
    )
    .bind(user_id)
    .fetch_all(sql)
    .await
    .unwrap_or_default();

    let mut index = Vec::with_capacity(resources.len());
    for (res_id, metadata, original, size) in &resources {
        let Some(storage) = storage else {
            warnings.push(format!("{res_id}: storage disabled; attachment skipped"));
            continue;
        };
        let ext = original
            .as_deref()
            .and_then(|n| n.rsplit_once('.').map(|(_, e)| format!(".{e}")))
            .unwrap_or_default();
        let transformed = metadata
            .as_ref()
            .and_then(|m| m.get("transformed_path"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| format!("{res_id}{ext}"));
        let sha = metadata
            .as_ref()
            .and_then(|m| m.get("content_sha256"))
            .and_then(|v| v.as_str())
            .filter(|s| s.len() == 64);
        let fetched = match sha {
            Some(sha) => storage.get_blob(sha).await,
            None => storage.get_user_object(user_id, &transformed).await,
        };
        let bytes = match fetched {
            Ok(v) => v,
            Err(_) => {
                warnings.push(format!("{res_id}: attachment bytes not found"));
                continue;
            }
        };
        let entry_name = format!("files/{res_id}{ext}");
        index.push(json!({
            "id": res_id,
            "path": entry_name,
            "original_path": original,
            "size": size.unwrap_or(bytes.len() as i64),
        }));
        archive.add_stored(entry_name, &bytes);
    }
    archive.add(
        "files_index.json",
        &serde_json::to_vec_pretty(&index).unwrap_or_default(),
    );

    let zip = archive.finish().map_err(|e| {
        ApiError::Internal(Box::new(std::io::Error::other(format!(
            "rebuild zip assembly failed: {e}"
        ))))
    })?;
    Ok((zip, warnings))
}

/// Collects selected accounts (role 1 = users, role 2 = admins).
pub async fn export_accounts(sql: &PgPool, scopes: &Scopes) -> Result<Vec<Account>, ApiError> {
    let mut roles = Vec::new();
    if scopes.users {
        roles.push(1i32);
    }
    if scopes.admins {
        roles.push(2i32);
    }
    if roles.is_empty() {
        return Ok(Vec::new());
    }
    #[derive(sqlx::FromRow)]
    struct AccountRow {
        id: String,
        username: String,
        firstname: Option<String>,
        lastname: Option<String>,
        role: i32,
        user_type: i32,
        avatar: Option<String>,
        email: Option<String>,
        password: Option<String>,
        totp_secret: Option<String>,
        totp_enabled: bool,
        totp_forced: bool,
        created_timestamp: i64,
        updated_timestamp: i64,
    }
    let rows: Vec<AccountRow> = sqlx::query_as(
        "SELECT id::text AS id, username, firstname, lastname, role, \"type\" AS user_type, avatar, email, \
         password, totp_secret, totp_enabled, totp_forced, created_timestamp, updated_timestamp \
         FROM users WHERE role = ANY($1) ORDER BY created_timestamp",
    )
    .bind(&roles)
    .fetch_all(sql)
    .await?;
    let mut accounts = Vec::with_capacity(rows.len());
    for row in rows {
        let oidc: Vec<(String, String, i64, i64)> = sqlx::query_as(
            "SELECT provider_name, provider_user_id, created_timestamp, updated_timestamp \
             FROM user_oidc_providers WHERE user_id = $1::uuid ORDER BY created_timestamp",
        )
        .bind(&row.id)
        .fetch_all(sql)
        .await
        .unwrap_or_default();
        let codes: Vec<(String, bool, i64)> = sqlx::query_as(
            "SELECT code, used, created_timestamp FROM user_totp_recovery_codes \
             WHERE user_id = $1::uuid ORDER BY created_timestamp",
        )
        .bind(&row.id)
        .fetch_all(sql)
        .await
        .unwrap_or_default();
        accounts.push(Account {
            id: row.id,
            username: row.username,
            firstname: row.firstname,
            lastname: row.lastname,
            role: row.role,
            user_type: row.user_type,
            avatar: row.avatar,
            email: row.email,
            password: row.password,
            totp_secret: row.totp_secret,
            totp_enabled: row.totp_enabled,
            totp_forced: row.totp_forced,
            created_timestamp: row.created_timestamp,
            updated_timestamp: row.updated_timestamp,
            oidc: oidc
                .into_iter()
                .map(
                    |(provider_name, provider_user_id, created_timestamp, updated_timestamp)| {
                        OidcLink {
                            provider_name,
                            provider_user_id,
                            created_timestamp,
                            updated_timestamp,
                        }
                    },
                )
                .collect(),
            recovery_codes: codes
                .into_iter()
                .map(|(code, used, created_timestamp)| RecoveryCode {
                    code,
                    used,
                    created_timestamp,
                })
                .collect(),
        });
    }
    Ok(accounts)
}

/// Builds the outer bundle. `include_content` only has meaning with account
/// scopes; the acting admin's own workspace is included when any content scope
/// is selected.
pub async fn export_bundle(
    sql: &PgPool,
    storage: Option<&S3Storage>,
    actor_id: Uuid,
    scopes: &Scopes,
    include_content: bool,
) -> Result<(Vec<u8>, RebuildReport), ApiError> {
    let accounts = export_accounts(sql, scopes).await?;
    let mut report = RebuildReport {
        accounts: accounts.len(),
        ..Default::default()
    };

    // Workspace set: selected accounts when content is requested + the acting
    // admin's own workspace for the content scopes. Dedup by user id.
    let mut content_users: Vec<Uuid> = Vec::new();
    if scopes.has_accounts() && include_content {
        for account in &accounts {
            content_users.push(
                Uuid::parse_str(&account.id)
                    .map_err(|_| ApiError::BadRequest("account id is not a UUID".into()))?,
            );
        }
    }
    if scopes.has_content() {
        content_users.push(actor_id);
    }
    content_users.sort();
    content_users.dedup();

    let mut outer = SimpleArchive::new();
    let manifest = BundleManifest {
        format: BUNDLE_FORMAT.into(),
        scopes: scopes.clone(),
        include_content,
        source_instance_id: crate::target::owner::instance_id(),
        created_at: crate::auth::service::now_ms(),
        actor_id: actor_id.to_string(),
    };
    outer.add(
        "manifest.json",
        &serde_json::to_vec_pretty(&manifest).unwrap_or_default(),
    );
    outer.add(
        "accounts.json",
        &serde_json::to_vec_pretty(&accounts).unwrap_or_default(),
    );

    for user_id in content_users {
        match export_user_zip(sql, storage, user_id).await {
            Ok((zip, warnings)) => {
                outer.add_stored(format!("workspaces/{user_id}.zip"), &zip);
                report.workspaces += 1;
                report.skipped.extend(warnings);
            }
            Err(e) => report
                .skipped
                .push(format!("{user_id}: workspace export failed: {e}")),
        }
    }

    let bundle = outer.finish().map_err(|e| {
        ApiError::Internal(Box::new(std::io::Error::other(format!(
            "rebuild bundle assembly failed: {e}"
        ))))
    })?;
    Ok((bundle, report))
}
