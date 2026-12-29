CH-34-p0-s4-implement-quick-capture: Quick Capture and knowledge inbox — plan

Add a `knowledge` backend module (one migration, six routes) and a "Knowledge" section with a quick capture form, plus a "Material" list on each competency. Files reuse the session-evidence code, moved to a shared place. Markdown is rendered by a small in-app renderer, so no dependency is added.

Plan: `docs/changes/CH-34-p0-s4-implement-quick-capture/plan.md`

## Open findings
Design review:
- minor, "Quick capture" link before the curriculum loaded: fixed.
- minor, lost file upload failure: fixed.
- nit, `#` heading looks like an item title: fixed.

Code review:
- major, over 128 KiB answered 413: fixed.
- major, line starting with inline triple backticks: fixed.
- major, numbered lists lost their numbers: fixed.
- minor, lost file upload failure: fixed.
- minor, URL with surrounding spaces refused: fixed.
- minor, bare URL ending in a parenthesis: fixed.
- nit, stale blocker in this file: fixed.

Round 2:
- minor, failed upload lost when its Files section was rebuilt: fixed (design and code review).
- minor, "Quick capture" link sat closer to the "Show" filter than to the sign-in card: fixed.
- minor, no test for the 413 mapping on the routes: fixed, in `backend/tests/knowledge_body_limit.rs`.
- minor, a fence of four backticks was not a fence: fixed. Only a fence at least as long closes it.

## Decisions made without the human
- `FilterSelect` moved to `shared/ui/form`.
- `Evidence` got an optional `onRemove`, so an item's file count follows a removal.
- A bare URL becomes a link only at the start of a line, after whitespace or after `(`. So a URL inside raw HTML stays text.

## Follow-ups
none
