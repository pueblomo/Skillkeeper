//! Delivers outbox events to consumers, at least once each. The worker is a system task and reads
//! every owner's events: a handler must scope each read and write by [`Event::owner_id`].

mod domain;
mod repository;

pub use domain::Kind;

use sqlx::{SqliteConnection, SqlitePool};
use std::{future::Future, pin::Pin, sync::Arc, time::Duration};
use tokio::{task::JoinSet, time::Instant};

pub const POLL_INTERVAL: Duration = Duration::from_secs(5);
pub const HANDLER_TIMEOUT: Duration = Duration::from_secs(30);
/// Most new and most due events per consumer in one round.
const BATCH: i64 = 20;

pub struct Event {
    pub id: i64,
    pub owner_id: String,
    pub kind: Kind,
    pub subject_id: String,
    pub created_at: i64,
}

pub struct Delivery {
    pub consumer: &'static str,
    pub event: Event,
}

/// Errors are fixed texts, so no user data or secret reaches the log or the database.
pub type Handling = Pin<Box<dyn Future<Output = Result<(), &'static str>> + Send>>;

pub struct Consumer {
    /// Stored with each delivery: a renamed consumer gets every event again.
    pub name: &'static str,
    pub timeout: Duration,
    /// Gets every kind of event and returns `Ok` for those it ignores.
    pub handle: Arc<dyn Fn(Delivery) -> Handling + Send + Sync>,
}

/// Writes an event in the caller's transaction, together with the change it reports.
pub async fn publish(
    conn: &mut SqliteConnection,
    owner_id: &str,
    kind: Kind,
    subject_id: &str,
    now: i64,
) -> sqlx::Result<()> {
    repository::insert_event(conn, owner_id, kind.name(), subject_id, now).await
}

/// Records the consumption key. A handler calls this in the transaction of its effect and applies
/// the effect only on `true`.
pub async fn consume(
    conn: &mut SqliteConnection,
    delivery: &Delivery,
    now: i64,
) -> sqlx::Result<bool> {
    repository::consume(conn, delivery.consumer, delivery.event.id, now).await
}

/// Deliveries given up after the last attempt.
pub async fn failed(pool: &SqlitePool) -> sqlx::Result<i64> {
    repository::failed(pool).await
}

/// One round over all consumers. Returns the number of handler calls.
pub async fn run_once(pool: &SqlitePool, consumers: &[Consumer], now: i64) -> sqlx::Result<usize> {
    let started = Instant::now();
    // `now` moves on while handlers run, so a later wait is not cut short.
    let clock = || now.saturating_add_unsigned(started.elapsed().as_secs());
    let mut calls = 0;
    for consumer in consumers {
        repository::enqueue(pool, consumer.name, now, BATCH).await?;
        for due in repository::due(pool, consumer.name, now, BATCH).await? {
            let (id, attempt) = (due.id, due.attempts + 1);
            let next = clock() + domain::retry_wait(due.attempts);
            repository::claim(pool, consumer.name, id, next).await?;
            let type_name = due.kind.clone();
            let result = match Kind::parse(&due.kind) {
                Some(kind) => {
                    calls += 1;
                    let event = Event {
                        id,
                        owner_id: due.owner_id,
                        kind,
                        subject_id: due.subject_id,
                        created_at: due.created_at,
                    };
                    handle(consumer, event).await
                }
                None => Err("unknown event type"),
            };
            match result {
                Ok(()) => repository::succeed(pool, consumer.name, id, clock()).await?,
                Err(error) => {
                    eprintln!(
                        "Delivery failed: event {id} ({type_name}), consumer {}, attempt \
                         {attempt}: {error}",
                        consumer.name
                    );
                    // The wait starts when the attempt ends; `claim`'s value only covers a crash.
                    let next = clock() + domain::retry_wait(due.attempts);
                    repository::fail(pool, consumer.name, id, next, error).await?;
                }
            }
        }
    }
    Ok(calls)
}

/// Runs the handler as its own task: a panic stays in it, and dropping the worker aborts it.
async fn handle(consumer: &Consumer, event: Event) -> Result<(), &'static str> {
    let (handle, limit) = (Arc::clone(&consumer.handle), consumer.timeout);
    let delivery = Delivery {
        consumer: consumer.name,
        event,
    };
    let mut task = JoinSet::new();
    task.spawn(async move { tokio::time::timeout(limit, handle(delivery)).await });
    match task.join_next().await {
        Some(Ok(Ok(result))) => result,
        Some(Ok(Err(_))) => Err("handler timed out"),
        Some(Err(_)) | None => Err("handler panicked"),
    }
}

/// The worker. A failed round is logged and the next one tries again.
// shortcut: fixed poll and one delivery at a time; add a wakeup or parallelism when a consumer needs it.
pub async fn run(pool: SqlitePool, consumers: Vec<Consumer>, interval: Duration) {
    loop {
        // `web::now` logs its own failure.
        if let Ok(now) = crate::web::now()
            && let Err(error) = run_once(&pool, &consumers, now).await
        {
            eprintln!("Outbox round failed: {error}");
        }
        tokio::time::sleep(interval).await;
    }
}
