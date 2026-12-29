CH-37-p0-s3-add-durable-domain: [P0][S3] Add durable domain-event outbox and idempotent handlers

Session and assessment events are already written atomically to `outbox_events`, but nothing reads them. This adds a small `outbox` module: per-consumer delivery state, a bounded worker with retry and backoff, consumption keys, and a failure count in `/health`.

No real handler is part of this ticket, so the worker ships with an empty consumer list.

Plan: `docs/changes/CH-37-p0-s3-add-durable-domain/plan.md`

Issue: https://github.com/pueblomo/Skillkeeper/issues/9

## Acceptance criteria

- Atomic persistence and rollback: both writers use `outbox::publish` in their transaction.
- Restart, limits and poison events: claim before the handler runs, five attempts, 20 new and 20 due per consumer per round, panic and timeout contained.
- Duplicate delivery: `outbox::consume` records the key once.
- No transaction around handlers; failures are logged and counted in `/health`.

## Evidence

Run in `backend/`, all passing:

- `cargo test --locked --offline --workspace --all-features`
- `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings`
- `cargo clippy` with the production lints from `.sdlc/sdlc.toml` (run before the last test-fixture change; production code is unchanged since)

Also passing: `cargo fmt --check`, `gates.py policy`, `prettier --check`. No frontend code changed.

Edge cases tested: rollback, late consumer, duplicate delivery, interrupted worker, retry limit, panic, timeout, unknown type, idle round.

Dependencies: none added. Security: the public `/health` shows only a total. Resources: one task, one query per consumer every 5 s, plus one insert statement that writes nothing when idle. With no consumer the worker runs no query.

Schema: new migration `0008_event_deliveries.sql` (owner review).

## Open findings

none

## Decisions made without the human

- Retry waits start from the round's time plus the time already spent in the round, so slow handlers do not shorten them.
- A fifth attempt that is still running already counts as given up (spec: not done and `attempts >= 5`).
- The fixture in `backend/tests/http.rs` now keeps its database directory, because `/health` reads it. No assertion changed.
- The diff is over the 800-line limit (about 1,080 lines without the change folder). About 580 are tests.

## Follow-ups

none
