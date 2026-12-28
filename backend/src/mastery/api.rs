use super::{
    domain,
    repository::{self, Confirm, Mastery, NewAssessment},
};
use crate::{
    curriculum::Dimension,
    identity::Owner,
    text,
    web::{ApiError, Created, INVALID, NOT_FOUND, now, random_hex},
};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    routing::get,
};
use serde::Deserialize;
use sqlx::SqlitePool;

/// Two texts of 2000 characters can exceed the identity limit.
const BODY_BYTES: usize = 64 * 1024;

type Db = State<SqlitePool>;
type User = Extension<Owner>;

/// Owner-scoped routes: `identity::router` adds the session and CSRF check.
pub(crate) fn router(pool: SqlitePool) -> Router {
    Router::new()
        .route(
            "/competencies/{id}/assessments",
            get(assessments).post(confirm),
        )
        .layer(DefaultBodyLimit::max(BODY_BYTES))
        .with_state(pool)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssessmentInput {
    dimension: Dimension,
    level: i64,
    rubric_version: i64,
    revision: i64,
    confirmed: bool,
    #[serde(default)]
    met_criteria: Vec<i64>,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    evidence: String,
}

async fn assessments(
    State(pool): Db,
    Extension(owner): User,
    Path(id): Path<String>,
) -> Result<Json<Mastery>, ApiError> {
    repository::history(&pool, &owner.user_id, &id)
        .await?
        .map(Json)
        .ok_or(NOT_FOUND)
}

async fn confirm(
    State(pool): Db,
    Extension(owner): User,
    Path(competency_id): Path<String>,
    Json(new): Json<AssessmentInput>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    if !domain::valid_level(new.level)
        || !new.confirmed
        || !text::valid_text(&new.notes)
        || !text::valid_text(&new.evidence)
    {
        return Err(INVALID);
    }
    let id = random_hex::<16>()?;
    let assessment = NewAssessment {
        id: &id,
        competency_id: &competency_id,
        dimension: new.dimension.as_str(),
        level: new.level,
        rubric_version: new.rubric_version,
        revision: new.revision,
        met: &new.met_criteria,
        notes: &new.notes,
        evidence: &new.evidence,
    };
    match repository::confirm(&pool, &owner.user_id, &assessment, now()?).await? {
        Confirm::Done => Ok((StatusCode::CREATED, Json(Created { id }))),
        Confirm::Missing => Err(NOT_FOUND),
        Confirm::Stale => Err(ApiError(StatusCode::CONFLICT, "conflict")),
        Confirm::Invalid => Err(INVALID),
    }
}
