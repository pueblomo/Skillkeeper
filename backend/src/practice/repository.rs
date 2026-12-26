//! Every query is scoped by `owner_id`.

use serde::Serialize;
use sqlx::{FromRow, Result, SqliteConnection, SqlitePool};

#[derive(FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exercise {
    pub id: String,
    pub title: String,
    pub instructions: String,
    pub mode: String,
    pub duration_minutes: i64,
    pub difficulty: String,
    pub materials: String,
    pub success_criteria: String,
    pub status: String,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
    #[sqlx(skip)]
    pub competency_ids: Vec<String>,
}

pub struct ExerciseFields<'a> {
    pub title: &'a str,
    pub instructions: &'a str,
    pub mode: &'static str,
    pub duration_minutes: i64,
    pub difficulty: &'static str,
    pub materials: &'a str,
    pub success_criteria: &'a str,
    pub competency_ids: &'a [String],
}

pub enum Update {
    Done,
    /// The owner has the item, but it changed in a way that rules this write out.
    Stale,
    Missing,
}

/// `filter` is a status or `ALL`.
pub async fn exercises(pool: &SqlitePool, owner_id: &str, filter: &str) -> Result<Vec<Exercise>> {
    // Exercises first: after an edit in between, the old revision makes the next save a conflict.
    let mut exercises: Vec<Exercise> = sqlx::query_as(
        "SELECT id, title, instructions, mode, duration_minutes, difficulty, materials, \
         success_criteria, status, revision, created_at, updated_at FROM exercises \
         WHERE owner_id = ?1 AND (?2 = 'ALL' OR status = ?2) ORDER BY title, id",
    )
    .bind(owner_id)
    .bind(filter)
    .fetch_all(pool)
    .await?;
    let links: Vec<(String, String)> = sqlx::query_as(
        "SELECT exercise_id, competency_id FROM exercise_competencies WHERE owner_id = ? \
         ORDER BY competency_id",
    )
    .bind(owner_id)
    .fetch_all(pool)
    .await?;
    for exercise in &mut exercises {
        exercise.competency_ids = links
            .iter()
            .filter(|(exercise_id, _)| *exercise_id == exercise.id)
            .map(|(_, competency_id)| competency_id.clone())
            .collect();
    }
    Ok(exercises)
}

/// A competency the owner does not have fails with a foreign key violation and writes nothing.
pub async fn create(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    fields: &ExerciseFields<'_>,
    now: i64,
) -> Result<()> {
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "INSERT INTO exercises (id, owner_id, title, instructions, mode, duration_minutes, \
         difficulty, materials, success_criteria, status, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'ACTIVE', ?10, ?10)",
    )
    .bind(id)
    .bind(owner_id)
    .bind(fields.title)
    .bind(fields.instructions)
    .bind(fields.mode)
    .bind(fields.duration_minutes)
    .bind(fields.difficulty)
    .bind(fields.materials)
    .bind(fields.success_criteria)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    links_and_snapshot(&mut transaction, owner_id, id, fields.competency_ids).await?;
    transaction.commit().await
}

/// Replaces all fields and links. Fails like `create` for a competency the owner does not have.
pub async fn update(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    fields: &ExerciseFields<'_>,
    status: &str,
    revision: i64,
    now: i64,
) -> Result<Update> {
    let mut transaction = pool.begin().await?;
    // The write comes first, so it waits for the lock instead of failing after a read.
    let done = sqlx::query(
        "UPDATE exercises SET title = ?, instructions = ?, mode = ?, duration_minutes = ?, \
         difficulty = ?, materials = ?, success_criteria = ?, status = ?, updated_at = ?, \
         revision = revision + 1 WHERE id = ? AND owner_id = ? AND revision = ?",
    )
    .bind(fields.title)
    .bind(fields.instructions)
    .bind(fields.mode)
    .bind(fields.duration_minutes)
    .bind(fields.difficulty)
    .bind(fields.materials)
    .bind(fields.success_criteria)
    .bind(status)
    .bind(now)
    .bind(id)
    .bind(owner_id)
    .bind(revision)
    .execute(&mut *transaction)
    .await?;
    if done.rows_affected() == 0 {
        let exists = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM exercises WHERE id = ? AND owner_id = ?)",
        )
        .bind(id)
        .bind(owner_id)
        .fetch_one(&mut *transaction)
        .await?;
        return Ok(if exists {
            Update::Stale
        } else {
            Update::Missing
        });
    }
    sqlx::query("DELETE FROM exercise_competencies WHERE owner_id = ? AND exercise_id = ?")
        .bind(owner_id)
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    links_and_snapshot(&mut transaction, owner_id, id, fields.competency_ids).await?;
    transaction.commit().await?;
    Ok(Update::Done)
}

/// Links the competencies, then stores the exercise as it is now under its revision.
async fn links_and_snapshot(
    transaction: &mut SqliteConnection,
    owner_id: &str,
    id: &str,
    competency_ids: &[String],
) -> Result<()> {
    for competency_id in competency_ids {
        sqlx::query(
            "INSERT INTO exercise_competencies (owner_id, exercise_id, competency_id) \
             VALUES (?, ?, ?)",
        )
        .bind(owner_id)
        .bind(id)
        .bind(competency_id)
        .execute(&mut *transaction)
        .await?;
    }
    sqlx::query(
        "INSERT INTO exercise_revisions (owner_id, exercise_id, revision, snapshot, created_at) \
         SELECT owner_id, id, revision, json_object('title', title, 'instructions', instructions, \
         'mode', mode, 'durationMinutes', duration_minutes, 'difficulty', difficulty, \
         'materials', materials, 'successCriteria', success_criteria, 'status', status, \
         'competencyIds', json((SELECT json_group_array(competency_id ORDER BY competency_id) \
         FROM exercise_competencies WHERE owner_id = ?1 AND exercise_id = ?2))), updated_at \
         FROM exercises WHERE owner_id = ?1 AND id = ?2",
    )
    .bind(owner_id)
    .bind(id)
    .execute(&mut *transaction)
    .await?;
    Ok(())
}
