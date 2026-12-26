use super::{
    domain::{self, CompetencyType, Dimension, Priority, Status},
    repository::{self, CompetencyFields, GraphEdit, NewEdge, SkillFields, Update},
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
    routing::{delete, get, post, put},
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
        .route("/skills", get(skills).post(create_skill))
        .route("/skills/{id}", put(update_skill))
        .route("/skills/{id}/competencies", post(link))
        .route("/skills/{id}/competencies/{competency_id}", delete(unlink))
        .route("/competencies", get(competencies).post(create_competency))
        .route("/competencies/{id}", put(update_competency))
        .route("/graph", get(graph))
        .route("/competencies/{id}/prerequisites", post(add_prerequisite))
        .route(
            "/competencies/{id}/prerequisites/{prerequisite_id}",
            delete(remove_prerequisite),
        )
        .layer(DefaultBodyLimit::max(BODY_BYTES))
        .with_state(pool)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewSkill {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    target_description: String,
    #[serde(default)]
    priority: Priority,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SkillChange {
    name: String,
    description: String,
    target_description: String,
    priority: Priority,
    status: Status,
    revision: i64,
}

#[derive(Deserialize)]
struct NewCompetency {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(rename = "type")]
    kind: CompetencyType,
}

#[derive(Deserialize)]
struct CompetencyChange {
    name: String,
    description: String,
    #[serde(rename = "type")]
    kind: CompetencyType,
    status: Status,
    revision: i64,
}

fn skill_fields<'a>(
    name: &'a str,
    description: &'a str,
    target_description: &'a str,
    priority: Priority,
) -> Result<SkillFields<'a>, ApiError> {
    if !text::valid_text(description) || !text::valid_text(target_description) {
        return Err(INVALID);
    }
    Ok(SkillFields {
        name: text::name(name).ok_or(INVALID)?,
        description,
        target_description,
        priority: priority.as_str(),
    })
}

fn competency_fields<'a>(
    name: &'a str,
    description: &'a str,
    kind: CompetencyType,
) -> Result<CompetencyFields<'a>, ApiError> {
    if !text::valid_text(description) {
        return Err(INVALID);
    }
    Ok(CompetencyFields {
        name: text::name(name).ok_or(INVALID)?,
        description,
        kind: kind.as_str(),
    })
}

fn updated(update: Update) -> Result<StatusCode, ApiError> {
    match update {
        Update::Done => Ok(StatusCode::NO_CONTENT),
        Update::Stale => Err(ApiError(StatusCode::CONFLICT, "conflict")),
        Update::Missing => Err(NOT_FOUND),
    }
}

async fn skills(
    State(pool): Db,
    Extension(owner): User,
    RawQuery(query): RawQuery,
) -> Result<Json<Vec<repository::Skill>>, ApiError> {
    let filter = domain::list_filter(query.as_deref()).ok_or(INVALID)?;
    Ok(Json(
        repository::skills(&pool, &owner.user_id, filter).await?,
    ))
}

async fn competencies(
    State(pool): Db,
    Extension(owner): User,
    RawQuery(query): RawQuery,
) -> Result<Json<Vec<repository::Competency>>, ApiError> {
    let filter = domain::list_filter(query.as_deref()).ok_or(INVALID)?;
    Ok(Json(
        repository::competencies(&pool, &owner.user_id, filter).await?,
    ))
}

async fn create_skill(
    State(pool): Db,
    Extension(owner): User,
    Json(new): Json<NewSkill>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    let fields = skill_fields(
        &new.name,
        &new.description,
        &new.target_description,
        new.priority,
    )?;
    let id = random_hex::<16>()?;
    repository::create_skill(&pool, &owner.user_id, &id, &fields, now()?).await?;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

async fn create_competency(
    State(pool): Db,
    Extension(owner): User,
    Json(new): Json<NewCompetency>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    let fields = competency_fields(&new.name, &new.description, new.kind)?;
    let id = random_hex::<16>()?;
    repository::create_competency(&pool, &owner.user_id, &id, &fields, now()?).await?;
    Ok((StatusCode::CREATED, Json(Created { id })))
}

async fn update_skill(
    State(pool): Db,
    Extension(owner): User,
    Path(id): Path<String>,
    Json(change): Json<SkillChange>,
) -> Result<StatusCode, ApiError> {
    let fields = skill_fields(
        &change.name,
        &change.description,
        &change.target_description,
        change.priority,
    )?;
    let status = change.status.as_str();
    updated(
        repository::update_skill(
            &pool,
            &owner.user_id,
            &id,
            &fields,
            status,
            change.revision,
            now()?,
        )
        .await?,
    )
}

async fn update_competency(
    State(pool): Db,
    Extension(owner): User,
    Path(id): Path<String>,
    Json(change): Json<CompetencyChange>,
) -> Result<StatusCode, ApiError> {
    let fields = competency_fields(&change.name, &change.description, change.kind)?;
    let status = change.status.as_str();
    updated(
        repository::update_competency(
            &pool,
            &owner.user_id,
            &id,
            &fields,
            status,
            change.revision,
            now()?,
        )
        .await?,
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Membership {
    competency_id: String,
}

async fn link(
    State(pool): Db,
    Extension(owner): User,
    Path(skill_id): Path<String>,
    Json(member): Json<Membership>,
) -> Result<StatusCode, ApiError> {
    let linked = repository::link(
        &pool,
        &owner.user_id,
        &skill_id,
        &member.competency_id,
        now()?,
    )
    .await;
    match linked {
        Ok(true) => Ok(StatusCode::NO_CONTENT),
        Ok(false) => Err(NOT_FOUND),
        Err(error)
            if error
                .as_database_error()
                .is_some_and(|cause| cause.is_unique_violation()) =>
        {
            Err(ApiError(StatusCode::CONFLICT, "duplicate"))
        }
        Err(error) => Err(error.into()),
    }
}

async fn unlink(
    State(pool): Db,
    Extension(owner): User,
    Path((skill_id, competency_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    if repository::unlink(&pool, &owner.user_id, &skill_id, &competency_id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(NOT_FOUND)
    }
}

fn edited(edit: GraphEdit) -> Result<StatusCode, ApiError> {
    match edit {
        GraphEdit::Done => Ok(StatusCode::NO_CONTENT),
        GraphEdit::Missing => Err(NOT_FOUND),
        GraphEdit::Duplicate => Err(ApiError(StatusCode::CONFLICT, "duplicate")),
        GraphEdit::Stale => Err(ApiError(StatusCode::CONFLICT, "conflict")),
        GraphEdit::Cycle => Err(ApiError(StatusCode::CONFLICT, "cycle")),
    }
}

async fn graph(
    State(pool): Db,
    Extension(owner): User,
) -> Result<Json<repository::Graph>, ApiError> {
    Ok(Json(repository::graph(&pool, &owner.user_id).await?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewPrerequisite {
    prerequisite_id: String,
    graph_revision: i64,
    required_dimension: Option<Dimension>,
    recommended_level: Option<i64>,
}

async fn add_prerequisite(
    State(pool): Db,
    Extension(owner): User,
    Path(id): Path<String>,
    Json(new): Json<NewPrerequisite>,
) -> Result<StatusCode, ApiError> {
    if !domain::valid_recommendation(new.required_dimension, new.recommended_level) {
        return Err(INVALID);
    }
    let edge = NewEdge {
        competency_id: &id,
        prerequisite_id: &new.prerequisite_id,
        required_dimension: new.required_dimension.map(Dimension::as_str),
        recommended_level: new.recommended_level,
    };
    edited(
        repository::add_prerequisite(&pool, &owner.user_id, &edge, new.graph_revision, now()?)
            .await?,
    )
}

async fn remove_prerequisite(
    State(pool): Db,
    Extension(owner): User,
    Path((id, prerequisite_id)): Path<(String, String)>,
    RawQuery(query): RawQuery,
) -> Result<StatusCode, ApiError> {
    let revision = domain::graph_revision(query.as_deref()).ok_or(INVALID)?;
    edited(
        repository::remove_prerequisite(&pool, &owner.user_id, &id, &prerequisite_id, revision)
            .await?,
    )
}
