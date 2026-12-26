use super::repository::{self, Session};
use crate::{
    practice::{
        api::{BODY_BYTES, Db, User, update_status, write_error},
        domain::{self, Mode, Outcome},
    },
    text,
    web::{ApiError, Created, INVALID, NOT_FOUND, now, random_hex},
};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use sqlx::SqlitePool;

pub(in crate::practice) fn router(pool: SqlitePool) -> Router {
    Router::new()
        .route("/sessions", get(sessions).post(start))
        .route("/sessions/{id}/complete", post(complete))
        .route("/sessions/{id}/abandon", post(abandon))
        .layer(DefaultBodyLimit::max(BODY_BYTES))
        .with_state(pool)
}

/// An exercise brings its own mode and competencies.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewSession {
    exercise_id: Option<String>,
    mode: Option<Mode>,
    competency_ids: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Completion {
    duration_minutes: i64,
    outcome: Option<Outcome>,
    #[serde(default)]
    reflection: String,
}

async fn sessions(State(pool): Db, Extension(owner): User) -> Result<Json<Vec<Session>>, ApiError> {
    Ok(Json(
        repository::sessions(&pool, &owner.user_id, now()?).await?,
    ))
}

async fn start(
    State(pool): Db,
    Extension(owner): User,
    Json(new): Json<NewSession>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    let id = random_hex::<16>()?;
    if let Some(exercise_id) = new.exercise_id {
        if new.mode.is_some() || new.competency_ids.is_some() {
            return Err(INVALID);
        }
        let started = repository::start_exercise(&pool, &owner.user_id, &id, &exercise_id, now()?)
            .await
            .map_err(write_error)?;
        if !started {
            return Err(NOT_FOUND);
        }
    } else {
        let mode = new.mode.unwrap_or(Mode::Practice).as_str();
        let competency_ids = new.competency_ids.unwrap_or_default();
        if !domain::distinct(&competency_ids) {
            return Err(INVALID);
        }
        repository::start_free(&pool, &owner.user_id, &id, mode, &competency_ids, now()?)
            .await
            .map_err(write_error)?;
    }
    Ok((StatusCode::CREATED, Json(Created { id })))
}

async fn complete(
    State(pool): Db,
    Extension(owner): User,
    Path(id): Path<String>,
    Json(completion): Json<Completion>,
) -> Result<StatusCode, ApiError> {
    if !domain::valid_duration(completion.duration_minutes)
        || !text::valid_text(&completion.reflection)
    {
        return Err(INVALID);
    }
    let update = repository::complete(
        &pool,
        &owner.user_id,
        &id,
        completion.duration_minutes,
        completion.outcome.map(Outcome::as_str),
        &completion.reflection,
        now()?,
    )
    .await?;
    update_status(update)
}

async fn abandon(
    State(pool): Db,
    Extension(owner): User,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    update_status(repository::abandon(&pool, &owner.user_id, &id, now()?).await?)
}
