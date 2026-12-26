CH-40-p0-s2-implement-session-player: Session player

Add practice sessions to the `practice` backend module (one migration, four routes) and a "Practice session" card between Competencies and Exercises. A user has one running session at a time. It is stored on the server, so it survives reloads and restarts. Sessions point at the exercise revisions that are already stored, so later edits cannot change history. No new dependency.

Plan: `docs/changes/CH-40-p0-s2-implement-session-player/plan.md`

## Requirements
Backend tests are in `backend/tests/practice.rs`. Frontend tests are `SessionPanel.test.tsx`, `SessionPanel.states.test.tsx`, `SessionPanel.conflict.test.tsx`, `ExercisePanel.start.test.tsx` and `App.sessions.test.tsx`.

| Requirement | Code | Test |
| --- | --- | --- |
| 1, 4 start and snapshot | `session/repository.rs` `start_exercise`, `start_free` | `starts_free_practice_with_defaults_and_with_mode_and_competencies`, `a_session_keeps_the_exercise_as_it_was_at_the_start` |
| 2, 10, 11 transitions | `complete`, `abandon`, `repeated` | `an_ended_session_accepts_only_the_same_request_again` |
| 3 one running session | index `learning_sessions_running`, `write_error` | `only_one_session_runs_per_user`, `two_starts_at_the_same_time_leave_one_session` |
| 5, 6 refused starts | `session/api.rs` `start` | `a_refused_start_writes_nothing` |
| 7, 8, 9 result | `session/api.rs` `complete` | `completing_stores_the_result_and_one_event`, `a_refused_completion_leaves_the_session_running` |
| 12 one event | `complete`, unique key on `outbox_events` | `two_completions_at_the_same_time_write_one_event` |
| 13 list and restart | `sessions` | `sessions_survive_a_restart_and_are_listed_newest_first` |
| 14 owner scope | every query binds `owner_id` | `another_users_sessions_behave_like_unknown_sessions` |
| 15 cookie and CSRF | `identity::router` | `session_requests_need_the_cookie_and_writes_the_csrf_token` |
| 16 to 20 UI | `SessionPanel.tsx`, `ExercisePanel.tsx` | the five frontend files, `e2e/auth.spec.ts` |

## Evidence
- Every `[[check]]` command in `.sdlc/sdlc.toml` ran locally and passed in round 1, with 76 Rust tests.
- Round 2 changed only the frontend. Its format, lint, type, test, coverage and build checks and the policy check ran again and passed: 162 frontend tests, 98.77 % statement coverage. The Rust checks and `e2e/auth.spec.ts` were not repeated.
- In round 1, `e2e/auth.spec.ts` passed locally, unedited, in installed Chrome with a debug build of the server. CI runs it with its own browser and a release build.
- Round 3 changed one frontend message. The same frontend checks and the policy check passed again: 163 frontend tests, 98.77 % statement coverage. The Rust checks and `e2e/auth.spec.ts` were not repeated, and the new text was not viewed in a browser.
- Checked in Chrome at 1280, 375 and 320 px, light and dark, with 120-character unbroken names: no horizontal overflow, no control under 44 px.
- Checked with two tabs: finish and start conflicts keep typed text and explain themselves. Round 2 repeated the refused exercise start at 1280 px light and 375 px dark: one alert, in view under the focused heading.
- Local Node may differ from the version 24 that CI uses.

## Dependencies, security, resources
- No dependency, lockfile, workflow or gate change.
- New migration `0004_learning_sessions.sql`: needs owner review. An older binary refuses a migrated database, so back up `/data` before upgrading.
- The timer runs in the browser and sends nothing. The history is one request with two queries.

## Open findings
none

UI/UX review, round 1:
- minor, a refused exercise start moved the user away from its explanation: fixed. When a session turns out to be running, the alert is shown under the "Practice session" heading and no longer at the exercise.

Code review, round 1:
- minor, the signed-out message on Save led the user to a reload that deletes the reflection: fixed. It now ends with "Copy your reflection before you reload."

## Decisions made without the human
- The signed-out message on Save adds its warning after the existing text. The review's wording replaces that text, which would need a change to a locked test.
- No Start on exercises while the finish form is open, even if that session ended elsewhere.
- Focus also leaves a disabled button that still holds it (`usePanel`, shared by all cards).
- `cursor: wait` on disabled buttons became `default` for all cards, as `design.md` asks.

## Follow-ups
- Page `GET /sessions` when Journey needs it or lists get slow (marked `shortcut:` in the code).
- Deliver `outbox_events` with its first consumer.
