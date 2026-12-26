//! What the HTTP modules share: the error shapes, the id of a created item, the clock and random ids.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use std::{
    fmt::Display,
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) struct ApiError(pub(crate) StatusCode, pub(crate) &'static str);

pub(crate) const INVALID: ApiError = ApiError(StatusCode::BAD_REQUEST, "invalid_input");
pub(crate) const NOT_FOUND: ApiError = ApiError(StatusCode::NOT_FOUND, "not_found");

/// The body of a 201 response.
#[derive(Serialize)]
pub(crate) struct Created {
    pub(crate) id: String,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct Body {
            error: &'static str,
        }
        (self.0, Json(Body { error: self.1 })).into_response()
    }
}

/// Log the cause, never request data, and tell the client nothing.
pub(crate) fn internal(error: impl Display) -> ApiError {
    eprintln!("Request failed: {error}");
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, "internal")
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        internal(error)
    }
}

pub(crate) fn now() -> Result<i64, ApiError> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(internal)?;
    i64::try_from(elapsed.as_secs()).map_err(internal)
}

pub(crate) fn random_hex<const BYTES: usize>() -> Result<String, ApiError> {
    let mut bytes = [0; BYTES];
    getrandom::fill(&mut bytes).map_err(internal)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
