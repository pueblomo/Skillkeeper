//! Every query is scoped by `owner_id`.

use crate::{curriculum::repository::Update, database::LOCK};
use serde::Serialize;
use sqlx::{FromRow, Result, SqliteConnection, SqlitePool};

#[derive(FromRow, Serialize)]
pub struct Criterion {
    pub dimension: String,
    pub level: i64,
    pub description: String,
}

#[derive(FromRow, Serialize)]
pub struct Rubric {
    /// The type of the competency.
    #[serde(skip)]
    #[sqlx(rename = "type")]
    pub kind: String,
    pub version: i64,
    /// In the order they were saved: the index is the position.
    #[sqlx(skip)]
    pub criteria: Vec<Criterion>,
}

pub struct NewCriterion<'a> {
    pub dimension: &'static str,
    pub level: i64,
    pub description: &'a str,
}

/// `None` if the owner has no such competency. Call it inside a transaction, so version and
/// criteria belong together.
pub async fn rubric(
    connection: &mut SqliteConnection,
    owner_id: &str,
    competency_id: &str,
) -> Result<Option<Rubric>> {
    let found: Option<Rubric> = sqlx::query_as(
        "SELECT c.type, COALESCE(r.version, 0) AS version FROM competencies c \
         LEFT JOIN rubrics r ON r.owner_id = c.owner_id AND r.competency_id = c.id \
         WHERE c.owner_id = ? AND c.id = ?",
    )
    .bind(owner_id)
    .bind(competency_id)
    .fetch_optional(&mut *connection)
    .await?;
    let Some(mut rubric) = found else {
        return Ok(None);
    };
    rubric.criteria = sqlx::query_as(
        "SELECT dimension, level, description FROM rubric_criteria \
         WHERE owner_id = ? AND competency_id = ? ORDER BY position",
    )
    .bind(owner_id)
    .bind(competency_id)
    .fetch_all(connection)
    .await?;
    Ok(Some(rubric))
}

pub async fn replace_rubric(
    pool: &SqlitePool,
    owner_id: &str,
    competency_id: &str,
    criteria: &[NewCriterion<'_>],
    version: i64,
    now: i64,
) -> Result<Update> {
    let mut transaction = pool.begin_with(LOCK).await?;
    let Some(current) = rubric(&mut transaction, owner_id, competency_id).await? else {
        return Ok(Update::Missing);
    };
    if current.version != version {
        return Ok(Update::Stale);
    }
    sqlx::query(
        "INSERT INTO rubrics (competency_id, owner_id, version, updated_at) VALUES (?, ?, 1, ?) \
         ON CONFLICT (owner_id, competency_id) \
         DO UPDATE SET version = version + 1, updated_at = excluded.updated_at",
    )
    .bind(competency_id)
    .bind(owner_id)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("DELETE FROM rubric_criteria WHERE owner_id = ? AND competency_id = ?")
        .bind(owner_id)
        .bind(competency_id)
        .execute(&mut *transaction)
        .await?;
    for (position, criterion) in (0_i64..).zip(criteria) {
        sqlx::query(
            "INSERT INTO rubric_criteria (owner_id, competency_id, position, dimension, level, \
             description) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(owner_id)
        .bind(competency_id)
        .bind(position)
        .bind(criterion.dimension)
        .bind(criterion.level)
        .bind(criterion.description)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(Update::Done)
}
