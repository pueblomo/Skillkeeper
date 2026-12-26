---
id: CH-41-p0-s2-build-reusable-exercise
stage: plan
status: accepted
---

# Exercise library and detail — plan

## Summary
Add a `practice` backend module (one migration, three routes) and an `ExercisePanel` below Competencies when signed in. Every save also stores a snapshot of that revision, so later sessions can point at what was practised. API, schema and limits are in `spec.md`; build to them exactly. No new dependency.

UI/UX: required

## Files that change
- `backend/migrations/0003_practice.sql` (new) — three tables
- `backend/src/text.rs` (new) — `name`, `valid_text`, their limits and test, moved from curriculum
- `backend/src/web.rs` — takes `INVALID`, `NOT_FOUND`, `Created`
- `backend/src/curriculum/domain.rs` — loses the moved functions
- `backend/src/curriculum/api.rs` — uses the moved items
- `backend/src/practice.rs` (new) — module root
- `backend/src/practice/api.rs` (new) — routes
- `backend/src/practice/domain.rs` (new) — enums, duration, filter and duplicate checks
- `backend/src/practice/repository.rs` (new) — queries
- `backend/src/lib.rs` — `mod practice; mod text;`, merge the router, module comment
- `backend/tests/practice.rs` (new) — API tests
- `frontend/src/shared/api/http.ts` — takes `text`, `number` (new guard), `oneOf`, `array`, `list`, `write`, `save`
- `frontend/src/shared/api/curriculum.ts` — uses them
- `frontend/src/shared/api/exercises.ts` (new) — types and `listExercises`
- `frontend/src/shared/ui/form.tsx` (new) — `Failure`, `Alert`, `TextField`, `Choice`, `sentence`, `suffix` (both panels need it, as design.md says)
- `frontend/src/shared/ui/usePanel.ts` (new) — load, retry, write and focus logic
- `frontend/src/features/curriculum/CurriculumPanel.tsx` — uses both; `children` render prop
- `frontend/src/features/curriculum/CurriculumPanel.children.test.tsx` (new) — the render prop
- `frontend/src/features/practice/ExercisePanel.tsx` (new) — the panel
- `frontend/src/features/practice/ExercisePanel.test.tsx` (new) — its tests
- `frontend/src/App.tsx` — pass `ExercisePanel`
- `frontend/src/styles.css` — `summary`, `fieldset` and checkbox styles
- `frontend/e2e/auth.spec.ts` — extend the one test
- `README.md` — status line (line 9)

## Code map
- `backend/src/curriculum/api.rs:19-37` constants and `router` — layout and body limit to copy
- `backend/src/curriculum/api.rs:118-124` `updated` — 204/409/404 mapping to copy
- `backend/src/curriculum/api.rs:230-256` `link` — how a database violation becomes an `ApiError`
- `backend/src/curriculum/domain.rs:61-81` `name`, `valid_text`, `list_filter` — the first two move
- `backend/src/curriculum/repository.rs:50-83` `Update`, `skills` — list plus links in two queries
- `backend/src/curriculum/repository.rs:145-184` `update_skill` — revision check, then stale or missing
- `backend/src/web.rs:14-49` `ApiError`, `internal`, `now`, `random_hex` — reuse
- `backend/src/lib.rs:72-77` `app` — builds the curriculum router and nests identity
- `backend/src/database.rs:9-22` `open_database` — foreign keys on, 5 s busy timeout, runs migrations
- `backend/migrations/0002_curriculum.sql:13-36` `competencies`, `skill_memberships` — composite key pattern
- `backend/tests/curriculum.rs:20-256` `Server` and helpers — copy only those needed
- `backend/tests/curriculum.rs:524-588` cross-owner test — pattern
- `backend/tests/architecture.rs:9-53` — `domain.rs` must not name axum or sqlx; no `crate::curriculum::repository`
- `frontend/src/shared/api/curriculum.ts:26-63` guards and `list`, `:83-109` `write`, `save` — move
- `frontend/src/features/curriculum/CurriculumPanel.tsx:26-107` messages, `Alert`, `TextField`, `Choice` — move, except messages
- `frontend/src/features/curriculum/CurriculumPanel.tsx:109-201` `ItemForm` — form pattern
- `frontend/src/features/curriculum/CurriculumPanel.tsx:208-285` state, `load`, focus effect, `retry`, `write` — becomes `usePanel`
- `frontend/src/features/curriculum/CurriculumPanel.tsx:287-332` `create`, `update`, `open`, `close` — pattern
- `frontend/src/features/auth/AuthPanel.tsx:76-81` and `:267` — `children` render prop pattern
- `frontend/src/App.tsx:68-72` — where the panels are composed
- `frontend/src/styles.css:1-33` tokens, `:154-186` fields, `:187-239` curriculum and list styles
- `frontend/src/features/curriculum/CurriculumPanel.test.tsx:68-165` in-memory server and form helpers — pattern
- `frontend/e2e/auth.spec.ts:24-88` — the single signed-in flow; a second spec file would race for setup

## Order of work
1. **Migration.** Then `touch backend/src/database.rs`: cargo may not notice a new migration file.
2. **Move shared backend code** to `text.rs` and `web.rs`. `tests/curriculum.rs` stays green, unchanged.
3. **`practice/domain.rs`**, with inline unit tests:
   - `Mode`, `Difficulty` (default Medium) and `Status` enums, serde `SCREAMING_SNAKE_CASE`, `as_str`.
   - `valid_duration(i64)`: 1–1440.
   - `list_filter`: none or `status=ACTIVE`, `status=ARCHIVED`, `status=ALL`; else `None`.
   - `distinct(&[String])`: no id twice.
4. **`practice/repository.rs`.** Every query filters or binds `owner_id`.
   - `exercises`: read the exercises first, then the links. A concurrent edit in between then ends in a 409, not in lost links.
   - `create`: one transaction: insert the exercise, insert the links, insert the snapshot.
   - `update`: one transaction: `UPDATE … revision = revision + 1 WHERE id = ? AND owner_id = ? AND revision = ?`. On 0 rows, return stale or missing. Then delete its links, insert the new ones, insert the snapshot.
   - The first statement of each transaction is a write, so it waits for the lock instead of failing halfway.
   - A shared `links_and_snapshot` helper does the last two inserts. Build the snapshot in SQL with `json_object` from the saved row and `json_group_array` over the sorted links.
   - An error returns early; dropping the transaction rolls it back.
5. **`practice/api.rs`.** Map `is_foreign_key_violation()` to 404 `not_found`. Merge in `lib.rs`: `identity::router(auth, curriculum.merge(practice))`.
6. **`tests/practice.rs`:**
   - create with only required fields (defaults) and with all; all four modes; order by title
   - link several competencies; one competency in two exercises; edit replaces the set; empty set
   - edit, archive, reactivate: same id, revision 1 → 2 → 3, links kept
   - default list hides archived; each `?status=`; `?status=PAUSED` and other queries → 400
   - snapshots: after two edits, revisions 1, 2 and 3 exist and 1 still has the original text and ids
   - stale revision → 409; row, links and snapshots unchanged
   - duration 0, -1, 1441 → 400; 1.5, `"30"`, missing → 422; 1 and 1440 succeed
   - title and text limits, duplicate competency id → 400; unknown mode, difficulty, status → 422; nothing written
   - two users: B sees nothing of A; B updating A's id → 404; A's competency in B's create and in B's edit → 404; all three tables unchanged, also when the first id in the list is valid
   - no cookie → 401; no CSRF → 403
7. **Move shared frontend code.** `usePanel(fetchAll, messageFor)` returns `data`, `loadFailed`, `error`, `clearError`, `pending`, `prefix`, `byId`, `focusAfter`, `write`, `retry`.
   - `fetchAll(signal?)` must be a module-level function, so the load effect runs once.
   - Return a `focusAfter(fn)` function, not the ref.
   - `retry` takes the heading id to focus. Behaviour stays as it is now.
   - The existing CurriculumPanel tests pass unchanged.
8. **`CurriculumPanel` `children?: (competencies: Competency[]) => ReactNode`**, rendered last inside `.curriculum`, only once loaded. Pass all competencies, whatever their status.
9. **`ExercisePanel({ account, competencies })`.** Texts below are the contract for tests.
   - Section heading "Exercises" (h2).
   - Loading: "Loading your exercises…". Load failure: `role="alert"` "Could not load your exercises." and button "Retry loading exercises". Never `role="status"` (e2e relies on one). A failed reload keeps the list, as in CurriculumPanel.
   - Filters in a `role="group"` named "Filter exercises": number input "Time available (minutes)" (empty means any), selects "Mode", "Difficulty" and "Competency" (each with "Any"), select "Status" (Active, Archived; starts at Active). The competency filter lists all competencies, with "(paused)" or "(archived)".
   - No label may contain "Show": e2e looks that up by substring.
   - Each exercise is a list item: a `<details>` whose `<summary>` holds the title (h3) and "Practice · 25 min · Medium", and next to it button "Edit {title}". Edit stays outside `<details>`, or focus could not return to it.
   - Opened detail: "Instructions", "Materials", "Success criteria" (each only when filled) and "Competencies" with their names, or "No linked competencies."
   - Form "New exercise": Title, Instructions, Mode (Practice), Duration (minutes) (number, 1–1440, required), Difficulty (Medium), Materials, Success criteria, and a `<fieldset>` "Competencies" with one checkbox each; button "Add exercise". No competencies: "No competencies yet. Add one above to link it."
   - Form "Edit exercise" adds Status; buttons "Save", "Cancel". Use the revision from when Edit was opened.
   - Checkboxes offer non-archived competencies plus those already linked or changed in the open form, whatever their status. (Review round 1: a competency ticked and then archived lost its tick silently.)
   - On save, keep linked ids that are missing from `competencies` (added in another tab). Otherwise the save would silently unlink them.
   - Send `durationMinutes` as a number and `competencyIds` from `FormData.getAll`.
   - Empty library: "No exercises yet. Add your first one below." No match: "No {active|archived} exercises match these filters."
   - After create: reset the form and all filters, so the new exercise is visible. The edited exercise stays listed whatever the filters say.
   - Errors as in CurriculumPanel, except 400 "Check the title, duration and text lengths.", 404 "This exercise or a linked competency no longer exists." and 409 "Changed elsewhere. Cancel and edit again.".
   - Focus: Edit moves to Title. Closing returns to "Edit {title}", or the "Exercises" heading if it left the list. builder: confirm it can fail first.
   - Checkboxes must not inherit `width: 100%`. Each checkbox label row is at least 44 px high. Give `summary` the focus outline. Existing tokens only.
10. **Frontend tests** (stubbed `fetch`):
    - loading, load error and retry, empty library, no match
    - detail closed, then open with all parts (builder: confirm it can fail first, it relies on jsdom's `<details>`)
    - each filter alone, two combined, archived hidden by default
    - create sends the exact body and CSRF header; edit prefilled; archive leaves the Active list
    - an archived linked competency and an unknown linked id both survive a save
    - conflict and 400 keep the input; focus (builder: confirm it can fail first)
    - `CurriculumPanel.children.test.tsx`: the child gets a newly added competency without a reload
11. **`App.tsx`, styles, README.**
12. **`e2e/auth.spec.ts`** (CI only), before the 375 px check: add an exercise linked to "Testing", open it, filter it out by time and back in, archive it, reload, check it is gone from Active and listed under Archived. Scope lookups to the "Exercises" region; "Mode" and "Status" appear in both filters and forms.

## Risks
- Moving code out of `CurriculumPanel` can break a shipped screen. Its existing tests must pass unedited.
- The diff will pass `max_diff_lines = 800`, mostly tests.
- An image with migration 0003 cannot be rolled back to the old binary. Back up `/data` before upgrading.
- The browser test runs only in CI.

## Left out deliberately
- Sessions, a Start button and a timer — they need the session model, which is a later ticket.
- A route or screen for old revisions — nothing shows them yet.
- `GET /exercises/{id}` — the list returns full objects.
- Server-side time, mode and competency filters — the browser already has the whole list.
- Delete, pagination, origin, learning purpose, events, client router.

## Proof
```bash
cd backend && CARGO_HOME="$PWD/target/cargo-home" cargo test --locked --offline --no-fail-fast --lib --test practice --test curriculum --test identity --test http
cd frontend && ./node_modules/.bin/vitest run --reporter=verbose src
```

## Open questions
- [x] The docs do not say which difficulty values exist. Default: EASY / MEDIUM / HARD, starting at MEDIUM. → EASY / MEDIUM / HARD, starting at MEDIUM (default)
- [x] The docs give no duration limits. Default: whole minutes from 1 to 1440 (one day). → whole minutes from 1 to 1440 (one day) (default)
- [x] May an exercise be saved without a linked competency? Default: yes, so it can be written down first and linked later. → yes, so it can be written down first and linked later (default)
- [x] The change will exceed the 800-line diff limit. Split it into backend and UI changes? Default: no, one change. → no, one change (default)
- [x] May the change add migration `0003_practice.sql` and extend the existing `frontend/e2e/auth.spec.ts`? → Yes, both approved; go ahead with the plan as written. Never edit migrations 0001 or 0002.
