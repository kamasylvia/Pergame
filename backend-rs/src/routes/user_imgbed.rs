//! Per-user image-host configuration (PicGo-compatible providers).

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::auth::AuthUser;
use crate::error::ApiError;
use crate::imgbed;
use crate::response::ApiOk;

#[derive(Debug, Deserialize)]
pub struct SaveBody {
    pub provider: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub config: Value,
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Deserialize)]
pub struct TestBody {
    pub provider: String,
    #[serde(default)]
    pub config: Value,
}

fn private_notes(row: Option<crate::repo::settings_stats::SettingsRow>) -> bool {
    row.and_then(|s| s.general.get("imgbedPrivate").and_then(Value::as_bool))
        .unwrap_or(false)
}

async fn view(state: &AppState, user_id: uuid::Uuid) -> Result<ApiOk<Value>, ApiError> {
    let row = imgbed::load_row_for_view(&state.db, user_id).await?;
    let settings = crate::repo::settings_stats::get_settings(&state.db, user_id)
        .await
        .ok()
        .flatten();
    let effective = imgbed::Imgbed::for_user(&state.db, user_id)
        .await
        .ok()
        .flatten()
        .is_some();
    let instance_fallback = imgbed::Imgbed::from_config().is_some();

    let (provider, enabled, config, configured, needs_resave) = match row {
        Some(row) => {
            let (masked, configured) = imgbed::mask_config(&row.provider, &row.config);
            (
                row.provider,
                row.enabled,
                masked,
                configured,
                row.needs_resave,
            )
        }
        None => (String::new(), true, json!({}), Vec::new(), false),
    };

    Ok(ApiOk::ok(json!({
        "provider": provider,
        "enabled": enabled,
        "config": config,
        "configured_secrets": configured,
        "private_notes": private_notes(settings),
        "effective": effective,
        "instance_fallback": instance_fallback,
        "needs_resave": needs_resave,
        "tested": imgbed::tested(&state.db, user_id).await.map_err(ApiError::from)?,
        "providers": imgbed::providers(),
    })))
}

/// GET /user/imgbed — current per-user provider, masked secrets, field schema.
pub async fn get_user_imgbed(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<ApiOk<Value>, ApiError> {
    view(&state, auth.user_id()).await
}

/// PUT /user/imgbed — save the selected provider. Blank password fields keep
/// the stored secret.
pub async fn save_user_imgbed(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<SaveBody>,
) -> Result<ApiOk<Value>, ApiError> {
    let known = imgbed::providers().iter().any(|p| p.id == body.provider);
    if !known {
        return Err(ApiError::BadRequest("unknown image-host provider".into()));
    }
    if !body.config.is_object() {
        return Err(ApiError::BadRequest("config must be an object".into()));
    }
    let existing = imgbed::load_row(&state.db, auth.user_id()).await?;
    let merged = imgbed::merge_secrets(
        &body.provider,
        &body.config,
        existing
            .as_ref()
            .filter(|row| row.provider == body.provider)
            .map(|row| &row.config),
    );
    if body.enabled {
        imgbed::Imgbed::from_user(&body.provider, &merged)?
            .ok_or_else(|| ApiError::BadRequest("image-host provider could not be built".into()))?;
    }
    imgbed::save_row(
        &state.db,
        auth.user_id(),
        &body.provider,
        body.enabled,
        &merged,
    )
    .await?;
    view(&state, auth.user_id()).await
}

/// DELETE /user/imgbed — remove the override and fall back to the instance.
pub async fn delete_user_imgbed(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<ApiOk<Value>, ApiError> {
    imgbed::delete_row(&state.db, auth.user_id()).await?;
    view(&state, auth.user_id()).await
}

/// POST /user/imgbed/test — uploads a 1×1 PNG through the draft config.
pub async fn test_user_imgbed(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<TestBody>,
) -> Result<ApiOk<Value>, ApiError> {
    let known = imgbed::providers().iter().any(|p| p.id == body.provider);
    if !known {
        return Err(ApiError::BadRequest("unknown image-host provider".into()));
    }
    let existing = imgbed::load_row(&state.db, auth.user_id()).await?;
    let merged = imgbed::merge_secrets(
        &body.provider,
        &body.config,
        existing
            .as_ref()
            .filter(|row| row.provider == body.provider)
            .map(|row| &row.config),
    );
    let bed = imgbed::Imgbed::from_user(&body.provider, &merged)?
        .ok_or_else(|| ApiError::BadRequest("image-host provider could not be built".into()))?;
    let filename = format!("pergame-test-{}.png", crate::types::new_id());
    let url = bed.upload(imgbed::TEST_PNG, &filename, "image/png").await?;
    let stamped = imgbed::mark_tested(&state.db, auth.user_id(), &body.provider)
        .await
        .map_err(ApiError::from)?;
    Ok(ApiOk::ok(json!({ "url": url, "tested": stamped })))
}
