---
id: CH-11-p0-s1-create-edit-pause
stage: plan
status: accepted
---

# Skills and competencies — plan

## Summary
Add a `curriculum` backend module (one migration, eight routes behind the existing session and CSRF check) and a `CurriculumPanel` shown when signed in. API, schema and limits are in `spec.md`; build to them exactly. No new dependency.

UI/UX: required

## Files that change
- `backend/migrations/0002_curriculum.sql` — new
- `backend/src/web.rs` — new: `ApiError`, `internal`, `From<sqlx::Error>`, `now`, `random_hex` (moved, `pub(crate)`)
- `backend/src/curriculum.rs`, `backend/src/curriculum/{api,domain,repository}.rs` — new
- `backend/src/identity.rs`, `backend/src/identity/api.rs` — use `web`; `router(auth, owned: Router)`
- `backend/src/lib.rs` — `mod web; mod curriculum;`, pass `curriculum::router(auth.pool.clone())`
- `backend/tests/curriculum.rs` — new
- `frontend/src/shared/api/http.ts` (new), `shared/api/auth.ts` (use it), `shared/api/curriculum.ts` (new)
- `frontend/src/features/curriculum/CurriculumPanel.tsx` (+ `.test.tsx`) — new
- `frontend/src/features/auth/AuthPanel.tsx` — `children` render prop
- `frontend/src/App.tsx` — pass the panel; remove the `setup-note` paragraph
- `frontend/src/styles.css` — `select`, `textarea`, list styles; drop `.setup-note`
- `frontend/e2e/auth.spec.ts` — extend the one test with the curriculum happy path
- `README.md` — status line (line 9)

## Code map
- `backend/src/identity/api.rs:38-43` `Owner` — `user_id` is the only owner source
- `backend/src/identity/api.rs:52-76` `ApiError`, `internal`, `From<sqlx::Error>` — move to `web.rs`
- `backend/src/identity/api.rs:83-106` `router` — merge the curriculum routes into `protected` before `route_layer`
- `backend/src/identity/api.rs:108-119` `now`, `random_hex` — move to `web.rs`
- `backend/src/identity/api.rs:298-327` `authenticate` — already checks CSRF on every non-GET/HEAD
- `backend/src/identity/api.rs:371-381` `revoke` — owner-scoped 404 pattern to copy
- `backend/src/identity/repository.rs:117-125` `delete_session` — `id AND user_id` + `rows_affected` pattern
- `backend/src/lib.rs:74` `identity::router(auth)` — the only caller
- `backend/src/database.rs:21` `sqlx::migrate!` — picks up the new file (see step 1)
- `backend/tests/identity.rs:30-290` `server`, `send`, `insert_user`, `create_owner`, `log_in` — test helpers to copy (only those needed)
- `backend/tests/architecture.rs:8-55` — `curriculum/domain.rs` must not name axum or sqlx
- `frontend/src/shared/api/auth.ts:1-44` `ApiFailure`, `request`, `body` — move to `http.ts`; `request` takes the path after `/api/v1/`; `auth.ts` re-exports `ApiFailure`
- `frontend/src/features/auth/AuthPanel.tsx:70` `AuthPanel`, `:187-255` its JSX — signed-in branch at 241
- `frontend/src/features/auth/AuthPanel.tsx:39-68` `Field` — label/hint pattern to copy (features keep their own)
- `frontend/src/App.tsx:68-73` `AuthPanel` use and `setup-note`
- `frontend/src/styles.css:1-33` tokens, `:94-105` `.status-card`, `:137-152` buttons, `:157-186` fields and errors
- `frontend/e2e/auth.spec.ts:3-20` — the single first-run test; a second spec file would race for setup

## Order of work
1. Migration. Then `touch backend/src/database.rs`: cargo may not notice a new migration file in an existing `target/`.
2. `web.rs` and the `identity` changes — existing `identity`, `http`, `process` tests stay green, unchanged.
3. `curriculum/domain.rs`: `Priority`, `Status`, `CompetencyType` enums (serde `SCREAMING_SNAKE_CASE`, `as_str`), `name(&str) -> Option<&str>`, `valid_text(&str)`, `LIST` filter parsing — inline unit tests on the limits.
4. `curriculum/repository.rs`: every query filters or binds `owner_id`.
   - Update: `UPDATE … SET …, revision = revision + 1 WHERE id = ? AND owner_id = ? AND revision = ?`. On 0 rows, check the id exists for this owner: 409, else 404.
   - Link: one `INSERT … SELECT` of the owner's skill and competency. 0 rows → 404; `is_unique_violation()` → 409 `duplicate`. (Changed while building: a plain `INSERT` reports another user's existing pair as a duplicate, because SQLite checks the primary key before the foreign keys.)
5. `curriculum/api.rs`: handlers, `DefaultBodyLimit::max(65536)`. Read the status filter with `axum::extract::RawQuery` (`Query` needs a new cargo feature). `pub(crate) fn router(pool: SqlitePool) -> Router`; identity applies its own state before merging it.
6. `tests/curriculum.rs`:
   - create several of each, list, update, pause, archive, reactivate
   - unassigned competency; one competency in two skills (same id, one row); duplicate link → 409; unlink
   - default list hides PAUSED and ARCHIVED; each `?status=`; bad query → 400
   - archive keeps fields and memberships (check the tables)
   - two users (insert B with SQL): B sees nothing of A; B updating A's ids, linking A's competency to B's skill, B's to A's skill, and unlinking A's → 404, tables unchanged
   - 400 for blank/121-character name and 2001-character text; 422 for missing field and unknown status/type/priority; a 2000-emoji description succeeds
   - stale revision → 409, row unchanged; no cookie → 401; no CSRF → 403
7. `shared/api`: `listSkills()` and `listCompetencies()` call `?status=ALL`; mutations send `X-CSRF-Token`.
8. `CurriculumPanel({ account }: { account: Account })`. Texts below are the contract for tests.
   - Loading: "Loading your skills…". Load failure: `role="alert"` "Could not load your skills." and button "Retry loading". Never `role="status"` (e2e relies on one).
   - Select "Show": "Active" (default), "Paused", "Archived". It filters both lists on the client.
   - Section heading "Skills": each skill is a list item with name (h3), priority, description, target, its competencies (name, type; "(paused)"/"(archived)" when not active) with button "Remove {competency} from {skill}", a select "Competency for {skill}" (non-archived, not yet linked) with button "Link to {skill}", and button "Edit {skill}".
   - Section heading "Competencies": name, type, "In: {skills}" or "Unassigned", button "Edit {competency}".
   - Forms "New skill" (Name, Description, Target, Priority; button "Add skill") and "New competency" (Name, Description, Type; button "Add competency"). Edit forms add Status; buttons "Save", "Cancel". Label ids must be unique per form.
   - Empty: "No active skills yet." / "No active competencies yet." (with the chosen view's word).
   - Keep the revision from when Edit was opened, not from a later reload, so a stale form cannot overwrite.
   - After a write, reload both lists without unmounting them. On failure keep the typed values and show `role="alert"`: 0 "Could not reach the server.", 400 "Check the name and text lengths.", 401 "Your session ended. Reload the page to sign in.", 409 on link "Already linked.", 409 on save "Changed elsewhere. Cancel and edit again.", else "Something went wrong. Try again.". A 409 also reloads.
   - Disable submit buttons while a write is pending.
   - Focus: Edit moves to the Name field; closing returns to that "Edit {name}" button, or the section heading if the item left the view. builder: confirm it can fail first.
   - 375 px: single column, long names wrap. Use existing tokens only.
9. `CurriculumPanel.test.tsx` (stubbed `fetch`): loading, empty, load error and retry, create (with CSRF header), edit and archive leaves the Active view, link/duplicate message, unlink, conflict keeps input, focus (builder: confirm it can fail first). Plus one `AuthPanel` case: the child renders only when signed in.
10. `e2e/auth.spec.ts` (CI only), appended: add two skills and one competency, link it to both, archive one skill, check it left Active and shows under Archived with the competency, reload and check it persisted. Repeat the width check at 375 px.
11. `App.tsx`, styles, README.

## Risks
- The diff will pass `max_diff_lines = 800`, mostly tests. Keep production code plain.
- Moving shared error and fetch code can break sign-in: the existing identity and AuthPanel tests must pass unchanged.
- An app image with 0002 applied cannot be rolled back to the old binary (sqlx rejects unknown migrations). Back up `/data` before upgrading.
- The browser test runs only in CI.

## Left out deliberately
- Delete of skills and competencies — archive keeps history.
- Single-item GET routes — the lists return full objects.
- Prerequisites, graph, objectives, events/outbox, OpenAPI, pagination, competency priority and origin.
- Client router or separate Skills page — one panel is enough for this slice.

## Proof
```bash
cd backend && CARGO_HOME="$PWD/target/cargo-home" cargo test --locked --offline --lib --test curriculum --test identity --test http --test process
cd frontend && ./node_modules/.bin/vitest run --reporter=verbose src
```

## Open questions
- [x] "Priority" is not defined in the docs. Which values, and on what? Default: LOW / NORMAL / HIGH on skills only. → LOW / NORMAL / HIGH on skills only (default)
- [x] May the lists stay unpaginated for now, although the architecture asks for pagination? Default: yes, return everything; add paging when lists grow large. → yes, return everything; add paging when lists grow large (default)
- [x] The change will exceed the 800-line diff limit. Split it into backend and UI changes? Default: no, one change. → no, one change (default)

Human answer (round 1): proceed with the planned schema and authentication integration. Preserve owner scoping, session and CSRF protections, existing authentication tests and all quality gates. The final sensitive changes require owner review.
