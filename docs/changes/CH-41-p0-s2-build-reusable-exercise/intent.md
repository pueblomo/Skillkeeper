---
id: CH-41-p0-s2-build-reusable-exercise
stage: intent
status: draft
---

# [P0][S2] Build reusable exercise library and exercise detail

## Ticket
> [P0][S2] Build reusable exercise library and exercise detail
>
> GitHub issue: https://github.com/pueblomo/Skillkeeper/issues/5
>
> ## User story
> As a learner, I can define and repeat activities aligned to competencies.
>
> ## Business value
> Reduce planning before practice.
>
> ## Scope
> Exercise definition with instructions, mode, duration, difficulty, materials, criteria, revision, archive and many-to-many competency links; create/edit/list/detail UI and filters.
>
> ## Acceptance criteria
> - [ ] Exercises may link multiple owner competencies and cover Learn/Practice/Review/Apply modes.
> - [ ] Filter by time, mode and competency; archived exercises not default candidates.
> - [ ] Validate durations and relation ownership; edits maintain stable IDs and version/snapshot semantics for history.
> - [ ] Empty, error and accessible detail/list states are available.
>
> ## Test requirements
> CRUD/filters, archive, revision, invalid duration and cross-owner links.
>
> ## Dependencies
> - [ ] #3 — Create, edit, pause and archive skills and competencies
>
> ## References
> - Epic: E05; Vertical slice: S2; Priority: P0 (MVP)
> - [Design specification](https://github.com/pueblomo/Skillkeeper/blob/main/docs/product/mvp.md)
> - [Quality gates](https://github.com/pueblomo/Skillkeeper/blob/main/docs/engineering/quality-gates.md)

## Problem
A learner can record skills and competencies, but not what to do about them. Each practice starts with planning from nothing.

## Who is affected
The signed-in owner of a Skillkeeper installation.

## What better looks like
- The learner writes an exercise once and links it to the competencies it trains.
- They find one that fits their time, mode and competency, open it, and follow it as often as they like.
- They can change or archive it. Earlier versions stay on record, so later session history can point at what was really practised.

## Out of scope
- Starting, finishing or logging a session.
- Generated exercises, recommendations and import.
- Deleting exercises.
