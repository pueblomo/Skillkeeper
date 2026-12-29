//! The files a learner adds to a session.

use super::repository::{self, EVIDENCE};
use crate::{
    attachments::{Attachments, FileList},
    practice::api::User,
    web::{ApiError, Created, NOT_FOUND},
};
use axum::{
    Extension, Json, Router,
    body::Body,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};

/// No body limit here: `Attachments::receive` enforces its own.
pub(super) fn router(attachments: Attachments) -> Router {
    Router::new()
        .route("/sessions/{id}/evidence", get(evidence))
        // The file's name for an upload, the attachment's id for a removal.
        .route("/sessions/{id}/evidence/{file}", post(add).delete(remove))
        .with_state(attachments)
}

async fn require_session(
    attachments: &Attachments,
    owner_id: &str,
    id: &str,
) -> Result<(), ApiError> {
    if repository::exists(&attachments.pool, owner_id, id).await? {
        Ok(())
    } else {
        Err(NOT_FOUND)
    }
}

async fn evidence(
    State(attachments): State<Attachments>,
    Extension(owner): User,
    Path(id): Path<String>,
) -> Result<Json<FileList>, ApiError> {
    require_session(&attachments, &owner.user_id, &id).await?;
    EVIDENCE.list(&attachments, &owner.user_id, &id).await
}

async fn add(
    State(attachments): State<Attachments>,
    Extension(owner): User,
    Path((id, name)): Path<(String, String)>,
    body: Body,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    require_session(&attachments, &owner.user_id, &id).await?;
    EVIDENCE
        .attach(attachments, owner.user_id, id, &name, body)
        .await
}

async fn remove(
    State(attachments): State<Attachments>,
    Extension(owner): User,
    Path((id, file)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    EVIDENCE.detach(attachments, owner.user_id, id, file).await
}
