//! Every query is scoped by `owner_id`. Each transaction writes first, so it waits for the lock
//! instead of failing after a read.

use crate::practice::repository::Update;
use serde::Serialize;
use sqlx::{FromRow, Result, SqliteConnection, SqlitePool};

/// The exercise fields come from the revision the session started with.
#[derive(FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub status: String,
    pub mode: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub elapsed_seconds: i64,
    pub duration_minutes: Option<i64>,
    pub outcome: Option<String>,
    pub reflection: String,
    pub exercise_id: Option<String>,
    pub title: Option<String>,
    pub instructions: String,
    pub materials: String,
    pub success_criteria: String,
    pub planned_minutes: Option<i64>,
    pub difficulty: Option<String>,
    pub evidence_count: i64,
    #[sqlx(skip)]
    pub competency_ids: Vec<String>,
}

/// Newest first.
// shortcut: returns the whole history, add paging when Journey needs it or lists get slow
pub async fn sessions(pool: &SqlitePool, owner_id: &str, now: i64) -> Result<Vec<Session>> {
    let mut sessions: Vec<Session> = sqlx::query_as(
        "SELECT s.id, s.status, s.mode, s.started_at, s.ended_at, \
         MAX(0, COALESCE(s.ended_at, ?2) - s.started_at) AS elapsed_seconds, \
         s.duration_minutes, s.outcome, s.reflection, s.exercise_id, \
         r.snapshot ->> '$.title' AS title, \
         COALESCE(r.snapshot ->> '$.instructions', '') AS instructions, \
         COALESCE(r.snapshot ->> '$.materials', '') AS materials, \
         COALESCE(r.snapshot ->> '$.successCriteria', '') AS success_criteria, \
         r.snapshot ->> '$.durationMinutes' AS planned_minutes, \
         r.snapshot ->> '$.difficulty' AS difficulty, \
         (SELECT COUNT(*) FROM learning_session_evidence e \
         WHERE e.owner_id = s.owner_id AND e.session_id = s.id) AS evidence_count \
         FROM learning_sessions s LEFT JOIN exercise_revisions r \
         ON r.owner_id = s.owner_id AND r.exercise_id = s.exercise_id \
         AND r.revision = s.exercise_revision \
         WHERE s.owner_id = ?1 ORDER BY s.started_at DESC, s.id",
    )
    .bind(owner_id)
    .bind(now)
    .fetch_all(pool)
    .await?;
    let links: Vec<(String, String)> = sqlx::query_as(
        "SELECT session_id, competency_id FROM learning_session_competencies WHERE owner_id = ? \
         ORDER BY competency_id",
    )
    .bind(owner_id)
    .fetch_all(pool)
    .await?;
    for session in &mut sessions {
        session.competency_ids = links
            .iter()
            .filter(|(session_id, _)| *session_id == session.id)
            .map(|(_, competency_id)| competency_id.clone())
            .collect();
    }
    Ok(sessions)
}

/// Takes mode, competencies and revision from the exercise. `false` if the owner has no such
/// active exercise. A second running session fails with a unique violation.
pub async fn start_exercise(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    exercise_id: &str,
    now: i64,
) -> Result<bool> {
    let mut transaction = pool.begin().await?;
    let started = sqlx::query(
        "INSERT INTO learning_sessions (id, owner_id, exercise_id, exercise_revision, mode, \
         status, started_at) SELECT ?, owner_id, id, revision, mode, 'STARTED', ? \
         FROM exercises WHERE id = ? AND owner_id = ? AND status = 'ACTIVE'",
    )
    .bind(id)
    .bind(now)
    .bind(exercise_id)
    .bind(owner_id)
    .execute(&mut *transaction)
    .await?;
    if started.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO learning_session_competencies (owner_id, session_id, competency_id) \
         SELECT owner_id, ?, competency_id FROM exercise_competencies \
         WHERE owner_id = ? AND exercise_id = ?",
    )
    .bind(id)
    .bind(owner_id)
    .bind(exercise_id)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(true)
}

/// A competency the owner does not have fails with a foreign key violation, a second running
/// session with a unique violation. Both write nothing.
pub async fn start_free(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    mode: &str,
    competency_ids: &[String],
    now: i64,
) -> Result<()> {
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "INSERT INTO learning_sessions (id, owner_id, mode, status, started_at) \
         VALUES (?, ?, ?, 'STARTED', ?)",
    )
    .bind(id)
    .bind(owner_id)
    .bind(mode)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    for competency_id in competency_ids {
        sqlx::query(
            "INSERT INTO learning_session_competencies (owner_id, session_id, competency_id) \
             VALUES (?, ?, ?)",
        )
        .bind(owner_id)
        .bind(id)
        .bind(competency_id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await
}

/// `same` tells whether the stored session already is what the request asks for.
fn repeated(same: Option<bool>) -> Update {
    match same {
        Some(true) => Update::Done,
        Some(false) => Update::Stale,
        None => Update::Missing,
    }
}

/// Ends a running session and writes its event. Repeating the same completion changes nothing.
pub async fn complete(
    pool: &SqlitePool,
    owner_id: &str,
    id: &str,
    duration_minutes: i64,
    outcome: Option<&str>,
    reflection: &str,
    now: i64,
) -> Result<Update> {
    let mut transaction = pool.begin().await?;
    let done = sqlx::query(
        "UPDATE learning_sessions SET status = 'COMPLETED', ended_at = MAX(started_at, ?), \
         duration_minutes = ?, outcome = ?, reflection = ? \
         WHERE id = ? AND owner_id = ? AND status = 'STARTED'",
    )
    .bind(now)
    .bind(duration_minutes)
    .bind(outcome)
    .bind(reflection)
    .bind(id)
    .bind(owner_id)
    .execute(&mut *transaction)
    .await?;
    if done.rows_affected() == 0 {
        let same = sqlx::query_scalar(
            "SELECT status = 'COMPLETED' AND duration_minutes = ? AND outcome IS ? \
             AND reflection = ? FROM learning_sessions WHERE id = ? AND owner_id = ?",
        )
        .bind(duration_minutes)
        .bind(outcome)
        .bind(reflection)
        .bind(id)
        .bind(owner_id)
        .fetch_optional(&mut *transaction)
        .await?;
        return Ok(repeated(same));
    }
    sqlx::query(
        "INSERT INTO outbox_events (owner_id, type, subject_id, created_at) \
         VALUES (?, 'LearningSessionCompleted', ?, ?)",
    )
    .bind(owner_id)
    .bind(id)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Update::Done)
}

/// Ends a running session without a result or an event. Repeating it changes nothing.
pub async fn abandon(pool: &SqlitePool, owner_id: &str, id: &str, now: i64) -> Result<Update> {
    let mut transaction = pool.begin().await?;
    let done = sqlx::query(
        "UPDATE learning_sessions SET status = 'ABANDONED', ended_at = MAX(started_at, ?) \
         WHERE id = ? AND owner_id = ? AND status = 'STARTED'",
    )
    .bind(now)
    .bind(id)
    .bind(owner_id)
    .execute(&mut *transaction)
    .await?;
    if done.rows_affected() == 0 {
        let same = sqlx::query_scalar(
            "SELECT status = 'ABANDONED' FROM learning_sessions WHERE id = ? AND owner_id = ?",
        )
        .bind(id)
        .bind(owner_id)
        .fetch_optional(&mut *transaction)
        .await?;
        return Ok(repeated(same));
    }
    transaction.commit().await?;
    Ok(Update::Done)
}

/// A file linked to a session.
#[derive(FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub id: String,
    pub name: String,
    pub media_type: String,
    pub byte_size: i64,
    pub created_at: i64,
}

pub async fn exists(pool: &SqlitePool, owner_id: &str, id: &str) -> Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM learning_sessions WHERE id = ? AND owner_id = ?)",
    )
    .bind(id)
    .bind(owner_id)
    .fetch_one(pool)
    .await
}

/// Oldest first.
pub async fn evidence(pool: &SqlitePool, owner_id: &str, id: &str) -> Result<Vec<Evidence>> {
    sqlx::query_as(
        "SELECT a.id, a.name, a.media_type, a.byte_size, a.created_at \
         FROM learning_session_evidence e JOIN attachments a \
         ON a.owner_id = e.owner_id AND a.id = e.attachment_id \
         WHERE e.owner_id = ? AND e.session_id = ? ORDER BY a.created_at, a.id",
    )
    .bind(owner_id)
    .bind(id)
    .fetch_all(pool)
    .await
}

/// A session or an attachment the owner does not have fails with a foreign key violation.
pub async fn link_evidence(
    connection: &mut SqliteConnection,
    owner_id: &str,
    id: &str,
    attachment_id: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO learning_session_evidence (owner_id, session_id, attachment_id) \
         VALUES (?, ?, ?)",
    )
    .bind(owner_id)
    .bind(id)
    .bind(attachment_id)
    .execute(connection)
    .await?;
    Ok(())
}

/// `false` if the owner's session has no such evidence.
pub async fn unlink_evidence(
    connection: &mut SqliteConnection,
    owner_id: &str,
    id: &str,
    attachment_id: &str,
) -> Result<bool> {
    let deleted = sqlx::query(
        "DELETE FROM learning_session_evidence \
         WHERE owner_id = ? AND session_id = ? AND attachment_id = ?",
    )
    .bind(owner_id)
    .bind(id)
    .bind(attachment_id)
    .execute(connection)
    .await?;
    Ok(deleted.rows_affected() > 0)
}
