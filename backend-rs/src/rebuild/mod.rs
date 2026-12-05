//! Cross-instance rebuild: one target-generated token authorises a source
//! instance to replace the target's data within fixed scopes.
//!
//! Flow: target admin creates a token (scopes + TTL + typed instance-name
//! confirmation), source admin calls `push` with target URL + token, this
//! instance exports a bundle and POSTs it to the target's `/api/rebuild/import`.
//! Attachments are re-uploaded through the existing restore engine, so the
//! target's own S3 receives the bytes.

pub mod export;
pub mod import;
pub mod token;

use serde::{Deserialize, Serialize};

/// Outer bundle format id.
pub const BUNDLE_FORMAT: &str = "pergame-rebuild/1";
/// Shortest/longest token lifetime the UI may request.
pub const MIN_TTL_SECONDS: i64 = 300;
pub const MAX_TTL_SECONDS: i64 = 24 * 60 * 60;

/// What a rebuild is allowed to replace. Content scopes are the acting admin's
/// own workspace; account scopes import users (and, with `include_content`,
/// each imported user's workspace).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Scopes {
    #[serde(default)]
    pub notes: bool,
    #[serde(default)]
    pub attachments: bool,
    #[serde(default)]
    pub teams: bool,
    #[serde(default)]
    pub users: bool,
    #[serde(default)]
    pub admins: bool,
}

impl Scopes {
    pub fn validate(&self) -> Result<(), crate::error::ApiError> {
        if !self.any() {
            return Err(crate::error::ApiError::BadRequest(
                "select at least one rebuild scope".into(),
            ));
        }
        Ok(())
    }

    pub fn any(&self) -> bool {
        self.notes || self.attachments || self.teams || self.users || self.admins
    }

    pub fn has_content(&self) -> bool {
        self.notes || self.attachments || self.teams
    }

    pub fn has_accounts(&self) -> bool {
        self.users || self.admins
    }
}

/// Account row carried in `accounts.json` (password/TOTP included on purpose:
/// the rebuilt instance must accept the same credentials).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub username: String,
    pub firstname: Option<String>,
    pub lastname: Option<String>,
    pub role: i32,
    #[serde(rename = "type")]
    pub user_type: i32,
    pub avatar: Option<String>,
    pub email: Option<String>,
    /// bcrypt hash; `None` for OIDC-only accounts.
    pub password: Option<String>,
    pub totp_secret: Option<String>,
    pub totp_enabled: bool,
    pub totp_forced: bool,
    pub created_timestamp: i64,
    pub updated_timestamp: i64,
    #[serde(default)]
    pub oidc: Vec<OidcLink>,
    #[serde(default)]
    pub recovery_codes: Vec<RecoveryCode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OidcLink {
    pub provider_name: String,
    pub provider_user_id: String,
    pub created_timestamp: i64,
    pub updated_timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryCode {
    pub code: String,
    pub used: bool,
    pub created_timestamp: i64,
}

/// `manifest.json` inside the outer bundle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleManifest {
    pub format: String,
    pub scopes: Scopes,
    pub include_content: bool,
    pub source_instance_id: String,
    pub created_at: i64,
    /// Acting source admin; their workspace maps to the target token creator
    /// when accounts are not part of the rebuild.
    pub actor_id: String,
}

/// Result reported to the push caller / import response.
#[derive(Debug, Default, Serialize)]
pub struct RebuildReport {
    pub accounts: usize,
    pub workspaces: usize,
    pub nodes: usize,
    pub files: usize,
    pub permissions: usize,
    pub invitations: usize,
    pub skipped: Vec<String>,
}
