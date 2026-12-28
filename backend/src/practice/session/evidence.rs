//! The files a learner adds to a session.

use super::repository::{self, Evidence};
use crate::{
    attachments::{self, Attachments},
    practice::api::{User, write_error},
    web::{ApiError, Created, NOT_FOUND, internal, now},
};
use axum::{
    Extension, Json, Router,
    body::Body,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Serialize;

/// No body limit here: `Attachments::receive` enforces its own.
pub(super) fn router(attachments: Attachments) -> Router {
    Router::new()
        .route("/sessions/{id}/evidence", get(evidence))
        // The file's name for an upload, the attachment's id for a removal.
        .route("/sessions/{id}/evidence/{file}", post(add).delete(remove))
        .with_state(attachments)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EvidenceList {
    max_bytes: u64,
    extensions: Vec<&'static str>,
    items: Vec<Evidence>,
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
) -> Result<Json<EvidenceList>, ApiError> {
    require_session(&attachments, &owner.user_id, &id).await?;
    Ok(Json(EvidenceList {
        max_bytes: attachments.max_bytes,
        extensions: attachments::extensions(),
        items: repository::evidence(&attachments.pool, &owner.user_id, &id).await?,
    }))
}

async fn add(
    State(attachments): State<Attachments>,
    Extension(owner): User,
    Path((id, name)): Path<(String, String)>,
    body: Body,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    require_session(&attachments, &owner.user_id, &id).await?;
    let upload = attachments.receive(&name, body).await?;
    // Its own task: a client that disconnects between commit and `keep` must not cost the file.
    let created = tokio::spawn(async move {
        let mut transaction = attachments.pool.begin().await?;
        attachments::record(&mut transaction, &owner.user_id, &upload, now()?)
            .await
            .map_err(write_error)?;
        repository::link_evidence(&mut transaction, &owner.user_id, &id, &upload.id)
            .await
            .map_err(write_error)?;
        transaction.commit().await?;
        let created = Created {
            id: upload.id.clone(),
        };
        upload.keep();
        Ok::<_, ApiError>(created)
    })
    .await
    .map_err(internal)??;
    Ok((StatusCode::CREATED, Json(created)))
}

async fn remove(
    State(attachments): State<Attachments>,
    Extension(owner): User,
    Path((id, file)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    // Its own task: a client that disconnects after the commit must not leave the file behind.
    tokio::spawn(async move {
        let mut transaction = attachments.pool.begin().await?;
        if !repository::unlink_evidence(&mut transaction, &owner.user_id, &id, &file).await? {
            return Err(NOT_FOUND);
        }
        let released = attachments::release(&mut transaction, &owner.user_id, &file).await?;
        transaction.commit().await?;
        if released {
            attachments.remove(&file).await;
        }
        Ok(StatusCode::NO_CONTENT)
    })
    .await
    .map_err(internal)?
}
