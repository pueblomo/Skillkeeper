use super::{
    domain::{self, Kind, Status},
    repository::{self, FILES, Fields, Item},
};
use crate::{
    attachments::{Attachments, FileList},
    identity::Owner,
    practice,
    web::{ApiError, Created, INVALID, NOT_FOUND, now, random_hex},
};
use axum::{
    Extension, Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    middleware::map_response,
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::Deserialize;
use sqlx::SqlitePool;

/// A body of 10 000 characters, escaped, can exceed the identity limit.
const BODY_BYTES: usize = 128 * 1024;

type Db = State<SqlitePool>;
type User = Extension<Owner>;

const CONFLICT: ApiError = ApiError(StatusCode::CONFLICT, "conflict");

/// Owner-scoped routes: `identity::router` adds the session and CSRF check.
pub(crate) fn router(pool: SqlitePool, attachments: Attachments) -> Router {
    let items = Router::new()
        .route("/knowledge", get(items).post(create))
        .route("/knowledge/{id}", put(update))
        .layer(DefaultBodyLimit::max(BODY_BYTES))
        .layer(map_response(too_large_is_invalid))
        .with_state(pool);
    // No body limit here: `Attachments::receive` enforces its own.
    let files = Router::new()
        .route("/knowledge/{id}/files", get(files))
        // The file's name for an upload, the attachment's id for a removal.
        .route("/knowledge/{id}/files/{file}", post(add).delete(remove))
        .with_state(attachments);
    items.merge(files)
}

/// The size is one of the input limits, so it answers like the others.
async fn too_large_is_invalid(response: Response) -> Response {
    if response.status() == StatusCode::PAYLOAD_TOO_LARGE {
        return INVALID.into_response();
    }
    response
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewItem {
    kind: Kind,
    #[serde(default)]
    title: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    competency_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemChange {
    title: String,
    source: String,
    body: String,
    status: Status,
    tags: Vec<String>,
    competency_ids: Vec<String>,
    revision: i64,
}

/// The title and tags to store, if every field is within its limits.
fn checked<'a>(
    kind: Kind,
    title: &str,
    source: &str,
    body: &str,
    tags: &'a [String],
    competency_ids: &[String],
) -> Result<(String, Vec<&'a str>), ApiError> {
    if !domain::valid_source(kind, source)
        || !domain::valid_body(kind, body)
        || !practice::distinct(competency_ids)
    {
        return Err(INVALID);
    }
    let title = domain::title(kind, title, source).ok_or(INVALID)?;
    Ok((title, domain::tags(tags).ok_or(INVALID)?))
}

/// The composite foreign key rejects a competency the owner does not have.
fn write_error(error: sqlx::Error) -> ApiError {
    match error.as_database_error() {
        Some(cause) if cause.is_foreign_key_violation() => NOT_FOUND,
        _ => error.into(),
    }
}

async fn items(State(pool): Db, Extension(owner): User) -> Result<Json<Vec<Item>>, ApiError> {
    Ok(Json(repository::items(&pool, &owner.user_id).await?))
}

async fn create(
    State(pool): Db,
    Extension(owner): User,
    Json(new): Json<NewItem>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    let (title, tags) = checked(
        new.kind,
        &new.title,
        &new.source,
        &new.body,
        &new.tags,
        &new.competency_ids,
    )?;
    let fields = Fields {
        title: &title,
        source: &new.source,
        body: &new.body,
        status: Status::Inbox.as_str(),
        tags: &tags,
        competency_ids: &new.competency_ids,
    };
    let id = random_hex::<16>()?;
    let kind = new.kind.as_str();
    repository::create(&pool, &owner.user_id, &id, kind, &fields, now()?)
        .await
        .map_err(write_error)?;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

async fn update(
    State(pool): Db,
    Extension(owner): User,
    Path(id): Path<String>,
    Json(change): Json<ItemChange>,
) -> Result<StatusCode, ApiError> {
    // The limits depend on the kind, which never changes.
    let kind = repository::kind(&pool, &owner.user_id, &id)
        .await?
        .ok_or(NOT_FOUND)?;
    let kind = Kind::parse(&kind).ok_or_else(|| crate::web::internal("unknown stored kind"))?;
    let (title, tags) = checked(
        kind,
        &change.title,
        &change.source,
        &change.body,
        &change.tags,
        &change.competency_ids,
    )?;
    let fields = Fields {
        title: &title,
        source: &change.source,
        body: &change.body,
        status: change.status.as_str(),
        tags: &tags,
        competency_ids: &change.competency_ids,
    };
    let done = repository::update(&pool, &owner.user_id, &id, &fields, change.revision, now()?)
        .await
        .map_err(write_error)?;
    // There is no delete, so an item that was found above still exists.
    if done {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(CONFLICT)
    }
}

async fn require_item(attachments: &Attachments, owner_id: &str, id: &str) -> Result<(), ApiError> {
    repository::kind(&attachments.pool, owner_id, id)
        .await?
        .map(drop)
        .ok_or(NOT_FOUND)
}

async fn files(
    State(attachments): State<Attachments>,
    Extension(owner): User,
    Path(id): Path<String>,
) -> Result<Json<FileList>, ApiError> {
    require_item(&attachments, &owner.user_id, &id).await?;
    FILES.list(&attachments, &owner.user_id, &id).await
}

async fn add(
    State(attachments): State<Attachments>,
    Extension(owner): User,
    Path((id, name)): Path<(String, String)>,
    body: Body,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    require_item(&attachments, &owner.user_id, &id).await?;
    FILES
        .attach(attachments, owner.user_id, id, &name, body)
        .await
}

async fn remove(
    State(attachments): State<Attachments>,
    Extension(owner): User,
    Path((id, file)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    FILES.detach(attachments, owner.user_id, id, file).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_an_oversized_body_becomes_invalid_input() {
        let status = |from: StatusCode| async move {
            too_large_is_invalid(from.into_response()).await.status()
        };
        let large = status(StatusCode::PAYLOAD_TOO_LARGE).await;
        assert_eq!(large, StatusCode::BAD_REQUEST);
        let other = status(StatusCode::UNPROCESSABLE_ENTITY).await;
        assert_eq!(other, StatusCode::UNPROCESSABLE_ENTITY);
    }
}
