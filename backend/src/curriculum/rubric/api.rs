use super::repository::{self, NewCriterion, Rubric};
use crate::{
    curriculum::{
        api::{BODY_BYTES, Db, User, updated},
        domain::{self, Dimension},
    },
    web::{ApiError, INVALID, NOT_FOUND, now},
};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    routing::get,
};
use serde::Deserialize;
use sqlx::SqlitePool;

pub(in crate::curriculum) fn router(pool: SqlitePool) -> Router {
    Router::new()
        .route("/competencies/{id}/rubric", get(rubric).put(replace))
        .layer(DefaultBodyLimit::max(BODY_BYTES))
        .with_state(pool)
}

#[derive(Deserialize)]
struct RubricChange {
    version: i64,
    criteria: Vec<CriterionInput>,
}

#[derive(Deserialize)]
struct CriterionInput {
    dimension: Dimension,
    level: i64,
    description: String,
}

async fn rubric(
    State(pool): Db,
    Extension(owner): User,
    Path(id): Path<String>,
) -> Result<Json<Rubric>, ApiError> {
    // One transaction, so the version belongs to the criteria.
    let mut transaction = pool.begin().await?;
    let rubric = repository::rubric(&mut transaction, &owner.user_id, &id).await?;
    transaction.commit().await?;
    rubric.map(Json).ok_or(NOT_FOUND)
}

async fn replace(
    State(pool): Db,
    Extension(owner): User,
    Path(id): Path<String>,
    Json(change): Json<RubricChange>,
) -> Result<StatusCode, ApiError> {
    if change.criteria.len() > domain::MAX_CRITERIA {
        return Err(INVALID);
    }
    let criteria = change
        .criteria
        .iter()
        .map(|new| {
            Some(NewCriterion {
                dimension: new.dimension.as_str(),
                level: new.level,
                description: domain::criterion(new.level, &new.description)?,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(INVALID)?;
    updated(
        repository::replace_rubric(
            &pool,
            &owner.user_id,
            &id,
            &criteria,
            change.version,
            now()?,
        )
        .await?,
    )
}
