---
id: CH-42-p0-s1-implement-competency-graph
stage: intent
status: draft
---

# [P0][S1] Implement competency graph, soft prerequisites and responsive editor

## Ticket
> [P0][S1] Implement competency graph, soft prerequisites and responsive editor
>
> GitHub issue: https://github.com/pueblomo/Skillkeeper/issues/4
>
> ## User story
> As a learner, I can map dependencies and decide what to learn next.
>
> ## Business value
> Make complex skills manageable and reuse foundations.
>
> ## Scope
> Per-owner DAG prerequisite edges with optional recommended dimension/level; graph read endpoint, revision checks, list editing, React Flow visualization. Learning prerequisites remain advisory.
>
> ## Acceptance criteria
> - [ ] Create/remove directed edges and show relevant prerequisite information in graph/list.
> - [ ] Reject self-edge, duplicate, cycle including cross-skill cycle, stale revision, invalid ownership.
> - [ ] Concurrent graph edits are transactionally checked; no cycle can be committed.
> - [ ] Mobile list works without relying on visual graph; prerequisites never hard-lock practice.
>
> ## Test requirements
> Cycle/cross-skill, concurrent stale edits, idempotency, ownership, keyboard/mobile smoke.
>
> ## Dependencies
> - [ ] #3 — Create, edit, pause and archive skills and competencies
>
> ## References
> - Epic: E02; Vertical slice: S1; Priority: P0 (MVP)
> - [Design specification](https://github.com/pueblomo/Skillkeeper/blob/main/docs/product/competency-system.md)
> - [Quality gates](https://github.com/pueblomo/Skillkeeper/blob/main/docs/engineering/quality-gates.md)

## Problem
A learner can list competencies and put them in skills, but cannot say which one builds on which. So they cannot "map dependencies and decide what to learn next".

## Who is affected
Every signed-in learner, on the page that lists skills, competencies, practice sessions and exercises, on phone and desktop.

## What better looks like
- Each competency shows what to learn first and what it leads to.
- The learner adds and removes these links in the list, also on a phone and with a keyboard.
- A graph shows all links at once.
- The links can never form a loop, even across skills or with two tabs open.
- They stay advice. Nothing is locked, exercises and practice sessions included.

## Out of scope
- Editing by dragging in the graph: the ticket asks for "list editing" and a "visualization".
- Learning objectives, mastery and recommendations.
- AI proposals.
