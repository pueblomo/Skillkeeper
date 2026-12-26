---
id: CH-40-p0-s2-implement-session-player
stage: plan
status: accepted
---

# Session player — plan

## Summary
Add practice sessions to the `practice` backend module (one migration, four routes) and a "Practice session" card between Competencies and Exercises. A user has one running session at a time. It is stored on the server, so it survives reloads and restarts. Sessions point at the exercise revisions that are already stored, so later edits cannot change history. The schema, API and limits are in `spec.md`; build to them exactly. No new dependency.

UI/UX: required

## Files that change
- `backend/migrations/0004_learning_sessions.sql` (new) — the SQL from `spec.md`
- `backend/src/practice.rs` — `mod session`; `router` merges both routers
- `backend/src/practice/domain.rs` — `Outcome`
- `backend/src/practice/api.rs` — `write_error` becomes visible in the module and maps a unique violation to 409
- `backend/src/practice/session.rs` (new) — submodule root
- `backend/src/practice/session/api.rs` (new) — routes
- `backend/src/practice/session/repository.rs` (new) — queries
- `backend/src/lib.rs` — module comment only
- `backend/tests/practice.rs` — session tests, reusing its helpers
- `frontend/src/shared/api/sessions.ts` (new) — types, `listSessions`, `startSession`, `completeSession`, `abandonSession`
- `frontend/src/shared/ui/form.tsx` — `sentence` turns `_` into a space; `Choice` names an empty option "Not set"
- `frontend/src/shared/ui/usePanel.ts` — focus fallback when the pressed button stays disabled
- `frontend/src/features/practice/parts.tsx` (new) — `Parts`, `competencyNames`, `CompetencyPicker`, moved from `ExercisePanel`
- `frontend/src/features/practice/SessionPanel.tsx` (new) — the card
- `frontend/src/features/practice/SessionPanel.test.tsx` (new) — its tests
- `frontend/src/features/practice/ExercisePanel.tsx` — uses `parts.tsx`; Start button
- `frontend/src/features/practice/ExercisePanel.start.test.tsx` (new) — the Start button
- `frontend/src/features/practice/SessionPanel.states.test.tsx` (new) — builder's tests: alerts whose place is gone, focus after an exercise start
- `frontend/src/App.tsx` — puts `SessionPanel` around `ExercisePanel`
- `frontend/src/App.sessions.test.tsx` (new) — start from an exercise through the whole page
- `frontend/src/styles.css` — `dl` styles also outside lists, timer
- `frontend/e2e/auth.spec.ts` — extend the one test
- `README.md` — status line (line 9)

## Code map
- `backend/src/practice/api.rs:20-32` `BODY_BYTES`, `Db`, `User`, `router` — layout to copy
- `backend/src/practice/api.rs:87-96` `write_error` — foreign key violation to 404; extend
- `backend/src/practice/api.rs:109-164` `create`, `update` — handler pattern, `Update` to status code
- `backend/src/practice/domain.rs:7-25` `Mode` — enum pattern for `Outcome`
- `backend/src/practice/domain.rs:62-70` `valid_duration`, `distinct` — reuse
- `backend/src/practice/repository.rs:36-70` `Update`, `exercises` — reuse the enum; list plus links in two queries
- `backend/src/practice/repository.rs:102-155` `update` — write first, then tell stale from missing
- `backend/src/practice/repository.rs:175-183` snapshot keys (`title`, `durationMinutes`, …)
- `backend/src/web.rs:14-58` `ApiError`, `INVALID`, `NOT_FOUND`, `Created`, `now`, `random_hex` — reuse
- `backend/src/text.rs:13-15` `valid_text` — reflection limit
- `backend/migrations/0003_practice.sql:28-36` `exercise_revisions` — what a session points at
- `backend/tests/practice.rs:26-300` `Server`, helpers, `rows` — reuse; `:711-803` cross-owner and auth test patterns
- `backend/tests/architecture.rs:9-53` — `domain.rs` must not name axum or sqlx
- `frontend/src/shared/api/http.ts:46-110` guards, `list`, `write`, `save` — reuse
- `frontend/src/shared/ui/form.tsx:6-70` `sentence`, `suffix`, `Alert`, `TextField`, `Choice`
- `frontend/src/shared/ui/usePanel.ts:36-90` load, focus effect, `retry`, `write` — `:84-88` is the line to change
- `frontend/src/features/practice/ExercisePanel.tsx:142-188` `unknownLinks`, `ExerciseDetail` — names and `dl` move out
- `frontend/src/features/practice/ExercisePanel.tsx:209-221` and `:272-294` `touched`, competency checkboxes — move out
- `frontend/src/features/practice/ExercisePanel.tsx:337-358` props and state, `:449-466` list item — Start goes here
- `frontend/src/App.tsx:71-79` — composition
- `frontend/src/styles.css:3-31` tokens, `:155-162` `.field`, `:188-240` lists and buttons, `:260-296` `.check`, `summary`, `dl`
- `frontend/src/App.exercises.test.tsx:13-44` — page-level stub server
- `frontend/src/features/practice/ExercisePanel.test.tsx:77-170` — in-memory server and form helpers, pattern
- `frontend/e2e/auth.spec.ts:67-125` — the single signed-in flow; a second spec file would race for setup

## Order of work
1. **Migration.** Then `touch backend/src/database.rs`: cargo may not notice a new migration file. Never edit 0001 to 0003.
2. **Backend `Outcome`** in `practice/domain.rs`: `Struggled`, `MostlyWorked`, `Confident`, serde `SCREAMING_SNAKE_CASE`, `as_str`.
3. **`session/repository.rs`.** Every query filters or binds `owner_id`. The first statement of each transaction is a write, so it waits for the lock.
   - `sessions`: sessions with a `LEFT JOIN` on `exercise_revisions` over owner, exercise and revision. Read the text with `snapshot ->> '$.title'` and so on, `COALESCE(…, '')` for the three long texts. `elapsed_seconds` is `MAX(0, COALESCE(ended_at, ?now) - started_at)`. Order by `started_at DESC, id`. Then the links in a second query.
   - Add `// shortcut: returns the whole history, add paging when Journey needs it or lists get slow`.
   - `start_exercise`: `INSERT … SELECT` from `exercises` where id, owner and `status = 'ACTIVE'` match. 0 rows means missing. Then `INSERT … SELECT` its rows of `exercise_competencies`.
   - `start_free`: insert the session, then the links.
   - `complete`: `UPDATE … WHERE id AND owner_id AND status = 'STARTED'`, with `ended_at = MAX(started_at, ?now)`. If 1 row changed, insert the event and commit: `Done`. If 0 rows, read whether the stored session is COMPLETED with the same duration, outcome (`IS`) and reflection: same → `Done`, other → `Stale`, no row → `Missing`.
   - `abandon`: the same with ABANDONED, no event. Already abandoned → `Done`.
4. **`session/api.rs`.** `Update::Stale` → 409 `conflict`. In `write_error`, `is_unique_violation()` → 409 `conflict`. Merge in `practice.rs`; `lib.rs` keeps calling `practice::router`.
5. **Backend tests**, appended to `tests/practice.rs`. Extend `rows()` with the three new tables.
   - start from an exercise: mode, competencies and context taken over; free practice with `{}` and with mode and competencies
   - a second start → 409, for both kinds; allowed again after complete and after abandon; two users can each run one
   - `exerciseId` with `mode` or `competencyIds` → 400; duplicate competency → 400; unknown mode → 422; archived exercise → 404
   - complete with only a duration; with all fields; duration 0, -1, 1441 → 400; 1.5, `"30"`, missing → 422; 1 and 1440 succeed; bad outcome → 422; reflection of 2001 → 400. A refused request leaves the session running
   - complete twice with the same body → 204 twice, rows unchanged, one event; with another duration, outcome or reflection → 409
   - two completes at the same time (`tokio::join!`) → one session row and one event
   - every transition of requirement 11
   - edit and archive the exercise while running and after completion: context, mode and competencies stay
   - restart: open the same data directory again, build a new app, same login: the running session is listed with the same `startedAt` and can be completed
   - `elapsedSeconds` follows a `started_at` moved back in the database; never negative when moved forward
   - two users: B sees nothing of A; B completing or abandoning A's session, running or ended → 404; B starting A's exercise or A's competency → 404, also behind a valid id; rows unchanged
   - all routes without cookie → 401; the three writes without CSRF or with a wrong one → 403
6. **Shared frontend.**
   - `sentence`: also replace every `_` with a space. `Choice`: option text is `sentence(option) || 'Not set'`.
   - `usePanel.write`: return to the pressed button only if it is connected and not disabled, else use the fallback.
   - `sessions.ts`: guards for every field used. Map `elapsedSeconds` to a local start: `runningSince: Date.now() - elapsedSeconds * 1000`.
7. **`parts.tsx`**, moved without a change in behaviour. The existing `ExercisePanel` tests pass unedited.
   - `Parts({ parts })`: the `dl`, empty texts left out.
   - `competencyNames(ids, competencies)`: joined names with suffix and the "{n} not loaded, reload the page" part, or "No linked competencies."
   - `CompetencyPicker({ competencies, linked })`: the fieldset with its own `touched` state. The form's `onReset` gives it a new `key`, which replaces `setTouched([])`.
8. **`ExercisePanel`** gets optional `session?: { start?: (exerciseId: string) => void; error: Failure }`.
   - With `session` given, each active exercise has a solid button "Start" with `aria-label="Start {title}"`, before Edit and outside `<details>`. It is disabled while `start` is missing or a write is pending. Archived exercises have none. Without `session` there are no Start buttons.
   - `<Alert at={`start-${id}`}>` shows a failed start next to that button.
9. **`SessionPanel({ account, competencies, children })`.** `children: (session) => ReactNode`, rendered after the section in every state, so exercises stay usable if sessions fail to load. Pass `start` only when sessions are loaded, none is running, no finish form is open and no write is pending. Texts below are the contract for tests.
   - Heading "Practice session" (h2, `tabIndex={-1}`), section labelled by it.
   - Loading: "Loading your sessions…". Load failure: alert "Could not load your sessions." and button "Retry loading sessions". Never `role="status"` (e2e relies on one). No label may contain "Show" (e2e looks that up by substring).
   - **Nothing running:** form "Free practice": Mode (starts at Practice), `CompetencyPicker`, button "Start free practice".
   - **Running:** h3 with the exercise title or "Free practice"; "Practice · started {time}"; timer; `Parts` with Instructions, Materials, Success criteria and Competencies; buttons "Finish" and "Abandon" (quiet); hint "Finish or abandon this session before you start another."
   - **Timer:** `role="timer"`, "4:05" or "1:04:05", updated each second from `runningSince`, interval cleared on unmount. It is display only: no request, no stored ticks.
   - **Finish** replaces the two buttons with form "Finish session": "Duration (minutes)" (number, 1–1440, required, focused), "Result" (Not set, Struggled, Mostly worked, Confident), "Reflection" (textarea), buttons "Save session" and "Back".
   - Fill the duration once, on pressing Finish: elapsed minutes rounded, at least 1. Above 1440 leave it empty and add "This session ran for more than a day. Enter the minutes you practised."
   - Send `outcome: null` for Not set. Keep the session from when Finish was pressed in state and render the form from it, so a reload after 409 cannot remove typed text.
   - After success, in a `<div aria-live="polite">` that is always present: "Session saved." or "Session abandoned.". Clear it on the next start or finish.
   - **History:** one `<details>` with summary "History ({n})", closed at first, holding ended sessions as `ul.item-list`. None: "No sessions yet."
   - Each entry is a `<details>`: summary with h3 title or "Free practice", then "{date} · Practice · 25 min · Confident". Without a result, leave that part out. Abandoned: "{date} · Practice · Abandoned". Opened: Reflection, Instructions, Materials, Success criteria, Competencies.
   - Errors: 0 "Could not reach the server.", 400 "Check the duration and the text length.", 401 "You are signed out. Reload the page to sign in." (on finish followed by "Copy your reflection before you reload."), other "Something went wrong. Try again."
   - 404 on start: "This exercise or a competency is no longer available. Reload the page." 404 elsewhere: "This session no longer exists."
   - 409 on start: "A session is already running." 409 on finish: "This session already ended elsewhere. Copy your reflection before you go back." 409 on abandon: "This session already ended elsewhere."
   - Focus: Start, Save session and Abandon move to the "Practice session" heading; Finish to Duration; Back to "Finish", or the heading if it is gone. builder: confirm it can fail first.
10. **`App.tsx`:** inside `CurriculumPanel`, `SessionPanel` with `ExercisePanel` as its child.
11. **Styles.** Drop the `.item-list` prefix from the `dl`, `dt` and `dd` rules. Timer with `font-variant-numeric: tabular-nums`. Existing tokens only.
12. **Frontend tests** (stubbed `fetch`):
    - loading, load error with exercises still rendered, retry, empty history
    - start free practice: exact body and CSRF header; start from an exercise sends only `exerciseId`
    - Start disabled while running; none on archived exercises; a failed start shows its alert at that exercise
    - resume: a loaded running session shows title, text and timer from `elapsedSeconds`; the timer moves with fake timers (builder: confirm it can fail first)
    - finish with the defaults only; with changed duration, result and reflection; more than a day leaves the duration empty
    - 0, 400 and 409 keep typed input, also when the reload says the session ended; abandon
    - history shows result, abandoned state and the old exercise text (builder: confirm it can fail first, it relies on jsdom's `<details>`)
    - focus (builder: confirm it can fail first)
13. **`e2e/auth.spec.ts`** (CI only), before Kata one is archived at line 97: start it, see the "Practice session" heading focused, reload, see it still running, finish with a result, see it in the history. After the archive step, check that the history entry still has the instructions. Scope lookups to the "Practice session" region.
14. **README** status line: add practice sessions.

## Decided while building
- `api.rs` also shares `update_status` (`Update` to status code), so exercises and sessions use one mapping.
- `parts.tsx` also exports `exerciseParts` and `unknownLinks`: both cards list the same four texts.
- `usePanel` also moves focus away from a disabled button that still holds it. Some browsers keep it there, so the heading would never get it.
- No Start while the finish form is open, even if the session ended elsewhere. Otherwise the form of the old session would hide the new one.

## Risks
- Moving code out of `ExercisePanel` and changing `usePanel` and `form.tsx` can break shipped cards. Their existing tests must pass unedited.
- The diff will pass `max_diff_lines = 800`, mostly tests.
- An image with migration 0004 cannot be rolled back to the old binary. Back up `/data` before upgrading.
- The browser test runs only in CI.

## Left out deliberately
- Evidence and uploads — the ticket says none are required, and there is no attachment storage yet.
- Pause and resume of the timer — the duration can be corrected by hand.
- A form to log a practice on a past date — Start, Finish and a typed duration log one for today.
- Changing competencies of a session started from an exercise — it takes the exercise's own.
- Editing or deleting ended sessions, history filters, paging.
- Event delivery, XP and Journey — later tickets read `outbox_events`.
- A client router — the page has none; "navigation" is covered by server state.

## Proof
```bash
cd backend && CARGO_HOME="$PWD/target/cargo-home" cargo test --locked --offline --no-fail-fast --lib --test practice --test curriculum --test architecture
cd frontend && ./node_modules/.bin/vitest run --reporter=verbose src
```

## Open questions
- [x] May more than one session run at the same time? The docs do not say. Default: no, one per user. A second start is refused until the first is finished or abandoned. → no, one per user. A second start is refused until the first is finished or abandoned (default)
- [x] Which results can the learner choose? Default: Struggled, Mostly worked and Confident, as in the user journey UJ-03, or none. → Struggled, Mostly worked and Confident, as in the user journey UJ-03, or none (default)
- [x] May the typed duration be longer than the time since Start? Default: yes, 1 to 1440 minutes, so a practice done without the timer can be logged. → yes, 1 to 1440 minutes, so a practice done without the timer can be logged (default)
- [x] The change will exceed the 800-line diff limit. Split it into backend and UI changes? Default: no, one change. → no, one change (default)
- [x] May this change add migration `0004_learning_sessions.sql` with the `outbox_events` table, and extend `frontend/e2e/auth.spec.ts`? → approved, go ahead with the plan as written. Migrations 0001 to 0003 and all gate configs stay untouched
