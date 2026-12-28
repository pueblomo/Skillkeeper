//! Every query is scoped by `owner_id`.

use super::store::Upload;
use sqlx::{FromRow, Result, SqliteConnection, SqlitePool};

#[derive(FromRow)]
pub(super) struct Attachment {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) media_type: String,
}

pub(crate) async fn record(
    connection: &mut SqliteConnection,
    owner_id: &str,
    upload: &Upload,
    now: i64,
) -> Result<()> {
    let byte_size = i64::try_from(upload.byte_size).map_err(|e| sqlx::Error::Encode(e.into()))?;
    sqlx::query(
        "INSERT INTO attachments (id, owner_id, name, media_type, byte_size, sha256, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&upload.id)
    .bind(owner_id)
    .bind(&upload.name)
    .bind(upload.media_type)
    .bind(byte_size)
    .bind(&upload.sha256)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}

/// Deletes the attachment unless something still refers to it. `true` if it is gone: the file has
/// to be removed after the commit.
pub(crate) async fn release(
    connection: &mut SqliteConnection,
    owner_id: &str,
    id: &str,
) -> Result<bool> {
    let deleted = sqlx::query("DELETE FROM attachments WHERE id = ? AND owner_id = ?")
        .bind(id)
        .bind(owner_id)
        .execute(connection)
        .await;
    match deleted {
        Ok(done) => Ok(done.rows_affected() > 0),
        Err(sqlx::Error::Database(cause)) if cause.is_foreign_key_violation() => Ok(false),
        Err(error) => Err(error),
    }
}

pub(super) async fn find(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
) -> Result<Option<Attachment>> {
    sqlx::query_as("SELECT id, name, media_type FROM attachments WHERE id = ? AND owner_id = ?")
        .bind(id)
        .bind(owner_id)
        .fetch_optional(pool)
        .await
}
