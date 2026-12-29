//! All outbox SQL. Every statement commits alone unless the caller passes a transaction.

use super::domain::MAX_ATTEMPTS;
use sqlx::{SqliteConnection, SqlitePool};

/// An open delivery whose next attempt is due.
#[derive(sqlx::FromRow)]
pub(super) struct Due {
    pub id: i64,
    pub owner_id: String,
    pub kind: String,
    pub subject_id: String,
    pub created_at: i64,
    pub attempts: i64,
}

pub(super) async fn insert_event(
    conn: &mut SqliteConnection,
    owner_id: &str,
    kind: &str,
    subject_id: &str,
    now: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO outbox_events (owner_id, type, subject_id, created_at) VALUES (?, ?, ?, ?)",
    )
    .bind(owner_id)
    .bind(kind)
    .bind(subject_id)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(())
}

/// Adds deliveries for events newer than the consumer's last one. SQLite has one writer, so ids
/// commit in order and none is passed over.
pub(super) async fn enqueue(
    pool: &SqlitePool,
    consumer: &str,
    now: i64,
    limit: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO event_deliveries (consumer, event_id, next_attempt_at) \
         SELECT ?1, id, ?2 FROM outbox_events WHERE id > \
         COALESCE((SELECT MAX(event_id) FROM event_deliveries WHERE consumer = ?1), 0) \
         ORDER BY id LIMIT ?3",
    )
    .bind(consumer)
    .bind(now)
    .bind(limit)
    .execute(pool)
    .await?;
    Ok(())
}

pub(super) async fn due(
    pool: &SqlitePool,
    consumer: &str,
    now: i64,
    limit: i64,
) -> sqlx::Result<Vec<Due>> {
    sqlx::query_as(
        "SELECT e.id, e.owner_id, e.type AS kind, e.subject_id, e.created_at, d.attempts \
         FROM event_deliveries d JOIN outbox_events e ON e.id = d.event_id \
         WHERE d.consumer = ? AND d.done_at IS NULL AND d.attempts < ? AND d.next_attempt_at <= ? \
         ORDER BY d.event_id LIMIT ?",
    )
    .bind(consumer)
    .bind(MAX_ATTEMPTS)
    .bind(now)
    .bind(limit)
    .fetch_all(pool)
    .await
}

/// Counts the attempt before the handler runs, so a crash cannot repeat it forever.
pub(super) async fn claim(
    pool: &SqlitePool,
    consumer: &str,
    event_id: i64,
    next_attempt_at: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE event_deliveries SET attempts = attempts + 1, next_attempt_at = ? \
         WHERE consumer = ? AND event_id = ? AND done_at IS NULL",
    )
    .bind(next_attempt_at)
    .bind(consumer)
    .bind(event_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Marks an open delivery done. False if it already was.
pub(super) async fn consume(
    conn: &mut SqliteConnection,
    consumer: &str,
    event_id: i64,
    now: i64,
) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE event_deliveries SET done_at = ? \
         WHERE consumer = ? AND event_id = ? AND done_at IS NULL",
    )
    .bind(now)
    .bind(consumer)
    .bind(event_id)
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub(super) async fn succeed(
    pool: &SqlitePool,
    consumer: &str,
    event_id: i64,
    now: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE event_deliveries SET done_at = COALESCE(done_at, ?), last_error = NULL \
         WHERE consumer = ? AND event_id = ?",
    )
    .bind(now)
    .bind(consumer)
    .bind(event_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Keeps the error of a delivery the handler did not consume before failing.
pub(super) async fn fail(
    pool: &SqlitePool,
    consumer: &str,
    event_id: i64,
    next_attempt_at: i64,
    error: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE event_deliveries SET last_error = ?, next_attempt_at = ? \
         WHERE consumer = ? AND event_id = ? AND done_at IS NULL",
    )
    .bind(error)
    .bind(next_attempt_at)
    .bind(consumer)
    .bind(event_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub(super) async fn failed(pool: &SqlitePool) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM event_deliveries WHERE done_at IS NULL AND attempts >= ?",
    )
    .bind(MAX_ATTEMPTS)
    .fetch_one(pool)
    .await
}
