---
id: CH-37-p0-s3-add-durable-domain
stage: plan
status: accepted
---

# [P0][S3] Add durable domain-event outbox and idempotent handlers — plan

## Summary
Session and assessment events are already written atomically to `outbox_events`, but nothing reads them. This adds a small `outbox` module: per-consumer delivery state, a bounded worker with retry and backoff, consumption keys, and a failure count in `/health`.

No real handler is part of this ticket, so the worker ships with an empty consumer list.

## Files that change
- `backend/migrations/0008_event_deliveries.sql` (new) — the table and index from spec.md
- `backend/src/outbox.rs` (new) — types, `publish`, `consume`, `failed`, `run_once`, `run`
- `backend/src/outbox/domain.rs` (new) — `Kind`, max attempts, retry waits
- `backend/src/outbox/repository.rs` (new) — all outbox SQL
- `backend/src/lib.rs` — `pub mod outbox`; `/health` reports `failedEvents`; module doc line
- `backend/src/main.rs` — spawn the worker, abort it before `pool.close()`
- `backend/src/practice/session/repository.rs` — `complete` uses `outbox::publish`
- `backend/src/mastery/repository.rs` — `confirm` uses `outbox::publish`
- `backend/tests/outbox.rs` (new) — delivery, restart, retry, duplicate, idle, health
- `backend/tests/practice.rs` — session rollback test
- `backend/tests/http.rs` — the fixture keeps its database, which `/health` now reads
- `README.md` — short paragraph: delivery, `failedEvents`, how to retry

## Code map
- `backend/src/practice/session/repository.rs:157-205` `complete` — inline event INSERT at 194-202, replace with `publish`
- `backend/src/mastery/repository.rs:121-192` `confirm` — inline event INSERT at 181-189, replace with `publish`
- `backend/src/lib.rs:56-66` `Health`, `health` — add the optional count
- `backend/src/lib.rs:76-119` `app_with_uploads` — has `auth.pool`; clone it for the health route before `auth` is moved
- `backend/src/main.rs:44-63` — pool, router, serve, `pool.close()`
- `backend/src/database.rs:9-26` `LOCK`, `open_database` — runs the migrations; tests reuse it
- `backend/migrations/0004_learning_sessions.sql:34-42` `outbox_events` — `id AUTOINCREMENT`, `UNIQUE (type, subject_id)`
- `backend/migrations/0001_identity.sql:1-6` `users` — events need an owner row
- `backend/tests/mastery_event.rs:56-122` — trigger-based rollback pattern; assessment rollback is already covered here
- `backend/tests/practice.rs:28-75` `Server`, `serve`; `:241-285` `session_rows`, `events`, `start`, `complete`
- `backend/tests/architecture.rs:10-52` — `domain.rs` may not use `sqlx`; no other module may import `outbox::repository`

## Order of work
1. Add the migration.
2. `outbox/domain.rs`: `Kind { LearningSessionCompleted, AssessmentCompleted }`, `name`, `parse`, `MAX_ATTEMPTS = 5`, waits `[10, 60, 300, 1800]` (index clamped).
3. `outbox/repository.rs` and `outbox.rs` with the signatures and round from spec.md. Mark `run`: `// shortcut: fixed 5 s poll and one delivery at a time; add a wakeup or parallelism when a consumer needs it`. A database error in a round is logged and the loop goes on.
4. Both writers call `publish` with their existing transaction — existing tests in `practice.rs`, `mastery.rs`, `mastery_event.rs`.
5. `/health` and `main.rs`.
6. Tests in `backend/tests/outbox.rs`. Create the user with SQL, events with `publish`, and pass `now` to `run_once`:
   - `publish_in_a_rolled_back_transaction_leaves_no_event`
   - `an_event_written_before_the_consumer_is_delivered_once` — also two consumers each get it, and a second round calls nothing
   - `duplicate_delivery_records_one_consumption_key` — call `consume` twice for one delivery: true, then false; one effect
   - `a_consumed_delivery_that_then_fails_is_not_repeated`
   - `an_interrupted_worker_delivers_again_after_restart` — handler hangs, abort the `run` task, close the pool, reopen the same data dir, run a later round: delivered, `attempts = 2`
   - `failures_back_off_and_stop_after_five_attempts` — nothing before each wait ends, nothing after the fifth; `failed` = 1
   - `poison_events_do_not_block_others` — a panicking handler, a timeout (short `Consumer::timeout`) and an unknown `type` row; the good event is still done
   - `a_round_is_bounded` — 25 events: first round 20 calls, second 5
   - `an_idle_round_changes_nothing` — `PRAGMA data_version` on a separate connection is unchanged, no handler call, `POLL_INTERVAL` is 5 s
   - `the_running_worker_picks_up_new_events` — `run` with a 10 ms interval
   - `health_reports_given_up_deliveries` — `{"status":"ok"}` before, `failedEvents: 1` after
7. `practice.rs`: `a_session_without_its_event_stays_running` — trigger aborts the event insert, complete → 500, `session_rows` unchanged; drop the trigger, complete → 204, one event.
8. README paragraph. Retry a given-up delivery, server stopped: `UPDATE event_deliveries SET attempts = 0, next_attempt_at = 0 WHERE done_at IS NULL AND attempts >= 5;`

## Risks
- Marking events handled before a consumer exists would lose them. Guard: state is per consumer, and an empty list writes nothing.
- Renaming a consumer redelivers all events. Guard: a comment on `Consumer::name`.
- A graceful restart during a handler costs one of 5 attempts. Accepted; it is visible and can be reset.
- Timing tests: `an_interrupted_worker_delivers_again_after_restart`, `the_running_worker_picks_up_new_events`, the timeout case. Builder: confirm each can fail first. Wait on a channel with a generous timeout, not on a fixed sleep.
- Size: keep the diff under 800 lines; most of it is tests.

## Left out deliberately
- Real consumers (XP, recommendations, AI jobs) — their own tickets.
- A diagnostics route or UI for failures — the count and log satisfy the ticket.
- Wakeup signal, parallel delivery, cleanup of done rows — no consumer needs them yet.
- A rollback test for assessments — `mastery_event.rs` has it.

## Proof
```bash
cd backend && CARGO_HOME="$PWD/target/cargo-home" cargo test --locked --offline --test outbox
cd backend && CARGO_HOME="$PWD/target/cargo-home" cargo test --locked --offline --test practice a_session_without_its_event_stays_running
```

## Open questions
- [x] May the public `/health` show the total number of given-up deliveries (no ids, types or users)? Default: yes, as `failedEvents`, only when above 0. → yes, as `failedEvents`, only when above 0 (default)
