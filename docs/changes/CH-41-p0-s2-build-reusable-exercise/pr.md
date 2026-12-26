CH-41-p0-s2-build-reusable-exercise: Exercise library and detail — plan

## Summary
Add a `practice` backend module (one migration, three routes) and an `ExercisePanel` below Competencies when signed in. Every save also stores a snapshot of that revision, so later sessions can point at what was practised. No new dependency.

Plan: `docs/changes/CH-41-p0-s2-build-reusable-exercise/plan.md`

## Requirements
| Req. | Code | Test |
| --- | --- | --- |
| 1–3 | `practice/api.rs`, `practice/repository.rs`, `0003_practice.sql` | `tests/practice.rs`: `creates_exercises_…`, `accepts_every_mode_…`, `links_are_shared_…` |
| 4–6 | `repository::update` | `edits_archives_and_reactivates_…`, `a_stale_revision_conflicts_…` |
| 7 | `links_and_snapshot` | `every_revision_is_kept_…` |
| 8 | `domain::list_filter` | `lists_only_active_exercises_…` |
| 9–11 | `checked` in `practice/api.rs`, serde types | `duration_is_a_whole_number_…`, `text_limits_…`, `missing_fields_…` |
| 12 | owner-bound queries, composite foreign keys, `write_error` | `another_users_ids_behave_like_unknown_ids` |
| 13 | routers merged inside `identity::router` | `requests_need_a_session_…` |
| 14–17, 19 | `ExercisePanel.tsx`, `usePanel.ts`, `styles.css` | `ExercisePanel.test.tsx`, `ExercisePanel.archived.test.tsx`, `e2e/auth.spec.ts` |
| 14, 18 | `CurriculumPanel` render prop, `App.tsx` | `CurriculumPanel.children.test.tsx`, `App.exercises.test.tsx` |

## Tests run by the builder
- `cargo test --workspace --all-features`: all pass, including the unchanged curriculum tests. Both clippy checks and `cargo fmt --check` pass.
- `vitest run`: 110 pass, including the unchanged CurriculumPanel tests. Line coverage is 99.71%.
- `eslint`, `tsc`, `prettier --check`, `gates.py policy`, CI script tests, `vite build` and the release build pass.
- Round 2 changed only the exercise form: the frontend checks were run again, the Rust, browser and layout checks below and above were not.
- `frontend/e2e`: 3 of 3 pass locally in Chromium against the release binary, through a temporary Playwright config outside the repo.
- Layout script in Chromium at 1280, 375 and 320 px, light and dark, with 120-character unbroken names and 2000-character texts: no horizontal overflow, no target below 44 px.
- The same script checked focus after create, conflict, cancel and Retry.
- Not checked: the "{n} not loaded, reload the page" text in a browser, and a real screen reader.

## Security and resources
- No dependency, workflow or lockfile change.
- Every query binds the owner. The database itself refuses a link between two users' items.
- A list request runs two queries. A save runs one short transaction with no outside call. Each save adds one snapshot row.
- New migration `0003_practice.sql`: an older binary refuses a database that has it. Back up `/data` before upgrading.

## Open findings
None open.
- Review 1, minor: a ticked competency was silently dropped if it was archived before the save. **fixed**: the form keeps offering it, with "(archived)", until it is saved or cancelled.

## Decisions made without the human
- `suffix` moved to `shared/ui/form.tsx`, as `design.md` asks. The plan had left it in `CurriculumPanel`.
- A small `number` guard joined the shared response guards, because revision and duration both need it.
- Archived competencies are only offered where already linked, or where the user changed their checkbox in the open form.

## Follow-ups
none
