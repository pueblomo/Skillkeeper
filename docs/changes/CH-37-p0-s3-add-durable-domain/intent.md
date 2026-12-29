---
id: CH-37-p0-s3-add-durable-domain
stage: intent
status: draft
---

# [P0][S3] Add durable domain-event outbox and idempotent handlers

## Ticket
> [P0][S3] Add durable domain-event outbox and idempotent handlers.
>
> GitHub issue: https://github.com/pueblomo/Skillkeeper/issues/9
>
> ## User story
> As a developer, I can process domain side effects reliably without an external broker.
>
> ## Business value
> Rewards, recommendations and future AI jobs survive restarts.
>
> ## Scope
> SQLite transactional outbox with typed events, bounded worker, retry/backoff, failure observability and idempotency keys; begin with session/assessment events. No full event sourcing.
>
> ## Acceptance criteria
> - [ ] Domain update and event persist atomically; rollback leaves no event.
> - [ ] Worker recovers pending events after restart, limits polling/retries and handles poison events safely.
> - [ ] Duplicate delivery is expected and handlers can record unique consumption keys.
> - [ ] No long transaction around handler/network work; health/diagnostics show failures.
>
> ## Test requirements
> Atomic rollback, duplicate delivery, interrupted worker/restart, retry limit, idle polling baseline.
>
> ## Dependencies
> - [ ] #6 — Implement session player, free practice, completion and reflection
> - [ ] #8 — Implement competency objectives, rubrics and confirmed mastery assessments
>
> ## References
> - Epic: E07/E10; Vertical slice: S3; Priority: P0 (MVP)
> - [Design specification](https://github.com/pueblomo/Skillkeeper/blob/main/docs/architecture/decisions.md)
> - [Quality gates](https://github.com/pueblomo/Skillkeeper/blob/main/docs/engineering/quality-gates.md)

## Problem
"As a developer, I can process domain side effects reliably without an external broker."

Completing a session and confirming an assessment already write a row to `outbox_events`, in the same transaction (from #6 and #8).

Nothing reads those rows. There is no delivery, retry, idempotency or failure report.

## Who is affected
Developers of later tickets (XP, recommendations, Journey, AI jobs), and the operator who must see when a side effect fails.

## What better looks like
A later ticket adds a handler. It receives every event, also old ones, survives restarts, retries a limited number of times, and failures show up in `/health` and the log.

## Out of scope
- Any real handler (XP, recommendations, AI jobs).
- Event sourcing, an external broker, a failure screen in the UI.
