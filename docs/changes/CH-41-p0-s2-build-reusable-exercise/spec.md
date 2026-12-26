---
id: CH-41-p0-s2-build-reusable-exercise
stage: spec
status: draft
---

# Exercise library and detail — spec

## Requirements
1. A signed-in user creates any number of exercises: title, instructions, mode, duration in minutes, difficulty, materials, success criteria and linked competencies.
2. Mode is LEARN, PRACTICE, REVIEW or APPLY. Difficulty is EASY, MEDIUM or HARD. Status is ACTIVE or ARCHIVED.
3. An exercise links zero, one or several of the owner's competencies. A competency can be in several exercises. Paused and archived competencies may be linked too.
4. An exercise can be edited, archived and reactivated. Its id never changes. There is no delete.
5. An edit replaces all fields and the whole set of links in one transaction, or changes nothing.
6. An edit carries the `revision` it was based on. A stale one gives 409 `conflict` and writes nothing. A successful one adds 1.
7. Every revision, including the first, is kept as an unchanged snapshot of the content and competency ids. Later edits add snapshots and never alter old ones.
8. `GET /exercises` returns only ACTIVE exercises by default. `?status=ARCHIVED` and `?status=ALL` select others. Any other query is 400.
9. Duration is a whole number from 1 to 1440. Other whole numbers are 400 `invalid_input`. A fraction, text or missing value is 422.
10. Title is trimmed, 1–120 characters, no control characters. Instructions, materials and success criteria are at most 2000 characters each. The same competency id twice is refused. Violations are 400 `invalid_input`.
11. Unknown mode, difficulty or status, or a missing required field, is 422 and writes nothing.
12. Every read and write is scoped to the session's user. Another user's exercise id, or another user's competency id in the body, gives 404 like an unknown id, and changes nothing.
13. Writes need the session cookie (else 401) and the CSRF header (else 403).
14. The UI, shown when signed in, lists exercises, opens one to show its full detail, and creates, edits, archives and reactivates them.
15. The UI filters by available time (duration at most N minutes), mode, difficulty, competency and status. Filters combine. Status starts at Active.
16. The UI has loading, empty library, no match, load error and write error states. A failed save keeps what the user typed.
17. Saving in the UI never drops a competency link the user did not untick.
18. A competency added or changed in the panel above is offered in the exercise form and filter without a page reload.
19. The UI works with a keyboard and at 375 px width, in light and dark theme.

## Design

### Data — `backend/migrations/0003_practice.sql` (all tables STRICT)
- `exercises`: `id` TEXT PK, `owner_id` → `users(id)` ON DELETE CASCADE, `title`, `instructions`, `mode`, `duration_minutes` INTEGER, `difficulty`, `materials`, `success_criteria`, `status`, `revision` INTEGER default 1, `created_at`, `updated_at` (unix seconds); `UNIQUE(owner_id, id)`. CHECKs on mode, difficulty, status and duration (1–1440).
- `exercise_competencies`: `owner_id`, `exercise_id`, `competency_id`; `PRIMARY KEY(exercise_id, competency_id)`; composite foreign keys `(owner_id, exercise_id)` → `exercises(owner_id, id)` and `(owner_id, competency_id)` → `competencies(owner_id, id)`, both ON DELETE CASCADE; index on `owner_id`.
- `exercise_revisions`: `owner_id`, `exercise_id`, `revision`, `snapshot` TEXT with `CHECK (json_valid(snapshot))`, `created_at`; `PRIMARY KEY(exercise_id, revision)`; foreign key `(owner_id, exercise_id)` → `exercises(owner_id, id)` ON DELETE CASCADE.

`snapshot` is a JSON object with the API's names: `title, instructions, mode, durationMinutes, difficulty, materials, successCriteria, status, competencyIds` (ids sorted).

### API (under `/api/v1`, JSON, camelCase)

| Route | Body | Success |
| --- | --- | --- |
| `GET /exercises[?status=]` | – | 200 array: `id, title, instructions, mode, durationMinutes, difficulty, materials, successCriteria, status, revision, createdAt, updatedAt, competencyIds` |
| `POST /exercises` | `title, mode, durationMinutes`; optional `instructions`, `materials`, `successCriteria` (empty), `difficulty` (MEDIUM), `competencyIds` (none) | 201 `{id}`, status ACTIVE, revision 1 |
| `PUT /exercises/{id}` | all of `title, instructions, mode, durationMinutes, difficulty, materials, successCriteria, status, revision, competencyIds` | 204 |

Ordered by title, then id. Errors keep the `{"error": code}` shape. Body limit 64 KiB, as for curriculum.

### Backend structure
- New module `practice`, the owner of exercises in the domain model, laid out like `curriculum`.
- It never reads curriculum's tables. The composite foreign key rejects a competency the owner does not have; the API turns that violation into 404.
- `name`, `valid_text` and their limits move from `curriculum/domain.rs` to a shared `text.rs`. `INVALID`, `NOT_FOUND` and `Created` move to `web.rs`.
- `lib.rs` merges the two routers before passing them to `identity::router`, so session, CSRF and `no-store` apply unchanged.

### UI
- New `features/practice/ExercisePanel.tsx`: one `status-card` section below Competencies.
- `CurriculumPanel` gets an optional `children(competencies)` render prop, the pattern `AuthPanel` already has. `App` passes `ExercisePanel` through it, so both always see the same competencies.
- Detail is a native `<details>` per exercise: keyboard and screen reader support come with it.
- Filters run in the browser over the loaded list, as the existing "Show" filter does.
- Shared parts move out of `CurriculumPanel.tsx` instead of being copied: form fields to `shared/ui/form.tsx`, the load/write/focus logic to `shared/ui/usePanel.ts`. Response guards and `save` move to `shared/api/http.ts`.

## Concerns
- **Snapshots have no reader yet.** Sessions come later and will point at `(exercise_id, revision)`. Without the table, text overwritten before then would be lost, so it is written from the start.
- **Pagination:** the architecture asks for it. Left out, as accepted for skills and competencies in CH-11.
- **Filters are client-side.** The API filters only by status. A recommendation feature will query the database itself.
- **Domain model wording:** it lists "description, steps" and "origin". The ticket says "instructions", so there is one text. Only manual creation exists, so there is no origin yet.
- **MVP wording:** it also names difficulty filters (added) and "learning purpose" (not in the ticket; it fits in the instructions).
- **Exercises depend on curriculum loading.** If skills fail to load, exercises are hidden behind the existing alert and Retry.
- **Refactoring a shipped panel:** moving `CurriculumPanel` internals can break it. Its four test files must pass unchanged.
- **Risk paths:** a new migration needs owner review. An old binary refuses a database that has it.
- **API contract:** still no OpenAPI file. Parity rests on backend tests, response guards and the browser test.
- Checked, no strain: owner scoping, parameterized SQL, short transactions with no network call, no logging of input, no new dependency or cargo feature, no unsafe/unwrap, module and layer direction.
