---
id: CH-40-p0-s2-implement-session-player
stage: intent
status: draft
---

# [P0][S2] Implement session player, free practice, completion and reflection

## Ticket
> [P0][S2] Implement session player, free practice, completion and reflection
>
> GitHub issue: https://github.com/pueblomo/Skillkeeper/issues/6
>
> ## User story
> As a learner, I can start or log a practice session and record optional feedback quickly.
>
> ## Business value
> Actual learning can be tracked without administration.
>
> ## Scope
> Session state, optional exercise/snapshot, competencies, timer based on persisted times, duration, subjective outcome, optional reflection; finish/abandon flows. No required note or upload.
>
> ## Acceptance criteria
> - [ ] Start from exercise or free practice, resume across navigation, complete/abandon.
> - [ ] Completing session succeeds without notes, timer or uploads; actual duration validated.
> - [ ] Repeated completion does not duplicate sessions/events; original exercise context preserved after edits.
> - [ ] Session history persists and shows result; ownership and valid state transitions enforced.
>
> ## Test requirements
> Start/finish/abandon, duplicate complete, edit exercise after session, restart/resume, auth/UI flow.
>
> ## Dependencies
> - [ ] #5 — Build reusable exercise library and exercise detail
> - [ ] #2 — Implement first-run identity, authentication and owner authorization
>
> ## References
> - Epic: E06; Vertical slice: S2; Priority: P0 (MVP)
> - [Design specification](https://github.com/pueblomo/Skillkeeper/blob/main/docs/architecture/domain-model.md)
> - [Quality gates](https://github.com/pueblomo/Skillkeeper/blob/main/docs/engineering/quality-gates.md)

## Problem
The learner can describe exercises, but cannot record that they practised one.

Nothing shows how long a practice took, how it went, or that it happened at all.

## Who is affected
The signed-in owner, on the main page, right after setting up skills, competencies and exercises.

## What better looks like
- One press starts an exercise or free practice.
- The session is still running after a reload, a restart, or on another device.
- Finishing takes two presses. The duration is filled in; the result and the note are optional.
- The history shows what was practised, as the exercise was then, and how it went.

## Out of scope
- Evidence, uploads and attachments.
- XP, mastery, recommendations and the Journey timeline.
- Pausing the timer, and editing or deleting a finished session.
