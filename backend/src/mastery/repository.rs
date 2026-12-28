//! Every query is scoped by `owner_id`. Assessments are only added, never changed or deleted.

use super::domain;
use crate::{curriculum, database::LOCK};
use serde::Serialize;
use sqlx::{FromRow, Result, SqlitePool};

/// A criterion as it was when assessed.
#[derive(FromRow, Serialize)]
pub struct Criterion {
    #[serde(skip)]
    pub assessment_id: String,
    pub level: i64,
    pub description: String,
    pub met: bool,
}

#[derive(FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub id: String,
    pub revision: i64,
    pub dimension: String,
    pub level: i64,
    pub rubric_version: i64,
    pub notes: String,
    pub evidence: String,
    pub created_at: i64,
    #[sqlx(skip)]
    pub criteria: Vec<Criterion>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mastery {
    /// The number of assessments. A new one names the revision it is based on.
    pub revision: i64,
    pub understanding_level: Option<i64>,
    pub application_level: Option<i64>,
    /// Newest first.
    pub assessments: Vec<Assessment>,
}

pub struct NewAssessment<'a> {
    pub id: &'a str,
    pub competency_id: &'a str,
    pub dimension: &'static str,
    pub level: i64,
    pub rubric_version: i64,
    pub revision: i64,
    /// Positions in the rubric.
    pub met: &'a [i64],
    pub notes: &'a str,
    pub evidence: &'a str,
}

pub enum Confirm {
    Done,
    Missing,
    /// The rubric or the history changed since.
    Stale,
    /// The dimension does not fit the type, or a met criterion does not fit the dimension.
    Invalid,
}

/// `None` if the owner has no such competency.
// shortcut: returns the whole history, add paging when Journey needs it or lists get slow
pub async fn history(
    pool: &SqlitePool,
    owner_id: &str,
    competency_id: &str,
) -> Result<Option<Mastery>> {
    let mut transaction = pool.begin().await?;
    if curriculum::rubric(&mut transaction, owner_id, competency_id)
        .await?
        .is_none()
    {
        return Ok(None);
    }
    let mut assessments: Vec<Assessment> = sqlx::query_as(
        "SELECT id, revision, dimension, level, rubric_version, notes, evidence, created_at \
         FROM assessments WHERE owner_id = ? AND competency_id = ? ORDER BY revision DESC",
    )
    .bind(owner_id)
    .bind(competency_id)
    .fetch_all(&mut *transaction)
    .await?;
    let criteria: Vec<Criterion> = sqlx::query_as(
        "SELECT c.assessment_id, c.level, c.description, c.met FROM assessments a \
         JOIN assessment_criteria c ON c.owner_id = a.owner_id AND c.assessment_id = a.id \
         WHERE a.owner_id = ? AND a.competency_id = ? ORDER BY a.revision DESC, c.position",
    )
    .bind(owner_id)
    .bind(competency_id)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;

    // Both lists have the same order.
    let mut criteria = criteria.into_iter().peekable();
    for assessment in &mut assessments {
        while let Some(criterion) = criteria.next_if(|next| next.assessment_id == assessment.id) {
            assessment.criteria.push(criterion);
        }
    }
    let current = |dimension| {
        let levels = assessments
            .iter()
            .map(|assessment| (assessment.dimension.as_str(), assessment.level));
        domain::current(levels, dimension)
    };
    Ok(Some(Mastery {
        revision: assessments.first().map_or(0, |newest| newest.revision),
        understanding_level: current("UNDERSTANDING"),
        application_level: current("APPLICATION"),
        assessments,
    }))
}

/// Stores the assessment with a copy of the criteria of its dimension, and writes its event.
pub async fn confirm(
    pool: &SqlitePool,
    owner_id: &str,
    new: &NewAssessment<'_>,
    now: i64,
) -> Result<Confirm> {
    let mut transaction = pool.begin_with(LOCK).await?;
    let Some(rubric) = curriculum::rubric(&mut transaction, owner_id, new.competency_id).await?
    else {
        return Ok(Confirm::Missing);
    };
    let revision: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(revision), 0) FROM assessments \
         WHERE owner_id = ? AND competency_id = ?",
    )
    .bind(owner_id)
    .bind(new.competency_id)
    .fetch_one(&mut *transaction)
    .await?;
    if rubric.version != new.rubric_version || revision != new.revision {
        return Ok(Confirm::Stale);
    }
    let criteria: Vec<_> = (0_i64..)
        .zip(&rubric.criteria)
        .filter(|(_, criterion)| criterion.dimension == new.dimension)
        .collect();
    let positions: Vec<i64> = criteria.iter().map(|(position, _)| *position).collect();
    if !domain::assessable(&rubric.kind, new.dimension) || !domain::valid_met(new.met, &positions) {
        return Ok(Confirm::Invalid);
    }
    sqlx::query(
        "INSERT INTO assessments (id, owner_id, competency_id, revision, dimension, level, \
         rubric_version, notes, evidence, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(new.id)
    .bind(owner_id)
    .bind(new.competency_id)
    .bind(revision + 1)
    .bind(new.dimension)
    .bind(new.level)
    .bind(new.rubric_version)
    .bind(new.notes)
    .bind(new.evidence)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    for (position, criterion) in criteria {
        sqlx::query(
            "INSERT INTO assessment_criteria (owner_id, assessment_id, position, level, \
             description, met) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(owner_id)
        .bind(new.id)
        .bind(position)
        .bind(criterion.level)
        .bind(&criterion.description)
        .bind(new.met.contains(&position))
        .execute(&mut *transaction)
        .await?;
    }
    sqlx::query(
        "INSERT INTO outbox_events (owner_id, type, subject_id, created_at) \
         VALUES (?, 'AssessmentCompleted', ?, ?)",
    )
    .bind(owner_id)
    .bind(new.id)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Confirm::Done)
}
