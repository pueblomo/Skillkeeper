use super::{
    domain::{self, Difficulty, Mode, Status},
    repository::{self, Exercise, ExerciseFields, Update},
};
use crate::{
    identity::Owner,
    text,
    web::{ApiError, Created, INVALID, NOT_FOUND, now, random_hex},
};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, RawQuery, State},
    http::StatusCode,
    routing::{get, put},
};
use serde::Deserialize;
use sqlx::SqlitePool;

/// Three texts of 2000 characters can exceed the identity limit.
pub(super) const BODY_BYTES: usize = 64 * 1024;

pub(super) type Db = State<SqlitePool>;
pub(super) type User = Extension<Owner>;

const CONFLICT: ApiError = ApiError(StatusCode::CONFLICT, "conflict");

pub(super) fn router(pool: SqlitePool) -> Router {
    Router::new()
        .route("/exercises", get(exercises).post(create))
        .route("/exercises/{id}", put(update))
        .layer(DefaultBodyLimit::max(BODY_BYTES))
        .with_state(pool)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewExercise {
    title: String,
    #[serde(default)]
    instructions: String,
    mode: Mode,
    duration_minutes: i64,
    #[serde(default)]
    difficulty: Difficulty,
    #[serde(default)]
    materials: String,
    #[serde(default)]
    success_criteria: String,
    #[serde(default)]
    competency_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExerciseChange {
    title: String,
    instructions: String,
    mode: Mode,
    duration_minutes: i64,
    difficulty: Difficulty,
    materials: String,
    success_criteria: String,
    status: Status,
    revision: i64,
    competency_ids: Vec<String>,
}

/// The fields with a trimmed title, if all are within their limits.
fn checked(fields: ExerciseFields<'_>) -> Result<ExerciseFields<'_>, ApiError> {
    let texts = [
        fields.instructions,
        fields.materials,
        fields.success_criteria,
    ];
    if !texts.into_iter().all(text::valid_text)
        || !domain::valid_duration(fields.duration_minutes)
        || !domain::distinct(fields.competency_ids)
    {
        return Err(INVALID);
    }
    Ok(ExerciseFields {
        title: text::name(fields.title).ok_or(INVALID)?,
        ..fields
    })
}

/// The composite foreign key rejects a competency the owner does not have, the unique index a
/// second running session.
pub(super) fn write_error(error: sqlx::Error) -> ApiError {
    match error.as_database_error() {
        Some(cause) if cause.is_foreign_key_violation() => NOT_FOUND,
        Some(cause) if cause.is_unique_violation() => CONFLICT,
        _ => error.into(),
    }
}

pub(super) fn update_status(update: Update) -> Result<StatusCode, ApiError> {
    match update {
        Update::Done => Ok(StatusCode::NO_CONTENT),
        Update::Stale => Err(CONFLICT),
        Update::Missing => Err(NOT_FOUND),
    }
}

async fn exercises(
    State(pool): Db,
    Extension(owner): User,
    RawQuery(query): RawQuery,
) -> Result<Json<Vec<Exercise>>, ApiError> {
    let filter = domain::list_filter(query.as_deref()).ok_or(INVALID)?;
    Ok(Json(
        repository::exercises(&pool, &owner.user_id, filter).await?,
    ))
}

async fn create(
    State(pool): Db,
    Extension(owner): User,
    Json(new): Json<NewExercise>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    let fields = checked(ExerciseFields {
        title: &new.title,
        instructions: &new.instructions,
        mode: new.mode.as_str(),
        duration_minutes: new.duration_minutes,
        difficulty: new.difficulty.as_str(),
        materials: &new.materials,
        success_criteria: &new.success_criteria,
        competency_ids: &new.competency_ids,
    })?;
    let id = random_hex::<16>()?;
    repository::create(&pool, &owner.user_id, &id, &fields, now()?)
        .await
        .map_err(write_error)?;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

async fn update(
    State(pool): Db,
    Extension(owner): User,
    Path(id): Path<String>,
    Json(change): Json<ExerciseChange>,
) -> Result<StatusCode, ApiError> {
    let fields = checked(ExerciseFields {
        title: &change.title,
        instructions: &change.instructions,
        mode: change.mode.as_str(),
        duration_minutes: change.duration_minutes,
        difficulty: change.difficulty.as_str(),
        materials: &change.materials,
        success_criteria: &change.success_criteria,
        competency_ids: &change.competency_ids,
    })?;
    let status = change.status.as_str();
    repository::update(
        &pool,
        &owner.user_id,
        &id,
        &fields,
        status,
        change.revision,
        now()?,
    )
    .await
    .map_err(write_error)
    .and_then(update_status)
}
