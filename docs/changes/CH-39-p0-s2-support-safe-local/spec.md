---
id: CH-39-p0-s2-support-safe-local
stage: spec
status: draft
---

# Safe local attachments and learning evidence — spec

An **attachment** is a stored file with its metadata. **Evidence** is the link from a practice session to an attachment.

## Requirements
1. A signed-in user uploads a supported file to one of their own practice sessions, in any state (STARTED, COMPLETED, ABANDONED). The reply is 201 `{id}`.
2. The bytes are stored as `<data dir>/attachments/<id>`. The id is random, made by the server. No part of a path comes from the request.
3. The database holds owner, name, media type, byte size, SHA-256 and time. It holds no file bytes.
4. The upload is streamed to disk. It is never held in memory as a whole.
5. The size limit is `SKILLKEEPER_MAX_UPLOAD_MB` (1 MB = 1024 × 1024 bytes), a whole number from 1 to 1024, default 25. Another value stops startup with an error that names the variable.
6. A file of exactly the limit is accepted. One byte more gives 413 `too_large`, with or without a `Content-Length` header.
7. The type comes from the file name's extension, in any letter case. An unknown or missing extension gives 415 `unsupported_type`. So does content that does not match the extension. The request's `Content-Type` is ignored.
8. The name is trimmed, 1 to 120 characters, without control characters, `/` or `\`. Otherwise 400 `invalid_input`. An empty file is also 400.
9. A refused, broken, stalled (60 seconds without data, 408 `upload_timeout`) or cancelled upload leaves no row and no file.
10. A half-written file left by a crash is removed at the next start. The start never removes a complete file.
11. The owner downloads the exact bytes, with the stored media type, `Content-Disposition: attachment`, `nosniff` and `no-store`.
12. A download whose file is missing on disk gives 404 `not_found`. Listing sessions and evidence, and completing the session, still work.
13. Removing evidence deletes the link. The attachment row and file are deleted too, unless something else still refers to the attachment.
14. The database refuses to delete an attachment that anything refers to, and refuses a link between two users' items.
15. Another user's session or attachment id gives 404 like an unknown one, for list, upload, download and remove. Nothing changes.
16. All routes need the session cookie (else 401). Upload and remove need the CSRF header (else 403), and a refused request stores nothing.
17. Files, metadata and links survive a server restart.
18. The UI lets the user add, download and remove evidence on the running session, also while the finish form is open, and on every history entry. It shows how many files a session has.
19. A failed evidence load, upload or removal shows its message in the evidence section only. Exception: an upload that fails after its session was saved or abandoned is named in the practice panel, because its section is gone. Finish, Save and typed text are not affected.
20. The UI has loading, empty, load error, uploading and write error states. It works by keyboard, at 375 px width, in light and dark theme.

## Design

### File types

| Extension | Media type | Content must start with |
| --- | --- | --- |
| png | image/png | `89 50 4E 47 0D 0A 1A 0A` |
| jpg, jpeg | image/jpeg | `FF D8 FF` |
| gif | image/gif | `GIF8` |
| webp | image/webp | `RIFF`, and `WEBP` at byte 8 |
| pdf | application/pdf | `%PDF-` |
| mp3 | audio/mpeg | `ID3`, or `FF` and a byte with the top three bits set |
| m4a | audio/mp4 | `ftyp` at byte 4 |
| wav | audio/wav | `RIFF`, and `WAVE` at byte 8 |
| ogg | audio/ogg | `OggS` |
| mp4 | video/mp4 | `ftyp` at byte 4 |
| webm | video/webm | `1A 45 DF A3` |
| txt, md | text/plain, text/markdown | anything without a NUL byte in the whole file |

HTML and SVG are left out on purpose: they can run scripts.

### Data — `backend/migrations/0006_attachments.sql`
Tried in SQLite: a cross-owner link fails, deleting a linked attachment fails without ending the transaction, and deleting it after its link succeeds.
```sql
-- One row per stored file. The bytes are in `attachments/<id>` in the data directory.
-- A module that uses attachments adds its own link table with the key (owner_id, attachment_id)
-- and no ON DELETE action: an attachment then cannot be deleted while anything refers to it.
CREATE TABLE attachments (
  id TEXT PRIMARY KEY NOT NULL,
  owner_id TEXT NOT NULL REFERENCES users(id),  -- no cascade: the files would stay behind
  name TEXT NOT NULL,
  media_type TEXT NOT NULL,
  byte_size INTEGER NOT NULL CHECK (byte_size > 0),
  sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
  created_at INTEGER NOT NULL,           -- unix seconds
  UNIQUE (owner_id, id)
) STRICT;
CREATE TABLE learning_session_evidence (
  owner_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  attachment_id TEXT NOT NULL,
  PRIMARY KEY (session_id, attachment_id),
  FOREIGN KEY (owner_id, session_id) REFERENCES learning_sessions(owner_id, id),
  FOREIGN KEY (owner_id, attachment_id) REFERENCES attachments(owner_id, id)
) STRICT;
CREATE INDEX learning_session_evidence_attachment
  ON learning_session_evidence(owner_id, attachment_id);
```

### API (under `/api/v1`)

| Route | Body | Success |
| --- | --- | --- |
| `GET /sessions/{id}/evidence` | – | 200 `{maxBytes, extensions, items}` |
| `POST /sessions/{id}/evidence/{name}` | the raw file bytes | 201 `{id}` |
| `DELETE /sessions/{id}/evidence/{attachment id}` | – | 204 |
| `GET /attachments/{id}` | – | 200, the file |

- An item is `{id, name, mediaType, byteSize, createdAt}`, oldest first (`created_at, id`).
- `extensions` lists the table above without dots, so the UI has no second copy of the policy.
- `GET /sessions` gets one more field per session: `evidenceCount`.
- The name is in the path because axum's `Path` already decodes it. A query extractor or multipart would each need a crate that is not in the lockfile.
- `GET /attachments/{id}` knows nothing about sessions. Assessments and quests use it unchanged.

### Backend structure
New module `attachments` (domain model: Attachment). It owns the files and the `attachments` table. `practice` owns the link table.

- `attachments/domain.rs`: the type table, `media_type(name)`, `matches(media_type, head)`. No axum, no sqlx.
- `attachments/store.rs`: receiving, renaming, removing and sweeping files.
- `attachments/repository.rs`: insert, find, delete unless referenced.
- `attachments/api.rs`: the download route.
- `practice/session/evidence.rs`: the three session routes. Its queries join the others in `session/repository.rs`.

Upload, in order:
1. Check the name, the type, `Content-Length` and that the session is the user's. Nothing is read before that.
2. Stream to `<id>.part` while counting and hashing. A guard deletes the file when it is dropped, so a cancelled request cleans up too.
3. Check size and content, flush, sync, rename to `<id>`, sync the directory.
4. One short transaction inserts attachment and link. It runs in its own task, so a client that disconnects cannot stop it halfway. After the commit the guard is released.

Removal: one transaction deletes the link, then tries to delete the attachment. A foreign key violation means it is still in use, and it stays. The file is removed after the commit.

### Later modules
Assessments and quests add their own link table with the key `(owner_id, attachment_id)`. The foreign key protects their evidence without any change in `attachments`.

### UI
- New component `Evidence` in `features/practice`: a closed `<details>` "Evidence (n)" on the running session and on each history entry.
- It loads when first opened. So completing a session never waits for it or fails with it.
- Loading, writing, errors and focus come from `usePanel`.

## Concerns
- **Files and database cannot commit together.** The order is chosen so that a crash can never leave a row without its file. It can leave a complete file without a row, in the moment between rename and commit or between commit and removal. That wastes space but loses nothing. The start does not delete such files: after restoring an older database it would delete real evidence. Issue #29 can reconcile them with the checksums.
- **Removing evidence deletes the learner's file.** The UI asks for confirmation first and says so.
- **Module boundary:** the evidence list joins the `attachments` table inside a `practice` query. It uses no repository of the other module, and the foreign key ties the tables anyway.
- **A second `app` function:** the size limit has to reach the router. Changing `app` would break every existing backend test before the build, so `app` stays with the default and calls the new function.
- **No total quota.** Each file is bounded, the number of files is not. The app has one trusted account today.
- **Type check is shallow.** It looks at the first bytes. Downloads are always sent as attachments with `nosniff`, so a disguised file is never run by the app's page.
- **Deleting a user** is refused by the database while they have attachments. There is no such feature yet, and it must remove the files first.
- **Early refusal in the browser:** a server that refuses a large upload early can look like a broken connection. The UI therefore checks the size before sending.
- **Risk paths:** a new migration, `Cargo.toml` (features of the existing `tokio` only) and `compose.yml` need owner review. An old binary refuses a migrated database.
- **Rules checked:** owner scoping with negative tests, no transaction across the network, domain without axum and sqlx, no foreign repository import, no new crate, no migration edited, bounded memory.
