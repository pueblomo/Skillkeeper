---
id: CH-38-p0-s3-implement-competency-objectives
stage: plan
status: accepted
---

# Competency objectives, rubrics and confirmed mastery — plan

## Summary
Each competency gets a "Mastery" part in the existing list. There the learner writes criteria per dimension and level, assesses themselves in two steps, and sees the current levels and the full history. Every confirmed assessment is a new row with its own copy of the criteria, and the current level is read from the newest row. So practice, waiting or rubric edits cannot change it.

Changed in this round, after ticket #39 (attachments) was merged:
- The migration is now `0007_mastery.sql`. 0001–0006 stay untouched.
- `lib.rs`, `SessionPanel.tsx`, `styles.css`, `auth.spec.ts` and `README.md` were checked against the merged code. Steps 6, 11, 13 and 14 say what to watch for.
- The code map matches the merged code.
- The body limit of the new routes is now written down (steps 4 and 6).
- Scope, decisions, texts and Proof commands are the same.

#39 adds files to practice sessions, not to assessments. Evidence of an assessment stays a text, as accepted.

Schema, routes, error order and limits are in `spec.md`; build to them exactly.

UI/UX: required

## Files that change
- `backend/migrations/0007_mastery.sql` (new) — four tables
- `backend/src/database.rs` — holds `LOCK`
- `backend/src/text.rs` — `line`, the check behind `name`, with a free limit
- `backend/src/curriculum.rs` — adds the submodule, merges its routes, exports the query
- `backend/src/curriculum/domain.rs` — rubric checks
- `backend/src/curriculum/repository.rs` — uses `LOCK` from `database.rs`
- `backend/src/curriculum/rubric.rs` (new) — submodule root
- `backend/src/curriculum/rubric/api.rs` (new) — two routes
- `backend/src/curriculum/rubric/repository.rs` (new) — read and replace a rubric
- `backend/src/mastery.rs` (new) — module root
- `backend/src/mastery/domain.rs` (new) — assessment rules
- `backend/src/mastery/api.rs` (new) — two routes
- `backend/src/mastery/repository.rs` (new) — history and confirm
- `backend/src/lib.rs` — `mod mastery`, merges its routes, names it in the header comment
- `backend/tests/mastery.rs` (new) — all API tests of this change
- `frontend/src/shared/api/mastery.ts` (new) — types and calls
- `frontend/src/shared/api/http.ts` — `flag`, the guard for booleans (added while building: `met` needs it)
- `frontend/src/shared/ui/form.tsx` — `levelNames` and `Parts`, both moved here
- `frontend/src/features/mastery/MasteryPanel.tsx` (new) — toggle, levels, rubric, history
- `frontend/src/features/mastery/RubricForm.tsx` (new) — rubric editor
- `frontend/src/features/mastery/AssessmentForm.tsx` (new) — fill in, review, confirm
- `frontend/src/features/curriculum/CurriculumPanel.tsx` — prop `detail`, shared level names
- `frontend/src/features/practice/parts.tsx` — `Parts` moves out, type `Part` is imported
- `frontend/src/features/practice/SessionPanel.tsx` — import of `Parts`, nothing else
- `frontend/src/features/practice/ExercisePanel.tsx` — import of `Parts`
- `frontend/src/App.tsx` — passes `MasteryPanel` as `detail`
- `frontend/src/styles.css` — only what the new parts need
- `frontend/src/App.mastery.test.tsx` (new) — all page tests of this change
- `frontend/src/App.mastery.focus.test.tsx` (new) — the builder's own tests: focus after Remove, a type change during step 2, focus when a competency leaves the list
- `frontend/e2e/auth.spec.ts` — keyboard and mobile smoke, added at the end
- `docs/architecture/technical-architecture.md` — route rows
- `README.md` — status line (line 9)

## Code map
Backend
- `backend/src/lib.rs:88-91` in `app_with_uploads` — merges the feature routers; header comment and module list at 1-10. `app` (66-69) only calls it
- `backend/src/database.rs:8-22` `open_database` — WAL, foreign keys, 4 connections
- `backend/src/curriculum/repository.rs:299-300` `LOCK` — moves to `database.rs`; used at 361 and 426
- `backend/src/curriculum/repository.rs:354-416` `add_prerequisite` — transaction pattern: check, write, commit; an early return rolls back
- `backend/src/curriculum/repository.rs:50-55` `Update` — `Done`, `Stale`, `Missing`; reuse for the rubric save
- `backend/src/curriculum/api.rs:118-124` `updated` — maps `Update` to 204, 409, 404; make it visible to the submodule
- `backend/src/curriculum/api.rs:19-42` `BODY_BYTES`, `Db`, `User`, `router`
- `backend/src/curriculum/domain.rs:58-78` `Dimension`, `valid_recommendation` — `Dimension` is reused by `mastery`
- `backend/src/practice.rs:1-16`, `backend/src/practice/session.rs:1-13` — how a submodule and its router are attached. Rubric and mastery need only the pool, not `Attachments`
- `backend/src/practice/session/repository.rs:33-72` `sessions` — list with child rows, joined in Rust; pattern for the history
- `backend/src/practice/session/repository.rs:156-205` `complete` — writes the outbox event in the transaction
- `backend/src/text.rs:7-15` `name`, `valid_text`
- `backend/src/web.rs:14-24` `ApiError`, `INVALID`, `NOT_FOUND`, `Created`; `now` and `random_hex` further down
- `backend/tests/architecture.rs:34-52` — refuses `crate::<other module>::repository`; export through `curriculum.rs` instead
- `backend/tests/practice.rs:1-371` — server and login helpers to copy into the new test file, with `session_rows`, `events`, `start`, `complete`

Frontend
- `frontend/src/shared/ui/usePanel.ts:9-118` `usePanel` — load, write, error, focus; `fetchAll` must keep its identity. Since #39 only the newest load counts, and `write` returns the failure message: call it with `void`
- `frontend/src/features/practice/Evidence.tsx:63-68`, `:210-229` — closest pattern: a panel per item, `fetchAll` in `useCallback`, loaded on first opening and kept mounted
- `frontend/src/shared/ui/form.tsx:6-34` `sentence`, `suffix`, `Alert`
- `frontend/src/shared/api/http.ts:31-124` guards and `write`
- `frontend/src/shared/api/curriculum.ts:102-120` `getGraph` — pattern for reading one object; `dimensions` at 19
- `frontend/src/features/practice/parts.tsx:5-22` `Part`, `Parts` — move; the rest stays
- `frontend/src/features/practice/SessionPanel.tsx:187-234` `HistoryEntry` — pattern for a history entry
- `frontend/src/features/practice/SessionPanel.tsx:251-278`, `:333-367` — state and focus around a form that opens and closes
- `frontend/src/features/curriculum/CurriculumPanel.tsx:53-74` `levels`, `recommendations`
- `frontend/src/features/curriculum/CurriculumPanel.tsx:209-216` props, `:321-324` `shownCompetencies`, `:650-675` the list items
- `frontend/src/App.tsx:72-88` — composes the panels
- `frontend/src/App.sessions.test.tsx:29-101` `stubServer` — pattern for the new page tests
- `frontend/src/styles.css:202-230` `.item-list`, `:241-296` `fieldset`, `.check`, `summary`, `dl`, `:304-309` `.history`, `:310-350` `.evidence` (files of a session, do not reuse)
- `frontend/e2e/auth.spec.ts:22` `getByLabel('Show')` matches substrings; `:196-253` the last part (375 px, keyboard), extend after it

## Order of work
1. **Migration** `0007_mastery.sql`, as in the spec. Migrations 0001–0006 stay untouched. Then `touch backend/src/database.rs`: cargo may not notice a new migration file.
2. **Shared backend parts.**
   - `text.rs`: `line(input, max_chars) -> Option<&str>` trims and checks length and control characters. `name` calls it with 120.
   - `database.rs`: `pub(crate) const LOCK`, with its comment.
3. **`curriculum/domain.rs`**, with inline unit tests. `criterion(level: i64, description: &str) -> Option<&str>`: level 1–5, text through `line` with 300. `MAX_CRITERIA` is 40.
4. **`curriculum/rubric`.**
   - `rubric(connection: &mut SqliteConnection, owner_id, competency_id) -> Result<Option<Rubric>>`. `Rubric { kind (not serialized), version, criteria }`, criteria ordered by `position`. Read the competency with a LEFT JOIN on `rubrics`, version `COALESCE(…, 0)`.
   - The GET handler calls it inside `pool.begin()`, so version and criteria belong together.
   - `replace_rubric(…) -> Result<Update>`: `begin_with(LOCK)`, read, compare the version, upsert `rubrics` (`ON CONFLICT … SET version = version + 1`), delete the old criteria, insert the new ones, commit.
   - The router sets `DefaultBodyLimit::max(BODY_BYTES)` itself: a layer covers only the routes of its own router. Share `BODY_BYTES` from `curriculum/api.rs` with `pub(super)`, as `practice` does.
   - `curriculum.rs` exports `Dimension` and `rubric` as `pub(crate)`. (`Rubric` is not re-exported: nothing names it, and an unused import fails clippy.)
5. **`mastery/domain.rs`**, with inline unit tests.
   - `assessable(kind: &str, dimension: &str) -> bool`
   - `valid_level(level: i64) -> bool`, 0–5
   - `valid_met(met: &[i64], positions: &[i64]) -> bool`: distinct, and each one in `positions`, the criteria of the dimension
   - `current(history, dimension) -> Option<i64>`: first match in a newest-first list
6. **`mastery/repository.rs` and `api.rs`.**
   - `history(pool, owner_id, competency_id)`: one transaction; `None` from `rubric` is 404. Two queries, assessments and their criteria.
   - `confirm(…) -> Result<Confirm>` with `Confirm { Done, Missing, Stale, Invalid }`: `begin_with(LOCK)`, `rubric`, `MAX(revision)` or 0, the checks in the spec's order, then insert the assessment, its criteria and the event `AssessmentCompleted` with the assessment id as `subject_id`.
   - Every statement binds `owner_id`.
   - The router sets the same 64 KiB body limit.
   - `lib.rs`: add `.merge(mastery::router(auth.pool.clone()))` before the attachments router. `identity::router` takes `auth` after that. The signatures of `app` and `app_with_uploads` stay.
7. **`backend/tests/mastery.rs`** (tester). Tests go through HTTP and direct SQL only, so the file compiles before the code exists. Copy the helpers; do not change those in other test files.
   - rubric: version 0 and empty at first; save, read back in order, version 1 then 2; empty save; stale save → 409 and unchanged
   - rubric refusals: level 0 and 6; blank, 301 characters, control character; 41 criteria; unknown dimension 422; missing `version` 422. 300 characters and 40 criteria pass, also together and with 4-byte characters
   - unassessed: both levels are JSON `null`; after level 0, that one is `0` and the other still `null`
   - types: all six pairs of type and dimension
   - level bounds: −1 and 6 → 400; 0 and 5 → 201; 2.5 → 422
   - `confirmed` false → 400, missing → 422, nothing stored
   - reassessment up and then down; the history has all entries, newest first, also within the same second
   - snapshot: only criteria of the dimension, with `met`; unchanged after the rubric is rewritten and after name, type and status change. The current level is unchanged too
   - `metCriteria`: unknown, negative, repeated, other dimension → 400
   - notes and evidence: 2000 characters pass, 2001 → 400; both come back unchanged
   - stale `rubricVersion` and stale `revision` → 409; the same request twice → 201, then 409, one row
   - two confirms at once with `tokio::join!`, repeated about 20 times on fresh competencies → one 201, one 409, one row, one event
   - sessions: complete one with each result and abandon one, linked to the competency → levels and all assessment rows unchanged
   - inactivity: set `created_at` back by years with SQL → same level
   - PUT, PATCH and DELETE on the assessments route → 405
   - user B: A's id on all four routes → 404, same as an unknown id, nothing changed. A direct SQL insert that mixes owners fails for `rubrics` and `assessments`
   - 401 without a cookie on all four routes, 403 without the CSRF token on both writes
8. **Shared frontend parts.**
   - `form.tsx`: move `Parts` and its type `Part` here and export both; `exerciseParts` in `parts.tsx` still uses the type. Add `levelNames`: Undiscovered, Novice, Apprentice, Practitioner, Advanced, Master, plus the generic description of each from `docs/product/competency-system.md`.
   - `CurriculumPanel` uses names 1–5 from there. Its option texts stay the same.
9. **`shared/api/mastery.ts`**: `getRubric`, `saveRubric`, `getAssessments`, `confirmAssessment`. Check every field with the guards in `http.ts`; levels with `optional`.
10. **`CurriculumPanel.tsx` and `App.tsx`.**
    - Prop `detail?: (competency: Competency, setDraft: (open: boolean) => void) => ReactNode`.
    - Render it in each competency `li`, after the edit-form-or-item expression, so pressing Edit does not unmount it.
    - Keep the ids with an open draft in state. `shownCompetencies` also lists those, like the edited item today.
    - `App.tsx`: `detail={(competency, setDraft) => <MasteryPanel … />}`.
11. **`features/mastery`.** These texts are the contract for tests. `{name}` is the competency.
    - Load rubric and assessments together in one `fetchAll`, like `Files` in `Evidence.tsx`.
    - Toggle: button "Mastery", named "Mastery of {name}", with `aria-expanded`. Do not use the word "Show" in any label: the browser test finds the status filter by that substring. Load on first opening. Closing hides the content with `hidden` and does not unmount it.
    - Loading "Loading mastery…". Failure: alert "Could not load the mastery." and button "Retry loading mastery".
    - Levels, one line per dimension: "Understanding: not assessed" or "Understanding: level 3 (Practitioner)".
    - Criteria are grouped by dimension, then level: "Level 2 (Apprentice)" and its texts. Empty: "No criteria yet. Add your own, or use the general level descriptions."
    - Buttons "Edit rubric" (named "Edit rubric of {name}") and "Assess" (named "Assess {name}"). Only one form is open at a time; both buttons are hidden meanwhile. Call `setDraft` when a form opens and closes.
    - **Rubric editor.** It starts from the rubric as it was when the button was pressed, version included. Per row n: "Dimension for criterion n", "Level for criterion n", "Criterion n" (required, `maxLength` 300), and "Remove" named "Remove criterion n". Then "Add criterion" (disabled at 40), "Save rubric", "Cancel".
    - **Assessment, step 1.** "Dimension" (only what the type allows), "Level" (required, first option "Choose a level", then "0 – Undiscovered: Known to be not yet learned" and so on), group "What can you do?" with one checkbox per criterion of the dimension ("Level 2: {text}"), "Notes", "Evidence" with the hint "Describe it or paste a link.", then "Review" and "Cancel". Text above: "This is a self-assessment. Practice never changes your level."
    - **Step 2.** Heading "Confirm assessment". A sentence "Understanding: level 2 (Apprentice) → level 3 (Practitioner)", with "not assessed" on the left if there is none. Then "n of m criteria checked", notes and evidence. Buttons "Confirm assessment" and "Back".
    - Keep the step 1 form mounted and `hidden` during step 2, so Back restores every value.
    - Key the checkboxes by dimension and rubric version: after a reload with other criteria, old ticks must not land on new texts.
    - Step 2 is valid only while its rubric version and revision match the loaded data. Otherwise show step 1 again.
    - After confirming: close the form and show "Assessment saved." in a polite live region.
    - **History:** `details` "History (n)". Each entry shows date, dimension, level and "self-assessment"; opened, it shows notes, evidence, the criteria met and not met, and the rubric version. Without entries: "No assessments yet."
    - Messages: 0 "Could not reach the server."; 401 "Your session ended. Copy your text, then reload the page to sign in."; 404 "This competency no longer exists."; 400 for the rubric "Check the criteria texts and levels.", for an assessment "Check the level, the criteria and the text lengths."; 409 for the rubric "Changed elsewhere. Cancel and edit again.", for an assessment "The criteria or the history changed elsewhere and were reloaded. Check the history before you confirm again."
    - Show the assessment's alert outside both steps, so it survives the change from step 2 to step 1.
    - Focus: an opened form focuses its first field. Step 2 focuses its heading, Back returns to "Review". Closing a form returns to its button. builder: confirm each focus test can fail first.
12. **`App.mastery.test.tsx`** (tester). Render `<App />` with a stubbed server, not `MasteryPanel` directly: importing a file that does not exist yet would fail the whole test file, and RED could not show each test.
    - the stub answers `/sessions` with `[]`; a session in it would need `evidenceCount` since #39
    - nothing is requested from the two new routes before opening
    - "not assessed" next to "level 0 (Undiscovered)"
    - dimensions offered for each of the three types; a stored level of a dimension that no longer fits still shows
    - rubric: add, change, remove, save; the exact request with version and CSRF token; 409 keeps the typed text
    - assessment: no write before Confirm; Back keeps level, ticks, notes and evidence; the exact request; the level and history update; downwards works
    - Review without a level sends nothing and stays on step 1
    - 409 with a changed rubric: back on step 1, message shown, ticks cleared, notes and level kept; the next confirm sends the new versions
    - offline and 401 keep the typed text
    - typed notes survive hiding, pressing Edit on the competency, and changing the "Show" filter
    - evidence with a `javascript:` link is shown as text, with no link element
    - focus (builder: confirm it can fail first)
13. **`e2e/auth.spec.ts`** (CI only). Append after the last check (line 253) and leave the steps before it unchanged, also those of #39. Continue at 375 px: open "Mastery of Testing", add one criterion, save. Assess Understanding at level 2, tick the criterion, review, confirm, using the keyboard. Reload, open again, check level and history. Check that nothing overflows.
14. **Styles, README, architecture rows.**
    - `styles.css`: the panel sits inside `.item-list`, so `.item-list ul li` makes every nested list item a flex row. Override that only where it looks wrong. Do not use or change the class `evidence`. Put the new rules before `.graph`.
    - `README.md` line 9: add mastery to the list and keep the words about files as evidence from #39.
    - `technical-architecture.md` line 97: replace the row `POST /assessments` with the routes from the spec.

## Risks
- **Lost typed text.** The mastery part sits inside a list item that is replaced on Edit and filtered by status. Guard: step 10, with tests in step 12.
- **Double submit.** History cannot be deleted, so a duplicate would stay. Guard: the revision check and the concurrent test.
- **Shared code moves.** `Parts`, the level names and `LOCK` are used by exercises, sessions and the graph. Guard: their existing tests pass with no edit.
- **Rollback.** An older binary refuses a database that has migration 0007. Back up `/data` before upgrading, with the server stopped: it holds the database and the uploaded files.
- **Risky files on purpose:** `backend/migrations/0007_mastery.sql` is a schema change. `frontend/e2e/auth.spec.ts` matches the "auth" pattern, but only gets one more journey; no authentication code changes.
- **Layout at 375 px** is only proven in a real browser, in CI.

## Left out deliberately
- Files on an assessment. #39 links files to practice sessions only, and the accepted plan keeps evidence a text. No ticket on the roadmap covers this yet, so it needs a follow-up. Its migration can add a link table without touching stored assessments.
- Levels in the closed list or an overview of all competencies: that belongs to the Journey ticket and would add a request to every page load.
- Unconfirmed assessments in the database: nothing creates them before AI proposals exist.
- A field for the assessment's source: there is only self-assessment today.
- Reordering criteria, templates, a browser for old rubric versions, pagination.
- XP and `MasteryLevelChanged`.

## Proof
```bash
(cd backend && CARGO_HOME="$PWD/target/cargo-home" cargo test --locked --offline --no-fail-fast --lib --test mastery --test curriculum --test practice)
(cd frontend && ./node_modules/.bin/vitest run --reporter=verbose src)
```

## Open questions
- [x] The ticket depends on #7 (attachments), which was not merged when this was asked. What is evidence until then? Default: an optional text for a description or a link. Files are added with #7, and stored assessments stay valid. → an optional text for a description or a link. Files are added with #7, and stored assessments stay valid (default). (#7 is merged now, for practice sessions only. The human asked to keep the decisions, so evidence stays a text.)
- [x] Does the type decide what can be assessed? The docs only say it "may omit" a dimension. Default: yes. Knowledge has Understanding, Practical has Application, Mixed has both. Changing the type later hides and deletes nothing. → yes. Knowledge has Understanding, Practical has Application, Mixed has both. Changing the type later hides and deletes nothing (default)
- [x] Must all criteria of a level be ticked before that level can be chosen? Default: no. Ticks are optional, the learner decides, and the history shows what was ticked. → no. Ticks are optional, the learner decides, and the history shows what was ticked (default)
- [x] The change will exceed the 800-line diff limit, mostly with tests. Split it? Default: no, one change, as for the tickets before. → no, one change, as for the tickets before (default)
