---
id: CH-34-p0-s4-implement-quick-capture
stage: plan
status: accepted
---

# Quick Capture and knowledge inbox — plan

## Summary
Add a `knowledge` backend module (one migration, six routes) and a "Knowledge" section with a quick capture form, plus a "Material" list on each competency. Files reuse the session-evidence code, moved to a shared place. Markdown is rendered by a small in-app renderer, so no dependency is added. Schema, API, limits and safety rules are in `spec.md`; build to them exactly.

UI/UX: required

## Files that change
- `backend/migrations/0009_knowledge.sql` (new) — four tables
- `backend/src/knowledge.rs` (new) — module root
- `backend/src/knowledge/api.rs` (new) — routes, including files
- `backend/src/knowledge/domain.rs` (new) — kinds, statuses, URL/tag/body checks, unit tests
- `backend/src/knowledge/repository.rs` (new) — queries
- `backend/src/attachments.rs` — exports the new helpers
- `backend/src/attachments/links.rs` (new) — list, attach, detach for any parent
- `backend/src/practice.rs` — `pub(crate) use domain::distinct`
- `backend/src/practice/session/evidence.rs` — uses `attachments/links.rs`
- `backend/src/practice/session/repository.rs` — evidence queries become three SQL constants
- `backend/src/lib.rs` — `mod knowledge;`, merge the router, module comment (keep the `outbox` parts)
- `backend/tests/knowledge.rs` (new) — API tests
- `frontend/src/shared/api/knowledge.ts` (new) — types and `listKnowledge`
- `frontend/src/shared/api/evidence.ts` — takes a `path` instead of a session id
- `frontend/src/shared/ui/Markdown.tsx` (new) — safe renderer
- `frontend/src/features/knowledge/KnowledgePanel.tsx` (new) — capture, inbox, edit
- `frontend/src/features/knowledge/Material.tsx` (new) — competency's linked items
- `frontend/src/features/practice/Evidence.tsx` — `path`, `label`, `gone` props
- `frontend/src/features/practice/SessionPanel.tsx` — passes them
- `frontend/src/App.tsx` — link, panel, material
- `frontend/src/App.knowledge.test.tsx` (new) — UI tests through `<App />`
- `frontend/src/styles.css` — Markdown and capture styles
- `frontend/e2e/auth.spec.ts` — a short capture flow
- `README.md` — status line (line 9)

## Code map
- `backend/src/practice/api.rs:25-45` `BODY_BYTES`, `router` — layout to copy (limit here is 128 KiB)
- `backend/src/practice/api.rs:81-126` `checked`, `write_error`, `update_status` — same pattern; foreign key violation is 404
- `backend/src/practice/repository.rs:49-188` `exercises`, `create`, `update` — list with links, revision check, write first in the transaction
- `backend/src/practice/session/evidence.rs:19-109` — routes and the spawned upload/remove logic to move
- `backend/src/practice/session/repository.rs:236-306` `Evidence`, `exists`, `evidence`, `link_evidence`, `unlink_evidence`
- `backend/src/attachments/repository.rs:13-61` `record`, `release`
- `backend/src/text.rs:6-22` `name`, `line`, `valid_text` (2000, too small for `body`)
- `backend/src/lib.rs:93-111` `app_with_uploads` — routers merge at 108-111; `attachments::router` takes `attachments` last, so merge `knowledge` before it with a clone
- `backend/migrations/0003_practice.sql:18-25` composite key pattern; `0006_attachments.sql:1-23` attachment link rule
- `backend/tests/practice.rs:28-200` `Server` and helpers — copy what is needed into the new test file
- `backend/tests/attachments.rs:105-145` how files and rows are counted
- `frontend/src/App.tsx:68-103` where panels are composed
- `frontend/src/features/curriculum/CurriculumPanel.tsx:214-224` `detail` and `children` props
- `frontend/src/features/practice/ExercisePanel.tsx:265-463` form, `fieldsOf`, panel: the pattern for `KnowledgePanel`
- `frontend/src/features/practice/parts.tsx:6-73` `unknownLinks`, `competencyNames`, `CompetencyPicker`
- `frontend/src/features/practice/Evidence.tsx:47-232` `Files`, `Evidence`
- `frontend/src/shared/api/evidence.ts:30-73` `listEvidence`, `uploadEvidence`, `removeEvidence`, `attachmentUrl`
- `frontend/src/shared/api/exercises.ts:22-35` `listExercises` — pattern for `listKnowledge`
- `frontend/src/shared/api/http.ts:55-129` guards, `list`, `save`
- `frontend/src/shared/ui/usePanel.ts:9-118`, `frontend/src/shared/ui/form.tsx:4-118` — reuse
- `frontend/src/styles.css:204-290` list, filter, checkbox and `details` styles
- `frontend/src/App.sessions.test.tsx:40-105` `stubServer` — pattern; `:153-169` requires the last two h2 to stay "Practice session", "Exercises"

## Order of work
1. **Migration**, then `touch backend/src/database.rs` (cargo may not notice a new migration).
2. **Move file logic** to `attachments/links.rs`:
   - `pub(crate) struct Links { list, insert, delete: &'static str }`.
     `list` binds owner, parent; `insert` and `delete` bind owner, parent, attachment.
   - Move the `FileEntry` row (was `Evidence`) and the `{maxBytes, extensions, items}` response with it.
   - `attach` and `detach` keep the `tokio::spawn`, transaction, `keep` and `release` order exactly.
   - Each module checks that the parent belongs to the owner before calling.
   - In `session/repository.rs` change only the evidence part; leave the `outbox` import and `outbox::publish` in `complete` alone.
   - `tests/attachments.rs` passes unchanged.
3. **`knowledge/domain.rs`**: enums (`SCREAMING_SNAKE_CASE`), `valid_url`, source/body/tag rules, with inline tests. No URL crate, no axum types.
4. **`knowledge/repository.rs` and `api.rs`**:
   - Every query binds `owner_id`.
   - `create` and `update` write item, tags and links in one transaction; the first statement is a write.
   - Read items first, then tags and links, as `exercises` does.
   - `shortcut:` comment on the unpaginated list (issue #13).
5. **`tests/knowledge.rs`**:
   - capture each kind with only required fields: `INBOX`, no links; `LINK` without title gets the URL
   - triage: edit title, body, status, tags, two competencies; replace and empty both sets
   - a note with newlines and HTML survives a restart byte for byte; list is newest first
   - URLs refused: `javascript:alert(1)`, `data:…`, `file:///…`, `//host`, `http://`, `http://user@host`, with space, newline, backslash, port 70000, over 2000; accepted: `HTTPS://example.com/a?b#c`, `http://[::1]:8080/`
   - body 10 000 ok, 10 001 refused; 20 tags ok, 21, 41 characters, comma, duplicate refused; duplicate competency refused; unknown kind/status 422; nothing written
   - stale revision 409, nothing changed
   - archived item and archived competency keep their links
   - two users: B lists nothing; B's edit, file list, upload, remove on A's item are 404; A's competency in B's create/edit is 404; also B's own item with A's attachment id; no rows or files change
   - 401 without cookie, 403 without CSRF
   - upload, list, download, remove; `fileCount` follows
6. **Frontend API and `Evidence`**: `path` is `sessions/{id}/evidence` or `knowledge/{id}/files`. `label` "Evidence" / "Files". `gone` "This session no longer exists." / "This item no longer exists.". Existing evidence tests pass unedited.
7. **`Markdown`** (spec 15–19). Split into blocks by line, inline by one regex. Use linear patterns (no nested quantifiers over the same characters; link text excludes `[`). Item headings render as h4–h6.
8. **`KnowledgePanel({ account, competencies })`**. These texts are the contract for tests.
   - h2 "Knowledge". Loading "Loading your material…". Failure: alert "Could not load your material.", button "Retry loading material". No `role="status"`.
   - Capture form, `id="quick-capture"`, `tabIndex={-1}`, h3 "Quick capture": select "Kind" (Link, Book, Note, Question; starts at Link), "Title", "URL" (Link) or "Book reference" (Book), textarea "Note" (label "Question" for Question; optional for Link and Book), button "Capture". Only these fields: tags and links are added later.
   - Title is `required` except for Link. URL is `type="text"`, so the server decides.
   - On success reset the form and filters. On failure keep the input. Messages: 0 "Could not reach the server.", 400 "Check the title, URL, text length and tags.", 401 "Your session ended. Copy your text, then reload the page to sign in.", 404 "This item or a linked competency no longer exists.", 409 "Changed elsewhere. Cancel and edit again.", else "Something went wrong. Try again.".
   - Filters, fieldset "Filter material": "Status" (Inbox, Saved, In progress, Completed, Archived, All; starts at Inbox), "Tag" (Any plus used tags), "Competency" (Any plus all, with `suffix`). No label contains "Show" (e2e matches by substring).
   - Each item: `<details>` with h3 title and "Link · Inbox · tag, tag"; inside: source (Link as anchor only if `^https?://`, Book as text), `Markdown` body, competency names. Outside it: `Evidence` (label "Files", count `fileCount`) and button "Edit {title}".
   - Edit form (h3 "Edit item"): "Title", "URL"/"Book reference" for those kinds, textarea, "Status", "Tags (comma separated)", `CompetencyPicker`; buttons "Save", "Cancel". Send the revision from when Edit was opened, and `unknownLinks` so hidden links are kept. Tags: split at commas, trim, drop empty and repeats.
   - The edited item stays listed whatever the filters say.
   - Empty: "Nothing captured yet. Use Quick capture above." No match: "No material matches these filters."
   - Focus as in `ExercisePanel`: Edit goes to Title; closing returns to "Edit {title}" or the heading. builder: confirm it can fail first.
9. **`Material({ competencyId })`**: `<details>` with summary "Material". Mount the loading child only while open, so each opening reloads. Lists title, "Kind · Status", source and body as above. Empty "No linked material."; failure as alert with "Retry loading material".
10. **`App.tsx`**: `<a href="#quick-capture">Quick capture</a>` first in the signed-in content; `KnowledgePanel` before `SessionPanel`; `Material` beside `MasteryPanel` in `detail`.
11. **Styles**: existing tokens only. `.markdown ul li` must be `display: list-item` (`.item-list ul li` is flex). Code blocks and long URLs wrap or scroll at 375 px. Link targets at least 44 px for "Quick capture".
12. **`App.knowledge.test.tsx`** (stubbed `fetch`, always through `<App />`):
    - capture sends the exact body and CSRF header; failure keeps the input
    - edit sends status, tags, competencies, revision; keeps an unknown linked id; filters by status, tag, competency
    - body with `<script>`, `<img onerror>`, `![x](https://evil.example/a.png)`, `[y](javascript:alert(1))`: no `script`/`img`/`iframe` element, no `javascript:` href, raw text visible
    - allowed Markdown produces the elements; `2*3*4` stays as typed
    - a `LINK` item with a `javascript:` source from the stub is not an anchor
    - competency "Material" lists linked items, also an archived one; closed by default
    - load failure and retry; no section when signed out
13. **e2e** (CI only), before the 375 px check: capture a note, link it to "Testing", find it under Material, archive it, reload, see it under Archived. Scope lookups to the "Knowledge" region.
14. **README** line 9 (status line only; leave "Domain events" as it is).

## Risks
- Moving evidence code could break shipped uploads. The existing Rust and UI tests for them must pass unedited.
- A new section adds more "Title", "Status" and "Competency" labels. Unscoped queries in old tests or e2e could become ambiguous; fix by new wording, not by editing old assertions.
- The hand-written Markdown renderer is a subset. It builds React elements only, so a parsing mistake can look wrong but cannot run anything.
- An image with migration `0009` cannot go back to the old binary. Back up `/data` before upgrading.
- The browser test runs only in CI.

## Left out deliberately
- Search (#13), flashcards (#15), reviews (#14).
- Delete — archive keeps history.
- Changing an item's kind.
- Picking an already uploaded file; files are uploaded to the item.
- Tags or competency links in the capture form — "organize it later".
- Pagination, server-side filters, events: the outbox exists now, but `ResourceAdded` has no consumer, so nothing is published.

## Proof
```bash
cd backend && CARGO_HOME="$PWD/target/cargo-home" cargo test --locked --offline --no-fail-fast --test knowledge
cd frontend && ./node_modules/.bin/vitest run --reporter=verbose src/App.knowledge.test.tsx
```

## Open questions
- [x] Which Markdown is needed? Default: the common subset in `spec.md` point 18, with our own small renderer and no new dependency. Tables, nested lists and images show as typed text. → the common subset in `spec.md` point 18, with our own small renderer and no new dependency. Tables, nested lists and images show as typed text (default)
- [x] What does "optional attachment reference" mean? Default: files are uploaded to an item, several allowed, with the same controls as session evidence. → files are uploaded to an item, several allowed, with the same controls as session evidence (default)
- [x] Where does quick capture live? Default: a "Knowledge" section above "Practice session", with a "Quick capture" link near the top that jumps to its form. → a "Knowledge" section above "Practice session", with a "Quick capture" link near the top that jumps to its form (default)
- [x] May the kind of an item be changed later? Default: no. → no (default)
- [x] Is delete needed? Default: no, only the status "Archived". → no, only the status "Archived" (default)
- [x] The change will exceed the 800-line diff limit. Split it? Default: no, one change. → no, one change (default)
- [x] May the change add migration `0009_knowledge.sql` and extend `frontend/e2e/auth.spec.ts`? Default: yes. → yes (default)

## Build notes
- `FilterSelect` moved from `ExercisePanel` to `shared/ui/form`, so both panels use it.
- `Evidence` also takes an optional `onRemove`, so an item's file count follows a removal.
- `frontend/e2e/auth.spec.ts` already had the capture flow from the test commit; it is unchanged.
