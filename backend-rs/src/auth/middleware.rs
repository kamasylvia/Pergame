//! `AuthUser` extractor: bearer API token (content paths only) or the
//! `Authorization` cookie JWT (HS256, Go middleware parity).
//!
//! An explicit bearer credential never falls back to the cookie: a bad token
//! is a 401 even if the browser also has a valid session.

use axum::Json;
use axum::extract::FromRequestParts;
use axum::http::StatusCode;
use axum::http::request::Parts;
use serde_json::json;

use uuid::Uuid;

use super::token;

#[derive(Debug, Clone)]
/// Authenticated identity, from an API token or the session cookie.
pub struct AuthUser {
    pub id: Uuid,
    pub role: i32,
}

impl AuthUser {
    /// The acting user's id.
    pub fn user_id(&self) -> Uuid {
        self.id
    }
}

fn error_response(status: StatusCode, message: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        status,
        Json(json!({
            "status": "error",
            "timestamp": super::service::now_ms(),
            "message": message,
        })),
    )
}

fn unauthorized(message: &str) -> (StatusCode, Json<serde_json::Value>) {
    error_response(StatusCode::UNAUTHORIZED, message)
}

impl axum::extract::OptionalFromRequestParts<crate::AppState> for AuthUser {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &crate::AppState,
    ) -> Result<Option<Self>, Self::Rejection> {
        // Infallible rejection => always Ok; invalid/missing credential = None.
        Ok(
            <Self as FromRequestParts<crate::AppState>>::from_request_parts(parts, state)
                .await
                .ok(),
        )
    }
}

impl FromRequestParts<crate::AppState> for AuthUser {
    type Rejection = (StatusCode, Json<serde_json::Value>);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &crate::AppState,
    ) -> Result<Self, Self::Rejection> {
        if let Some(presented) = token::bearer_header(&parts.headers) {
            if !presented.starts_with(token::TOKEN_PREFIX) {
                return Err(unauthorized("Bad access token."));
            }
            // A token is a content credential: account, admin, plugin and
            // token-management routes require the session cookie.
            if !token::token_path_allowed(&parts.method, parts.uri.path()) {
                return Err(error_response(
                    StatusCode::FORBIDDEN,
                    "API tokens cannot access this endpoint.",
                ));
            }
            return match token::resolve_token(&state.db, presented).await {
                Ok(Some(actor)) => {
                    token::touch_token(&state.db, actor.token_id).await;
                    Ok(AuthUser {
                        id: actor.user_id,
                        role: actor.role,
                    })
                }
                Ok(None) => Err(unauthorized("Bad access token.")),
                Err(error) => {
                    tracing::error!(error = %error, "api token lookup failed");
                    Err(error_response(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "internal error",
                    ))
                }
            };
        }

        let cookie_token = parts
            .headers
            .get(axum::http::header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|cookies| {
                cookies.split(';').find_map(|c| {
                    let c = c.trim();
                    c.strip_prefix("Authorization=")
                        .map(|v| v.trim().to_string())
                })
            });

        let Some(cookie_token) = cookie_token else {
            return Err(unauthorized("Bad access token."));
        };

        match super::jwt::verify_access_token(&cookie_token) {
            Ok((user_id, role)) => Ok(AuthUser { id: user_id, role }),
            Err(_) => Err(unauthorized("Bad access token.")),
        }
    }
}
