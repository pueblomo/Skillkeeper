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

## Decisions made without the human
- `FilterSelect` moved to `shared/ui/form`.
- `Evidence` got an optional `onRemove`, so an item's file count follows a removal.
- A bare URL becomes a link only at the start of a line, after whitespace or after `(`. So a URL inside raw HTML stays text.

## Follow-ups
none
