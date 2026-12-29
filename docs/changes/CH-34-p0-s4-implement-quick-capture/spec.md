---
id: CH-34-p0-s4-implement-quick-capture
stage: spec
status: draft
---

# Quick Capture and knowledge inbox — spec

## Requirements

### Items
1. An item has a kind: `LINK`, `BOOK`, `NOTE` or `QUESTION`. The kind is fixed at creation.
2. It can be created with no competency and no tag. Its status is then `INBOX`.
3. Status is `INBOX`, `SAVED`, `IN_PROGRESS`, `COMPLETED` or `ARCHIVED`. Any status can change to any other. There is no delete.
4. An edit replaces title, source, body, status, tags and competency links. A stale `revision` is a 409 and writes nothing.
5. Items persist across a restart. The list is newest first.

### Limits (breaking one is 400 `invalid_input`, nothing written)
6. `title`: trimmed, 1–120 characters, no control characters. For `LINK` an empty title becomes the first 120 characters of the URL.
7. `source`:
   - `LINK`: required URL, at most 2000 characters. Starts with `http://` or `https://` (any case). Has a host, an optional port 0–65535, no `user@`, no whitespace, control characters or backslash.
   - `BOOK`: optional free text (author, ISBN, page), one line, at most 500 characters.
   - `NOTE`, `QUESTION`: must be empty.
8. `body` (Markdown): at most 10 000 characters. Required (not blank) for `NOTE` and `QUESTION`.
9. `tags`: at most 20, each trimmed, 1–40 characters, no control characters, no comma, no tag twice.
10. `competencyIds`: no id twice.
11. Request body at most 128 KiB.

### Ownership
12. Every read and write is scoped to the signed-in owner. Another user's item, file or competency id answers 404 like an unknown id, and writes nothing.
13. No session is 401. A write without the CSRF token is 403.

### Files
14. An item can have files, with the same types, size limit and download route as session evidence. A file can be removed.

### Safe display
15. Body text is rendered as Markdown built only from React elements. Raw HTML appears as text.
16. Nothing in an item makes the browser load anything: no `img`, `iframe`, `script`, `link` or media element is ever created.
17. Only `http://` and `https://` targets become links, with `target="_blank"` and `rel="noopener noreferrer"`. Anything else stays text.
18. Markdown subset: paragraphs with their line breaks, `#` headings, `-`/`*` and `1.` lists, fenced code, inline code, `**bold**`, `*italic*`, `[text](url)` (an image `![…](…)` becomes `!` plus a link), bare URLs. Everything else shows as typed.
19. `*` and `**` only format when they are not inside a word, so `2*3*4` stays as typed.

### Screen
20. A "Knowledge" section sits above "Practice session", only when signed in.
21. A "Quick capture" link after the sign-in card jumps to the capture form and focuses it.
22. The list filters by status (default Inbox, or All), tag and competency.
23. Each competency has a "Material" disclosure listing its linked items, whatever their status or the competency's. It loads when opened.

## Design

### Data (`backend/migrations/0008_knowledge.sql`, all `STRICT`)
- `knowledge_items(id PK, owner_id → users ON DELETE CASCADE, kind, title, source, body, status, revision DEFAULT 1, created_at, updated_at, UNIQUE(owner_id, id))`, with `CHECK` on `kind` and `status`.
- `knowledge_item_tags(owner_id, item_id, tag, PK(item_id, tag))`, key `(owner_id, item_id)` → items, cascade.
- `knowledge_item_competencies(owner_id, item_id, competency_id, PK(item_id, competency_id))`, composite keys to items (cascade) and competencies (no cascade).
- `knowledge_item_files(owner_id, item_id, attachment_id, PK(item_id, attachment_id))`, composite keys to items and attachments, no cascade on the attachment (as `0006` asks).
- An owner index on each link table; `(owner_id, attachment_id)` on the files table.

### API (under `/api/v1`)
| Route | Body | Answer |
| --- | --- | --- |
| `GET /knowledge` | | 200, array of items; any query is ignored |
| `POST /knowledge` | `kind, title?, source?, body?, tags?, competencyIds?` | 201 `{id}` |
| `PUT /knowledge/{id}` | `title, source, body, status, tags, competencyIds, revision` | 204, 404, 409 |
| `GET /knowledge/{id}/files` | | 200 `{maxBytes, extensions, items}` as evidence |
| `POST /knowledge/{id}/files/{name}` | file bytes | 201 `{id}`, 404, 413, 415 |
| `DELETE /knowledge/{id}/files/{attachmentId}` | | 204, 404 |

Item: `id, kind, title, source, body, status, revision, createdAt, updatedAt, tags, competencyIds, fileCount`.
Unknown `kind` or `status` and missing fields are 422, as elsewhere. File routes do not change `revision`.

### Backend
- New module `knowledge` (`api`, `domain`, `repository`), laid out like `practice`.
- The list, upload and remove logic of `practice/session/evidence.rs` moves to `attachments/links.rs`. A module passes its three SQL statements. Evidence behaviour does not change.
- Reused: `text::{name, line}`, `web::{ApiError, Created, INVALID, NOT_FOUND, now, random_hex}`, `attachments::record/release`, `practice`'s `distinct`.

### Frontend
- `shared/ui/Markdown.tsx`: the subset renderer. No new dependency, no `dangerouslySetInnerHTML`.
- `features/knowledge/KnowledgePanel.tsx` (capture, filters, list, edit) and `Material.tsx`.
- `Evidence` takes an API `path`, a `label` and a "parent is gone" message, so items reuse it.
- Reused: `usePanel`, `shared/ui/form`, `CompetencyPicker`, `competencyNames`, `unknownLinks`.

## Concerns
- **Pagination / response size** (quality gates): the list returns every item with its body, like the other lists. At 10 000 characters each this grows fast. Accepted for now with a `shortcut:` comment; issue #13 is "bounded knowledge search and filters".
- **Shared code moves**: the evidence handlers and the `Evidence` component change. Their existing tests must pass unedited.
- **Schema change**: migration `0008`. An older binary cannot run on the upgraded database.
- **Diff size**: over `max_diff_lines = 800`, as earlier slices were.
- Checked, no strain: owner scoping, parameterised SQL, no unsafe/unwrap/panic, no network calls or scraping, no Hermes, no new dependency, domain free of axum/sqlx, CSP unchanged.
