//! Files linked to a parent through a module's own link table. The caller checks that the parent
//! belongs to the owner before it lists or attaches.

use super::{
    domain::extensions,
    repository::{record, release},
    store::Attachments,
};
use crate::web::{ApiError, Created, NOT_FOUND, internal, now};
use axum::{Json, body::Body, http::StatusCode};
use serde::Serialize;
use sqlx::FromRow;

/// A module's statements on its link table. `list` binds owner and parent and selects
/// `id, name, media_type, byte_size, created_at`; `insert` and `delete` bind owner, parent and
/// attachment.
#[derive(Clone, Copy)]
pub(crate) struct Links {
    pub(crate) list: &'static str,
    pub(crate) insert: &'static str,
    pub(crate) delete: &'static str,
}

#[derive(FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileEntry {
    id: String,
    name: String,
    media_type: String,
    byte_size: i64,
    created_at: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileList {
    max_bytes: u64,
    extensions: Vec<&'static str>,
    items: Vec<FileEntry>,
}

impl Links {
    pub(crate) async fn list(
        self,
        attachments: &Attachments,
        owner_id: &str,
        parent: &str,
    ) -> Result<Json<FileList>, ApiError> {
        let items = sqlx::query_as(self.list)
            .bind(owner_id)
            .bind(parent)
            .fetch_all(&attachments.pool)
            .await?;
        Ok(Json(FileList {
            max_bytes: attachments.max_bytes,
            extensions: extensions(),
            items,
        }))
    }

    pub(crate) async fn attach(
        self,
        attachments: Attachments,
        owner_id: String,
        parent: String,
        name: &str,
        body: Body,
    ) -> Result<(StatusCode, Json<Created>), ApiError> {
        let upload = attachments.receive(name, body).await?;
        // Its own task: a client that disconnects between commit and `keep` must not cost the file.
        let created = tokio::spawn(async move {
            let mut transaction = attachments.pool.begin().await?;
            record(&mut transaction, &owner_id, &upload, now()?)
                .await
                .map_err(link_error)?;
            sqlx::query(self.insert)
                .bind(&owner_id)
                .bind(&parent)
                .bind(&upload.id)
                .execute(&mut *transaction)
                .await
                .map_err(link_error)?;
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

    pub(crate) async fn detach(
        self,
        attachments: Attachments,
        owner_id: String,
        parent: String,
        file: String,
    ) -> Result<StatusCode, ApiError> {
        // Its own task: a client that disconnects after the commit must not leave the file behind.
        tokio::spawn(async move {
            let mut transaction = attachments.pool.begin().await?;
            let unlinked = sqlx::query(self.delete)
                .bind(&owner_id)
                .bind(&parent)
                .bind(&file)
                .execute(&mut *transaction)
                .await?;
            if unlinked.rows_affected() == 0 {
                return Err(NOT_FOUND);
            }
            let released = release(&mut transaction, &owner_id, &file).await?;
            transaction.commit().await?;
            if released {
                attachments.remove(&file).await;
            }
            Ok(StatusCode::NO_CONTENT)
        })
        .await
        .map_err(internal)?
    }
}

/// A parent the owner does not have fails with a foreign key violation.
fn link_error(error: sqlx::Error) -> ApiError {
    match error.as_database_error() {
        Some(cause) if cause.is_foreign_key_violation() => NOT_FOUND,
        _ => error.into(),
    }
}
