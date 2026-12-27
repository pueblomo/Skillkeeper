---
id: CH-42-p0-s1-implement-competency-graph
stage: spec
status: draft
---

# Competency graph — spec

"A needs B" means: B is recommended before A. The edge is stored as `competencyId = A`, `prerequisiteId = B`.

## Requirements
1. A signed-in user adds an edge between two of their competencies. Skill membership does not matter.
2. An edge may carry a recommended dimension (UNDERSTANDING or APPLICATION), and with it a level from 1 to 5. Both are optional. A level without a dimension is 400 `invalid_input`, as is a level outside 1–5. An unknown dimension is 422.
3. A user removes an edge. Both competencies stay unchanged.
4. `GET /graph` returns the user's graph revision and all their edges. The revision is 0 before the first edit.
5. Every accepted add or remove raises the revision by exactly 1. A refused one changes nothing.
6. Every add and remove names the revision it was based on. A stale one is 409 `conflict`.
7. A self-edge is 409 `cycle`. So is an edge that would close a cycle of any length, also when its competencies are in different skills or in none.
8. A second edge between the same two competencies in the same direction is 409 `duplicate`, whatever its dimension or level. The first one stays as it is.
9. Repeating a request is safe. A repeated add gives `duplicate`, a repeated remove gives 404 `not_found`, also when the revision they name is now stale. Neither changes the graph.
10. Another user's competency, in the path or the body, gives the same 404 as an unknown id and changes nothing. `GET /graph` never shows another user's edges or revision.
11. Two edits sent at the same time from the same revision: exactly one is accepted. No cycle can be stored.
12. Reads need a session (else 401). Writes also need the CSRF header (else 403).
13. Pausing or archiving a competency keeps its edges and does not change the graph revision.
14. The list shows for each competency what to learn first, with dimension, level and paused/archived state, and what it leads to.
15. Edges are added and removed in the list, without opening the graph. This works with a keyboard and at 375 px.
16. The graph is shown on request. It has one node per connected competency and an arrow from each prerequisite to what builds on it, labelled with dimension and level.
17. The page says that prerequisites are recommendations. They disable nothing and refuse no other action. Exercises and practice sessions can use any competency, whatever its prerequisites.
18. A refused edit shows a message that names the reason: loop, already there, or changed elsewhere. After "changed elsewhere" the list is up to date, the chosen values are kept, and pressing the button again works.
19. If the graph view cannot be loaded, the list and its editing keep working.

## Design

### Data — `backend/migrations/0005_prerequisites.sql` (STRICT)
- `competency_prerequisites`: `owner_id`, `competency_id`, `prerequisite_id` (TEXT NOT NULL); `required_dimension` TEXT null, CHECK in (`UNDERSTANDING`, `APPLICATION`); `recommended_level` INTEGER null, CHECK 1–5; `created_at`.
  - `PRIMARY KEY (competency_id, prerequisite_id)`, `CHECK (competency_id <> prerequisite_id)`, `CHECK (recommended_level IS NULL OR required_dimension IS NOT NULL)`.
  - Composite foreign keys `(owner_id, competency_id)` and `(owner_id, prerequisite_id)` → `competencies(owner_id, id)`, both ON DELETE CASCADE. They make a cross-user edge impossible, as in `skill_memberships`.
  - Index on `owner_id`.
- `curriculum_graphs`: `owner_id` PRIMARY KEY → `users(id)` ON DELETE CASCADE, `revision` INTEGER NOT NULL. No row means revision 0.

### API (under `/api/v1`, JSON, camelCase)

| Route | Input | Success |
| --- | --- | --- |
| `GET /graph` | – | 200 `{revision, edges: [{competencyId, prerequisiteId, requiredDimension, recommendedLevel}]}`; the last two are `null` when unset |
| `POST /competencies/{id}/prerequisites` | body `prerequisiteId`, `graphRevision`; optional `requiredDimension`, `recommendedLevel` | 204 |
| `DELETE /competencies/{id}/prerequisites/{prerequisiteId}?revision=N` | query | 204 |

- Edges are ordered by `created_at`, then both ids.
- A missing or malformed `revision` query is 400 `invalid_input`.
- Checks run in this order, first failure wins. Add: input (400), both competencies owned (404), `duplicate`, `conflict`, `cycle`. Remove: query (400), edge owned (404), `conflict`.
- Names and statuses come from `GET /competencies`. The graph does not repeat them.

### Backend
- All code goes into the existing `curriculum` module, behind the existing session and CSRF check. Error shapes, `INVALID`, `NOT_FOUND` and `now` come from `web.rs`. `text.rs` is not needed: the change takes no free text.
- Add and remove each run in one `BEGIN IMMEDIATE` transaction: check, write, raise revision, commit. The write lock is taken before the first read, so two edits cannot both pass the checks.
- The cycle check is one recursive query over all the owner's edges: start at the prerequisite, follow what it needs, refuse if the competency is reached. `UNION` removes repeats, so it always ends.
- `GET /graph` reads revision and edges in one transaction, so they belong together.

### UI
- `CurriculumPanel` loads the graph together with the two lists, through the shared `usePanel`.
- Each competency gets "Learn first" and "Leads to", plus a small add form. It follows the pattern of the link form in each skill.
- A new card, "Prerequisite graph", sits after Competencies and before the panel's `children` (practice session, then exercises), which stay last. It holds a "Show graph" button. The React Flow part is a separate lazy chunk, so the start page does not grow by its 84 kB (gzip).
- `ApiFailure` also carries the server's error code, since three different refusals share status 409. `usePanel` passes the code to the panel's `messageFor` as a third argument. `ExercisePanel` and `SessionPanel` ignore it and need no change.

## Concerns
- **React Flow against the strict type check.** Its own type files fail under this repo's `exactOptionalPropertyTypes`. I tried 12.8.0, 12.10.0, 13.0.0 and 13.1.0; all fail. `skipLibCheck` would hide it, but that weakens a gate config, which AGENTS.md forbids here. The plan adds a two-line `flow.js` with a hand-written `flow.d.ts` for the few props used. `tsc` then stays as strict as it is. The cost: a React Flow upgrade that changes those props is caught by tests, not by types. This is an open question in the plan.
- **New dependency.** `@xyflow/react` 13.1.0, MIT, pinned. `npm audit` reports 0 vulnerabilities today. The ticket and the architecture both name it.
- **Content security policy.** `default-src 'self'` stays unchanged. The library's code holds no injected style tag or `innerHTML`, and its stylesheet loads nothing external. The browser test proves it in CI.
- **Route differs from the architecture table.** It lists `/skills/{id}/graph` as an illustration. Cycles and the revision span all skills, so one owner-wide `/graph` fits better. The plan updates that table row.
- **Graph check in SQL, not in a pure domain function.** AGENTS.md prefers small domain functions. The check must read all edges inside the transaction anyway, and the query is shorter than loading and walking them.
- **"Idempotency" test requirement.** A repeat is safe but does not answer 204. It answers `duplicate` or 404, like memberships do today. The UI treats a 404 on remove as success.
- **Retention.** The product spec derives it from review history, so it cannot be a recommended target yet.
- **Dimension and competency type.** A KNOWLEDGE competency can still get an "Application" recommendation. The type can change later and the edge is only advice.
- **Domain events.** CH-40 added the table `outbox_events`, but `GraphChanged` has no consumer yet, so this change still writes no event. The table also allows one event per type and subject, so repeated graph changes would need another subject id.
- **Pagination.** All edges are returned at once, as the lists do today.
- **Shared code.** `http.ts` and `usePanel.ts` also serve the exercises, the practice sessions and sign-in. Both changes only add a value. `optional` moves from `sessions.ts` to `http.ts` without a change. The existing tests of those panels must pass with no assertion changed.
- **Risk paths.** A migration, `package.json` and `package-lock.json` need owner review.
- Checked, no strain: owner scoping, parameterized SQL, no secrets or logged input, no network call in a transaction, no unsafe/unwrap, frontend layer direction, module boundaries, applied migrations untouched.
