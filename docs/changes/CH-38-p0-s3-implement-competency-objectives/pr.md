CH-38-p0-s3-implement-competency-objectives: Competency objectives, rubrics and confirmed mastery

## Summary
Each competency gets a "Mastery" part in the existing list. There the learner writes criteria per dimension and level, assesses themselves in two steps, and sees the current levels and the full history.

Every confirmed assessment is a new row with its own copy of the criteria. The current level is read from the newest row, so practice, waiting or rubric edits cannot change it.

Plan: `docs/changes/CH-38-p0-s3-implement-competency-objectives/plan.md`

Evidence of an assessment is a text (a description or a link), shown as plain text. Files stay linked to practice sessions only.

## Requirements and where they are met

| Requirements | Code | Tests |
| --- | --- | --- |
| 1–4 rubric, versions | `curriculum/rubric/`, `curriculum/domain.rs` | `backend/tests/mastery.rs`: rubric tests, domain unit tests |
| 5, 6, 9, 10 what can be assessed | `mastery/domain.rs`, `mastery/api.rs` | types, bounds, invalid and unconfirmed assessments |
| 7, 8 current level, `null` is not 0 | `mastery/domain.rs` `current`, `mastery/repository.rs` `history` | unassessed, latest counts; page: "not assessed" |
| 11, 12 own copy of the criteria | `mastery/repository.rs` `confirm` | copy survives rubric, name, type and status changes |
| 13, 14, 18 add only, no duplicates, one event | `confirm` in one `BEGIN IMMEDIATE` transaction | 405 on other methods, repeated and simultaneous requests, events; `backend/tests/mastery_event.rs`: a failing event insert stores nothing |
| 15 practice and time change nothing | nothing in `practice` touches these tables | every session result, abandon, ten years back |
| 16, 17 owner, session, CSRF | `owner_id` in every query, composite foreign keys, `identity::router` | second user on all four routes, mixed-owner inserts, 401 and 403 |
| 19–23 page | `features/mastery/`, `CurriculumPanel.tsx`, `App.tsx` | `App.mastery.test.tsx`, `App.mastery.focus.test.tsx`, `App.mastery.rubric.test.tsx` |
| 24 keyboard and 375 px | same, `styles.css` | focus tests, `frontend/e2e/auth.spec.ts` |

## Checks run locally
- `cargo test --locked --offline --workspace --all-features`: all pass, 17 of them in `tests/mastery.rs` and 1 in `tests/mastery_event.rs`.
- `cargo fmt --check` and both clippy checks: clean.
- `vitest run` with coverage: 266 pass, 99.74 % lines, 95.34 % branches.
- Prettier, ESLint, `tsc -b`, `vite build`, `gates.py policy` and the CI script tests: pass.
- Round 1 only, not repeated after the review fixes: the three Playwright tests ran against the real server (debug build) with the locally cached Chromium, not the version CI installs: all pass.
- Also round 1: in that browser, the focus table of `design.md` for the forms, and no sideways scrolling at 375 and 1280 px in light and dark, including a 300-character criterion without spaces.
- Each focus test was seen failing with its focus code removed.
- After the review fixes, in the cached Chromium with a stubbed API, at 375 and 1280 px in light and dark: 24 px above the second dimension against 12 px between levels, a long level text ends in "…" before the arrow, no sideways scrolling.
- The two new rubric tests failed before the fix. The new event test fails when the event is written after the commit.
- CodeQL (rust) 2.27.7, the version CI used, with `security-extended`, on copies outside the repo. Before the CI fix: `gates.py sarif` fails with the one finding CI reported. After it: no blocking results.
- After the CI fix only `tests/mastery_event.rs`, `cargo fmt --check` and clippy (all targets) were run again: all pass.
- Not run locally: dependency audits, CodeQL (javascript-typescript), Gitleaks, image build, Rust coverage. They are CI only.

## Security, dependencies, resources
- No new dependency and no lockfile change.
- New migration `0007_mastery.sql` with four tables. 0001–0006 are untouched. **It needs owner review.**
- Back up `/data` with the server stopped before upgrading: an older binary refuses a database with this migration.
- `frontend/e2e/auth.spec.ts` only gets one more journey. No authentication code changes.
- The start page sends no extra requests. The mastery part loads two when first opened.

## Open findings
None open, none declined. Round 1:

`review.md`
- 1, minor, "Add criterion" copies a dimension the type does not allow: fixed. It copies only an allowed one.
- 2, minor, the rubric editor shows one dimension and saves another: fixed. The row's current value is always offered.
- 3, minor, no test for one transaction: fixed. `backend/tests/mastery_event.rs` makes the event insert fail.

`design-review.md`
- 1, minor, the second dimension looks like one more level: fixed. More space above it.
- 2, minor, the chosen level is cut off at 375 px: fixed. It ends in "…".

CI, CodeQL (rust)
- `rust/cleartext-logging` (7.5), `backend/tests/mastery_event.rs` 76: fixed. Test code only. An assertion message printed the setup answer, which holds the CSRF token. It now prints only the status; what it checks is the same.

## Decisions made without the human
- `http.ts` got a small guard `flag` for booleans, because `met` is the first boolean in a list the page reads.
- `curriculum.rs` does not re-export the type `Rubric`: nothing names it, and an unused import fails clippy.
- If the competency's type changes during step 2 so that the dimension no longer fits, the form returns to step 1 with the typed text.
- Ticks are cleared when another dimension is chosen in step 1. Level, notes and evidence stay.

## Follow-ups
- If the reload after a 409 on Confirm fails, the page says both "Could not load the mastery." and that the data "were reloaded". Nothing wrong is stored. Reword both, here and for the prerequisites.
- Files as evidence of an assessment. Today files can only be linked to practice sessions. A migration can add a link table without touching stored assessments.
