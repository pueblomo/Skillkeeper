CH-39-p0-s2-support-safe-local: Safe local attachments and learning evidence

## Summary
Learners can add files to a practice session, download them and remove them. A new backend module `attachments` stores the bytes in the data directory and the metadata in SQLite. The practice module links them to sessions, and foreign keys keep referenced files safe, also for later modules. No new dependency.

Plan: `docs/changes/CH-39-p0-s2-support-safe-local/plan.md`

Needs owner review: migration 0006, `Cargo.toml` (more features of the existing `tokio`, `Cargo.lock` unchanged) and `compose.yml` (`SKILLKEEPER_MAX_UPLOAD_MB`, default 25). Back up `/data` before upgrading: the old binary rejects a database with migration 0006.

## Requirements
Backend tests are in `backend/tests/attachments.rs` unless another file is named. UI tests are in `SessionPanel.evidence.test.tsx`.

| # | Code | Test |
| - | ---- | ---- |
| 1 | `session/evidence.rs` add | every_supported_type_\*, ended_sessions_\* |
| 2 | `attachments/store.rs` receive | ids_are_random_\*, invalid_names_\*, another_users_ids_\* |
| 3 | migration 0006, `attachments/repository.rs` record | every_supported_type_\*, ids_are_random_\* |
| 4 | `store.rs` receive | a_broken_upload_\* (bytes reach the disk before the request ends) |
| 5 | `main.rs`, `lib.rs` | `process.rs` a_bad_upload_limit_\*, the_upload_limit_\* |
| 6 | `store.rs` receive | a_file_may_have_exactly_\*, `process.rs` the_upload_limit_\* |
| 7 | `attachments/domain.rs` | unsupported_types_\*, unit tests in `domain.rs` |
| 8 | `store.rs` receive | invalid_names_\*, names_are_trimmed_\* |
| 9 | `store.rs` `Unfinished` | a_broken_upload_\*, a_cancelled_upload_\*, `store.rs` a_stalled_upload_\* |
| 10 | `store.rs` open | evidence_survives_a_restart_\* |
| 11 | `attachments/api.rs` | every_supported_type_\*, names_are_trimmed_\* |
| 12 | `attachments/api.rs` | a_missing_file_\* |
| 13 | `evidence.rs` remove, `repository.rs` release | removing_evidence_\*, a_file_stays_\* |
| 14 | migration 0006 | the_database_protects_\* |
| 15 | owner in every query | another_users_ids_\* |
| 16 | `identity::router` | evidence_needs_the_cookie_\* |
| 17 | `store.rs`, migration 0006 | evidence_survives_a_restart_\* |
| 18 | `Evidence.tsx`, `SessionPanel.tsx` | all groups, `e2e/auth.spec.ts`, `SessionPanel.lateUpload.test.tsx` |
| 19 | `Evidence.tsx` with its own `usePanel` | "explains a failure with …", "does not keep a session from being finished …", `SessionPanel.lateUpload.test.tsx` |
| 20 | `Evidence.tsx`, `styles.css` | loading, uploading and removing groups; width and themes in `e2e/auth.spec.ts` |

## Checked by hand
- The browser tests ran locally against the release build with an older installed Chromium (1228 instead of 1260), through a config outside the repo: 3 passed.
- In the same browser: no horizontal overflow at 1280, 375 and 320 px in light and dark with a 120-character name, all controls at least 44 px high, focus after upload, removal, failed retry and good retry, finishing and typing during a slow upload.
- The UI tests can fail: without the `<details>` toggle handler all fail, without the focus target the removal test fails.
- After the UI/UX fixes, in the same browser at 1280, 375 and 320 px: 8 px below the open summary (the focus ring needs 7), equal spacing in the running session and the history, sizes on one line, no overflow in light and dark. During an upload the file button has the colours of the disabled Upload button.
- The size limit in the hint stays on one line at every hint width from 200 to 420 px, on a static page with the real `styles.css`. Before the fix it broke from 306 to 334 px.

## Resource impact
An upload is streamed, so memory does not grow with the file. Disk use is bounded per file, not in total.

## Open findings
CI, CodeQL (rust), 8 `rust/log-injection` errors. All are in test code, none in the product. An assertion message prints a server answer that the test read from a raw socket.
- error, `backend/src/attachments/store.rs` 206: fixed, the message is gone
- error, 7 places in `backend/tests/process.rs` (lines 360, 372, 373, 382, 383, 389, 395): **open, needs human approval**. These are the tester's locked lines, so the builder may not change them. CodeQL (rust) stays red until then.

The change to approve in `the_upload_limit_is_reported_and_enforced`: remove the message argument (`"{listed}"`, `"{refused}"`, `"{accepted}"`) from these seven `assert!` calls. What they check stays the same. The older tests in this file already assert on answers without a message.

Tried on a copy outside the repo with CodeQL 2.27.7, the version CI used, and the `security-extended` queries:
- before: the 8 errors above
- with both changes: `gates.py sarif` passes without blocking results, and all 9 tests in `process.rs` pass

Code review, run 330 round 1:
- minor, the same seven assertions in `backend/tests/process.rs`: declined: they are the tester's locked lines, and no human approval came with this round. It stays open until a human approves the change above. The rule and the gate are not touched.

CI, CodeQL (rust) failed again on 0dd2b5d, run 338:
- error, the same seven assertions in `backend/tests/process.rs`: declined: they are the tester's locked lines, and this round brought no human approval either. No code changed in this round, so **CodeQL (rust) and the Quality Gate stay red**.
- Another builder round cannot fix this. A human has to approve the change above, then the tester can make it.

Reproduced on copies outside the repo, with CodeQL 2.27.7 and the `security-extended` queries:
- this branch as it is: `gates.py sarif` fails with exactly these 7 `rust/log-injection` errors
- with only the message argument removed from the seven calls: `gates.py sarif` passes with no blocking results, and all 9 tests in `process.rs` pass

UI/UX review, round 1, all in `styles.css`:
- minor, focus ring over the text below the open section: fixed
- nit, disabled file input looks enabled: fixed
- nit, file size breaks between number and unit: fixed
- nit, different spacing in the history: fixed

UI/UX review, round 2:
- nit, size limit in the hint breaks between number and unit: fixed in `Evidence.tsx` and `styles.css`

Code review, round 1:
- major, an upload that ends after its session was saved is lost silently: fixed in `SessionPanel.tsx`, `Evidence.tsx` and `usePanel.ts`, tested in `SessionPanel.lateUpload.test.tsx`
- nit, README table reformatted: fixed, the table is as on `main`

UI/UX review, round 4:
- minor, the late upload alert can be read as being about the running session: fixed in `SessionPanel.tsx`, the text now says "the ended session"

Code review, round 2:
- major, a failure already seen comes back as a new alert after Save: fixed in `SessionPanel.tsx`, tested for Save and Abandon in `SessionPanel.lateUpload.test.tsx`
- minor, an older file list can set the count back: fixed in `Evidence.tsx`, tested with a held-back list in the same file

## Decisions made without the human
- An upload that fails after its session was saved or abandoned is named in the practice panel, not in the closed history entry. A failure that was already visible before Save or Abandon is not repeated. Requirement 19 in `spec.md` has this exception now.
- `usePanel` ignores the answer of an older load. This also applies to the curriculum and exercise panels.
- `receive` has no `headers` argument. The body's size hint already holds the `Content-Length`.
- Creating and renaming a file are short blocking calls. Otherwise a cancelled request could leave a file behind.
- A request body that breaks off is answered with 400 `invalid_input`, if the client is still there.
- `styles.css` has a few rules more than `design.md` lists. The UI/UX review asked for them.

## Follow-ups
- Issue #29: backup, export and reconciling complete files that have no database row.
