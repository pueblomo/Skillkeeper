---
id: CH-37-p0-s3-add-durable-domain
stage: spec
status: draft
---

# [P0][S3] Add durable domain-event outbox and idempotent handlers — spec

## Requirements
1. A domain change and its event commit together or not at all. A rolled-back transaction leaves no event.
2. Events are typed: `LearningSessionCompleted`, `AssessmentCompleted`. Both writers use one `publish` function.
3. Each registered consumer receives every event, including events written before the consumer or this change existed.
4. An event not yet done for a consumer is delivered after a restart, also if the process died while its handler ran.
5. A consumer gets at most 5 attempts per event. The waits after attempts 1–4 are 10 s, 60 s, 300 s and 1800 s.
6. A failing, panicking, timed-out or unknown-type event never blocks other events or consumers, and never stops the worker.
7. The worker handles at most 20 new and 20 due events per consumer per round, and waits 5 s between rounds. An idle round changes no data.
8. Delivery is at least once. A handler can record the key `(consumer, event)` in its own transaction; only the first call succeeds.
9. No database transaction is open while the worker runs a handler. A handler run is limited to 30 s.
10. Each failed attempt is logged with event id, type, consumer and attempt number. `GET /health` adds `failedEvents: n` when n > 0 deliveries are given up. With none, the body is unchanged.

## Design

**Migration `0008_event_deliveries.sql`** (additive; `outbox_events` is unchanged):

```sql
CREATE TABLE event_deliveries (
  consumer TEXT NOT NULL,
  event_id INTEGER NOT NULL REFERENCES outbox_events(id) ON DELETE CASCADE,
  attempts INTEGER NOT NULL DEFAULT 0,
  next_attempt_at INTEGER NOT NULL,      -- unix seconds
  done_at INTEGER,                       -- set: consumed
  last_error TEXT,
  PRIMARY KEY (consumer, event_id)       -- the consumption key
) STRICT;
CREATE INDEX event_deliveries_open ON event_deliveries(consumer, event_id) WHERE done_at IS NULL;
```

State: done = `done_at` set. Given up = not done and `attempts >= 5`. Otherwise pending.

**Module `backend/src/outbox`** (`pub mod outbox`, so integration tests and later features can use it):

- `domain.rs`: `Kind` (with `name` / `parse`), `MAX_ATTEMPTS`, the retry waits. Pure.
- `repository.rs`: all SQL.
- `../outbox.rs`: public API and the worker.

```rust
pub struct Event { pub id: i64, pub owner_id: String, pub kind: Kind, pub subject_id: String, pub created_at: i64 }
pub struct Delivery { pub consumer: &'static str, pub event: Event }
pub type Handling = Pin<Box<dyn Future<Output = Result<(), &'static str>> + Send>>;
pub struct Consumer { pub name: &'static str, pub timeout: Duration, pub handle: Arc<dyn Fn(Delivery) -> Handling + Send + Sync> }
pub const POLL_INTERVAL: Duration;   // 5 s
pub const HANDLER_TIMEOUT: Duration; // 30 s

pub async fn publish(conn: &mut SqliteConnection, owner_id: &str, kind: Kind, subject_id: &str, now: i64) -> sqlx::Result<()>;
pub async fn consume(conn: &mut SqliteConnection, delivery: &Delivery, now: i64) -> sqlx::Result<bool>;
pub async fn run_once(pool: &SqlitePool, consumers: &[Consumer], now: i64) -> sqlx::Result<usize>; // handler calls
pub async fn run(pool: SqlitePool, consumers: Vec<Consumer>, interval: Duration); // never returns
pub async fn failed(pool: &SqlitePool) -> sqlx::Result<i64>;
```

One round, per consumer:

1. Enqueue: insert delivery rows (due `now`) for up to 20 events with `id` above the consumer's highest `event_id` (0 if none), in id order. SQLite has one writer, so ids commit in order.
2. Select up to 20 rows that are not done, have `attempts < 5` and `next_attempt_at <= now`.
3. For each: **claim first** (`attempts + 1`, `next_attempt_at = now + wait`, committed). So a crash counts as an attempt and a poison event cannot loop.
4. Run the handler in a `tokio::task::JoinSet` under `tokio::time::timeout`. The set catches a panic, and dropping the worker aborts the handler. An unknown type fails without calling the handler.
5. Success: `done_at = COALESCE(done_at, now)`, clear `last_error`. Failure: store `last_error` if not done, and log.

`consume` is `UPDATE … SET done_at = ? WHERE consumer = ? AND event_id = ? AND done_at IS NULL`, and returns whether a row changed. A handler calls it in the same transaction as its effect. The effect and "done" then commit together.

Errors are `&'static str`, so no user data or secret can reach the log or `last_error`.

A consumer receives every kind and returns `Ok(())` for kinds it ignores. There is no type filter: one added later would silently skip older events.

**Wiring.** `main.rs` spawns `run(pool.clone(), Vec::new(), POLL_INTERVAL)` and aborts it after the server stops, before `pool.close()`. The list is empty until the first consumer ticket, so events stay untouched and get delivered then.

**Health.** `app_with_uploads` gives `health` the pool. `Health` gets `failedEvents`, omitted when 0. The status code stays 200. If the count query fails, the status is `degraded` and the cause is logged.

## Concerns
- **Owner scoping.** The worker is a system task and reads all owners' events. Every `Event` carries `owner_id`; a handler must scope each read and write by it. No HTTP route exposes events or ids.
- **Unauthenticated `/health`** shows one total count of given-up deliveries, no ids, types or users. The app is meant for a private network.
- **"Health does not assert database readiness"** (README): health now runs one indexed query. The status code stays 200, so a failure does not restart the container.
- **No long transactions:** kept. Every worker statement commits alone; handlers run outside them.
- **Ordering** is not guaranteed once a retry happens. Handlers must not depend on it.
- **No consumer in production yet**, so `failedEvents` stays absent until one exists. The mechanism is proven by tests.
- **Migrations:** adds `0008`; applied ones are untouched. New schema is a risk-listed file for owner review.
- Also checked: no unsafe/unwrap/panic in production, parameterized SQL, no new dependency, one app service, Hermes not touched.
