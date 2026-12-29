CH-34-p0-s4-implement-quick-capture: Quick Capture and knowledge inbox — plan

Add a `knowledge` backend module (one migration, six routes) and a "Knowledge" section with a quick capture form, plus a "Material" list on each competency. Files reuse the session-evidence code, moved to a shared place. Markdown is rendered by a small in-app renderer, so no dependency is added.

Plan: `docs/changes/CH-34-p0-s4-implement-quick-capture/plan.md`

## Open findings
- Blocker (needs a human): `backend/tests/knowledge.rs:919` expects `mediaType` `text/plain; charset=utf-8`. Uploads store `text/plain`, the download header is that stored value, and the spec says the list answers "as evidence". With the string changed to `text/plain`, all 12 tests in the file pass.

## Decisions made without the human
- `FilterSelect` moved to `shared/ui/form`.
- `Evidence` got an optional `onRemove`, so an item's file count follows a removal.
- A bare URL becomes a link only at the start of a line, after whitespace or after `(`. So a URL inside raw HTML stays text.

## Follow-ups
none
