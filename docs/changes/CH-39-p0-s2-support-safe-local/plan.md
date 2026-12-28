---
id: CH-39-p0-s2-support-safe-local
stage: plan
status: accepted
---

# Safe local attachments and learning evidence — plan

## Summary
Learners can add files to a practice session, download them and remove them. A new backend module `attachments` stores the bytes in the data directory and the metadata in SQLite. The practice module links them to sessions, and foreign keys keep referenced files safe, also for later modules. No new dependency. Schema, API, type table and limits are in `spec.md`; build to them exactly.

UI/UX: required

## Files that change
- `backend/migrations/0006_attachments.sql` (new) — the SQL from `spec.md`
- `backend/Cargo.toml` — `tokio` features `fs`, `io-util`, `time`; `Cargo.lock` must not change
- `backend/src/attachments.rs` (new) — module root and what other modules may use
- `backend/src/attachments/domain.rs` (new) — file types and content check
- `backend/src/attachments/store.rs` (new) — files on disk
- `backend/src/attachments/repository.rs` (new) — queries on `attachments`
- `backend/src/attachments/api.rs` (new) — download route
- `backend/src/practice.rs` — `router` also takes the attachment store
- `backend/src/practice/session.rs` — `mod evidence`; merge its router
- `backend/src/practice/session/evidence.rs` (new) — list, upload and remove routes
- `backend/src/practice/session/repository.rs` — evidence queries, `evidence_count`
- `backend/src/lib.rs` — `app_with_uploads`, default limit, module comment
- `backend/src/main.rs` — read `SKILLKEEPER_MAX_UPLOAD_MB`
- `backend/tests/attachments.rs` (new) — HTTP tests for requirements 1 to 17
- `backend/tests/process.rs` — the setting, in new tests
- `frontend/src/shared/api/evidence.ts` (new) — types, list, upload, remove, download address
- `frontend/src/shared/api/sessions.ts` — `evidenceCount`
- `frontend/src/features/practice/Evidence.tsx` (new) — the evidence section
- `frontend/src/features/practice/SessionPanel.tsx` — shows it in two places
- `frontend/src/features/practice/SessionPanel.evidence.test.tsx` (new) — UI tests
- `frontend/src/features/practice/SessionPanel.test.tsx` — fixture gets `evidenceCount: 0`
- `frontend/src/features/practice/SessionPanel.conflict.test.tsx` — same
- `frontend/src/features/practice/SessionPanel.states.test.tsx` — same
- `frontend/src/App.sessions.test.tsx` — same
- `frontend/src/styles.css` — only what the evidence list needs, existing tokens
- `frontend/e2e/auth.spec.ts` — extend the one test
- `compose.yml` — pass `SKILLKEEPER_MAX_UPLOAD_MB` through, default 25
- `README.md` — status line, the setting, where files are stored

## Code map
- `backend/src/lib.rs:63-100` `app` — composition; becomes a call to `app_with_uploads`
- `backend/src/main.rs:5-52` `variable`, `main` — how settings are read and refused
- `backend/src/database.rs:7-22` `open_database` — the pool; its `connect_options().get_filename()` gives the data directory
- `backend/src/web.rs:14-58` `ApiError`, `INVALID`, `NOT_FOUND`, `Created`, `internal`, `now`, `random_hex` — reuse
- `backend/src/text.rs:7-11` `name` — trims, 1 to 120 characters, no control characters; reuse
- `backend/src/identity/api.rs:58-86` `router` — cookie, CSRF, `no-store` for all merged routes
- `backend/src/identity/api.rs:264-294` `authenticate` — runs before a body is read
- `backend/src/practice.rs:12-15` `router` — merges the practice routers
- `backend/src/practice/api.rs:22-23` `Db`, `User`; `:89-95` `write_error` — foreign key violation to 404
- `backend/src/practice/session/api.rs:19-26` `router` — route layout to copy
- `backend/src/practice/session/repository.rs:8-69` `Session`, `sessions` — add the count here
- `backend/migrations/0004_learning_sessions.sql:4-23` `learning_sessions` — `UNIQUE (owner_id, id)` is the link target
- `backend/tests/practice.rs:26-190` `Server`, `Login`, `Reply`, helpers — copy the pattern into the new test file
- `backend/tests/practice.rs:1290-1413` — restart, cross-owner and auth test patterns
- `backend/tests/process.rs:10-19` `command`, `:65-163` `running` — real process tests
- `backend/tests/architecture.rs:9-53` — `domain.rs` must not name axum or sqlx
- `frontend/src/shared/api/http.ts:20-124` `ApiFailure`, `request`, `body`, guards, `write` — reuse
- `frontend/src/shared/api/sessions.ts:8-43` `Session`, `listSessions`
- `frontend/src/shared/ui/usePanel.ts:9-107` — `fetchAll` must keep its identity; `write` reloads after success, 404 and 409
- `frontend/src/shared/ui/form.tsx:24-31` `Alert`
- `frontend/src/features/practice/SessionPanel.tsx:186-221` `HistoryEntry`, `:365` running session's texts, `:417` its use
- `frontend/src/features/practice/SessionPanel.test.tsx:17-73` fixtures, `:97-142` in-memory server — pattern
- `frontend/src/styles.css:3-31` tokens, `.field`, `.field-hint`, `.form-error`, `.item-list`, `.actions`, `.button-quiet`, `summary`
- `frontend/e2e/auth.spec.ts:98-141` — the practice part of the single signed-in flow

## Order of work
1. **Migration.** Then `touch backend/src/database.rs`: cargo may not notice a new migration file. Never edit 0001 to 0005.
2. **`attachments/domain.rs`** with unit tests: every extension in upper and lower case, no extension, `.svg`, `.html`, `a.png.exe`; right, wrong and too short heads.
3. **`attachments/store.rs`**: `Attachments`, cloneable, with pool, directory, size limit and idle time (60 s).
   - `open(pool, max_bytes) -> io::Result`: the directory is `attachments` beside the database file. Create it. Delete only files ending in `.part`.
   - `receive(name, body)`: name via `text::name`, then refuse `/` and `\`; type; `Content-Length` above the limit is 413 at once. Built without the planned `headers` argument: the body's `size_hint` already carries the `Content-Length`.
   - Creating and renaming use blocking `std::fs` calls: a request cancelled while another thread does them could leave a file that no guard deletes.
   - Read with `std::future::poll_fn` and `axum::body::HttpBody::poll_frame`, each frame inside `tokio::time::timeout`. Check the size before each write. Hash with `sha2`. Keep the first 12 bytes. For text, look for a NUL byte in every chunk.
   - Then: 0 bytes is 400, wrong content is 415. Call `flush()` before `sync_all()`: tokio's `sync_all` alone hides a failed write. Rename, sync the directory.
   - The result holds the metadata and a guard. The guard's `Drop` deletes its current path, `.part` or final. `keep()` releases it.
   - `remove(id)`: delete the file, log a failure with `eprintln!`, never fail the request.
   - Unit test with a body that never sends and a 10 ms idle time: 408, directory empty.
4. **`attachments/repository.rs`** and what `attachments.rs` exposes. Queries bind `owner_id`.
   - `record(connection, owner_id, upload, now)`: insert.
   - `release(connection, owner_id, id) -> bool`: delete the row. A foreign key violation means "still used", so `false`.
   - `find(pool, owner_id, id)`: name and media type.
5. **`attachments/api.rs`**: `GET /attachments/{id}`. Look the row up first, then use the id from the row for the path.
   - `ServeFile::new(path).try_call(request)` streams the file and handles ranges. Set `Content-Type` from the row on success.
   - `Content-Disposition: attachment; filename*=UTF-8''…`. Percent-encode every byte except ASCII letters, digits, `-`, `.` and `_`.
   - File missing: log the id, answer 404 `not_found`.
6. **`practice/session/evidence.rs`**, one path `/sessions/{id}/evidence/{file}` for POST (a name) and DELETE (an id).
   - POST: session owned, else 404. `receive`. Then a `tokio::spawn`ed task: begin, `record`, insert the link, commit, `keep()`. Map errors with `write_error`.
   - DELETE: also in a spawned task: delete the link (0 rows is 404), `release`, commit, then `remove` if released.
   - GET: 404 for a session that is not the user's, also when it would be empty.
   - `sessions` gets `evidence_count` as a subquery over owner and session.
7. **`lib.rs` and `main.rs`.** `app(static_dir, auth)` calls `app_with_uploads(static_dir, auth, DEFAULT_MAX_UPLOAD_MB)`. `main` calls the second one with the setting. Add the line to `compose.yml`.
8. **Backend tests** in `tests/attachments.rs`, over HTTP only, so they compile before the build. After each refusal check the rows and that the directory is empty.
   - upload and download each type; bytes, headers and stored SHA-256 match; names with spaces, umlauts, quotes and `%`
   - exactly 25 MB passes; one byte more is 413, with `Content-Length` and as a stream without it
   - unsupported, missing and wrong extension; `Content-Type` of the request ignored; empty file; 121 characters; control character
   - names `..%2F..%2Fx.png`, `%2Fetc%2Fx.png`, `a%5Cb.png` are 400; ids such as `..%2Fskillkeeper.db` on download and remove are 404
   - a body that fails halfway, and a request dropped halfway: no row, no file
   - restart: file, list and count are still there; a planted `.part` file is gone; a planted complete file stays
   - file deleted from disk: download 404; list, session list and completion work
   - remove: link, row and file gone; a second time 404. Attachment linked to a second session by SQL: remove from the first keeps the file, remove from the second deletes it
   - SQL: deleting a linked attachment fails, linking across owners fails
   - two users: list, upload, download and remove with the other's ids are 404; a's session with b's attachment too
   - no cookie 401; missing or wrong CSRF 403
   - upload to a completed and an abandoned session; `evidenceCount`
   - `process.rs`: `SKILLKEEPER_MAX_UPLOAD_MB` as `0`, `1025`, `-1`, `1.5`, `x` and empty fails startup and is named; `1` is reported as `maxBytes` 1048576 and enforced
9. **`shared/api/evidence.ts`**
   - `listEvidence(sessionId, signal)` with guards for every field.
   - `uploadEvidence(csrf, sessionId, file, maxBytes)`: a larger file throws `ApiFailure(413)` without sending. Otherwise `request` with the file as body and `encodeURIComponent(file.name)`.
   - `removeEvidence`, `attachmentUrl(id)`.
10. **`Evidence.tsx`**, props `csrfToken`, `sessionId`, `count`. Texts below are the contract for tests.
    - `<details>` with summary "Evidence ({n})". The content mounts when first opened and stays mounted, so a chosen file survives closing.
    - The number is the loaded one once loaded, else `count`.
    - Loading: "Loading your files…". Failure: alert "Could not load your files." and button "Retry loading files".
    - Empty: "No files yet."
    - List `ul.item-list`: link with the file name (`href` from `attachmentUrl`, `download`), size ("340 KB", "2.4 MB"), quiet button "Remove" with `aria-label="Remove {name}"`.
    - Remove asks `window.confirm('Remove {name}? The file is deleted from Skillkeeper.')`. Cancel sends nothing.
    - Form: file input "Add a file", required, `accept` from `extensions`; hint "{PNG, JPG, …} up to {25} MB."; button "Upload". The hint is linked with `aria-describedby`.
    - `<div aria-live="polite">`, always present once loaded: "Uploading {name}…", "{name} added.", "{name} removed.".
    - Errors: 0 "Could not reach the server.", 400 "This file is empty or its name is not allowed. Use up to 120 characters without slashes.", 401 "You are signed out. Reload the page to sign in.", 408 "The upload stopped. Try again.", 413 "This file is too large.", 415 "This file type is not supported, or the content does not match the name.", other "Something went wrong. Try again."
    - 404: "This session no longer exists." on upload, "This file is already removed." on remove. The remove alert sits above the list, because its entry may be gone.
    - A failed upload keeps the chosen file. Success resets the form.
    - Focus: after Upload it stays on the button; after Remove it moves to the file input.
    - An upload can end after its session (review round 1). `usePanel.write` returns the failure's message and `Evidence` reports each upload through `onUpload`, also when it is unmounted. See step 11.
    - No label may contain "Show": the browser test looks that word up.
11. **`SessionPanel.tsx`**: `Evidence` after `Parts` on the running session with `key={current.id}`, outside the finish form, and after `Parts` in `HistoryEntry`.
    - It keeps the last upload of each running session, since Save does not wait for it (review round 1).
    - Added: the sessions load again, so the history count is right. An open history entry loads its files again.
    - Failed after Save or Abandon was pressed, and the session has ended: alert "{name} was not added to the ended session {title}. {message}" in the panel. It goes when a session starts or a file is added to that entry.
    - A failure from before that was already seen in the section. `complete` and `abandon` drop it, so it is not repeated (review round 2).
    - `usePanel` ignores the answer of an older load, so a late list cannot bring an ended session back. `Evidence` takes its count from the shown list for the same reason (review round 2).
12. **Frontend tests** in `SessionPanel.evidence.test.tsx`, through `SessionPanel` so the file loads before the build.
    - closed at first and no evidence request; opens, loads, lists (builder: confirm it can fail first, it relies on jsdom's `<details>` toggle)
    - load failure and retry; the session can still be finished
    - upload sends the raw file, encoded name and CSRF header; count and list update; form is reset
    - too large sends nothing; 0, 400, 408, 415 and 500 show their text; Save session still works after each
    - remove with confirm and with cancel; 404 on remove
    - evidence in a history entry
    - typed reflection stays during and after an upload
    - focus (builder: confirm it can fail first)
    - `SessionPanel.lateUpload.test.tsx` (builder): an upload that ends after its session was saved or abandoned
13. **`e2e/auth.spec.ts`** (CI only): in the running Kata session upload a small text file, reload, download it and compare the bytes, finish, see "Evidence (1)" in the history entry.
14. **README.** Status line. The setting. Files are in `attachments/` beside the database: back up both together, with the server stopped.

## Risks
- Deleting real evidence. Guards: the start sweeps only `.part` files, the database refuses to delete linked attachments, and the UI confirms.
- A cancelled request between commit and `keep()` would delete a committed file. That is why this part runs in its own task.
- `evidenceCount` is checked strictly in the UI, so the four fixtures must have it. Adding it is harmless before the build.
- An image with migration 0006 cannot be rolled back to the old binary. Back up `/data` before upgrading.
- The diff will pass `max_diff_lines = 800`, mostly tests.
- The browser test runs only in CI.

## Left out deliberately
- Linking an already stored file to a second session — no screen needs it. The tables allow it.
- Links and notes as evidence — the ticket is about files, and the reflection holds text.
- Previews and thumbnails — downloading is enough to compare work now.
- Upload progress in percent, resumable and multiple uploads — files are small.
- A total quota — one trusted account.
- Backup, export and reconciling stray files — issue #29.

## Proof
```bash
cd backend && CARGO_HOME="$PWD/target/cargo-home" cargo test --locked --offline --no-fail-fast --lib --test attachments --test practice --test process --test architecture
cd frontend && ./node_modules/.bin/vitest run --reporter=verbose src
```

## Open questions
- [x] Which file types are supported? Default: PNG, JPG, GIF, WebP, PDF, MP3, M4A, WAV, OGG, MP4, WebM, TXT and MD. Other files are refused with a message. → PNG, JPG, GIF, WebP, PDF, MP3, M4A, WAV, OGG, MP4, WebM, TXT and MD. Other files are refused with a message (default)
- [x] How large may one file be by default? Default: 25 MB, changeable from 1 to 1024 MB with `SKILLKEEPER_MAX_UPLOAD_MB`. → 25 MB, changeable from 1 to 1024 MB with `SKILLKEEPER_MAX_UPLOAD_MB` (default)
- [x] The change will exceed the 800-line diff limit. Split it into backend and UI changes? Default: no, one change. → no, one change (default)
