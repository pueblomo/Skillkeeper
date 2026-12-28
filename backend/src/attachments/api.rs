use super::{repository, store::Attachments};
use crate::{
    identity::Owner,
    web::{ApiError, NOT_FOUND, internal},
};
use axum::{
    Extension, Router,
    extract::{Path, Request, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
    routing::get,
};
use std::io::ErrorKind;
use tower_http::services::ServeFile;

/// Owner-scoped routes: `identity::router` adds the session check.
pub(crate) fn router(attachments: Attachments) -> Router {
    Router::new()
        .route("/attachments/{id}", get(download))
        .with_state(attachments)
}

/// Always as a download, so a disguised file never runs in the app's page.
fn disposition(name: &str) -> String {
    let encoded: String = name
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect();
    format!("attachment; filename*=UTF-8''{encoded}")
}

async fn download(
    State(attachments): State<Attachments>,
    Extension(owner): Extension<Owner>,
    Path(id): Path<String>,
    request: Request,
) -> Result<Response, ApiError> {
    let attachment = repository::find(&attachments.pool, &owner.user_id, &id)
        .await?
        .ok_or(NOT_FOUND)?;
    let mut response = ServeFile::new(attachments.path(&attachment.id))
        .try_call(request)
        .await
        .map_err(|error| {
            if error.kind() == ErrorKind::NotFound {
                eprintln!("The file of attachment {} is missing", attachment.id);
                NOT_FOUND
            } else {
                internal(error)
            }
        })?;
    if response.status().is_success() {
        let headers = response.headers_mut();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_str(&attachment.media_type).map_err(internal)?,
        );
        headers.insert(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_str(&disposition(&attachment.name)).map_err(internal)?,
        );
    }
    Ok(response.into_response())
}
