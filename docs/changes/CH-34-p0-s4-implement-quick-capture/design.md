RUN: 406

# Quick Capture and knowledge inbox — design

`plan.md` steps 6–11 hold the texts and behaviour, and `App.knowledge.test.tsx` locks them.
This file says how they look and behave in the existing UI. Nothing here changes either.

## Existing design

One page, one column. Panels are `section.status-card` cards inside `div.curriculum` (max 34rem each, 1.5rem apart).

Reuse:

- `features/practice/ExercisePanel.tsx`: the pattern for the whole panel. Filter fieldset, `item-list`, `details` with h3 and `status-detail` subtitle, inline edit form, `actions`, `aria-live` empty message, focus handling.
- `shared/ui/form.tsx`: `TextField`, `Choice`, `Alert`, `Parts`, `sentence`, `suffix`.
- `shared/ui/usePanel.ts`; `features/practice/parts.tsx`: `CompetencyPicker`, `competencyNames`, `unknownLinks`.
- `features/practice/Evidence.tsx`: files.
- `styles.css`: `.field`, `.filters`, `.item-list`, `.button-quiet`, `.status-detail`, `.form-error`, `.evidence`.

Tokens: `--background`, `--surface`, `--text`, `--muted`, `--border`, `--accent`. Dark mode follows from them.

Must stay unchanged: the existing panels, their texts, their heading order and the curriculum "Show" select.

No new primitives, icons, badges, colours, toasts or modals. The only new component with its own look is `Markdown`, because nothing renders rich text today.

## Interaction and states

### Journey

1. Signed in, "Quick capture" link sits under the sign-in card. Activating it scrolls to the form and focuses it. The next Tab reaches "Kind".
2. Fill the form, press Enter in a field or activate "Capture". The form clears, Kind returns to Link, filters return to Inbox / Any / Any, and the item is first in the list.
3. Later, open the item to read it, or "Edit" to triage it.
4. On a competency, open "Material".

### Capture form

- Render it whatever the list is doing (loading, failed, loaded), so the link works as soon as the section exists.
- Switching Kind keeps the typed Title and textarea text. Give the URL and Book reference inputs different `key`s, so text never moves between them.
- `required`: Title unless Link; the textarea for Note and Question. No `maxLength`: it would silently cut pasted text.
- Pending: "Capture" is disabled. No success message; the new item in the list is the confirmation.
- Failure: the alert sits directly above "Capture". All input stays.

### List and filters

- Loading, load failure with retry, empty and no-match states exactly as in `plan.md` step 8.
- The empty and no-match messages sit in the `aria-live="polite"` wrapper, as in `ExercisePanel`.
- Tag filter: "Any" has the value `''`, so a tag named "Any" still works. Keep the selected tag among the options even when no item has it any more.

### Edit

- The form replaces the whole list entry (details, Files, Edit button). Focus goes to "Title".
- Title is `required` unless the kind is Link.
- "Save" and "Cancel" are disabled while pending.
- After Save or Cancel, focus returns to "Edit {title}". If the item no longer matches the filters, it goes to the "Knowledge" h2 (`tabIndex={-1}`).
- A failed save keeps the form and the input.

### Keyboard and semantics

- Native controls only. Order follows the DOM: capture, filters, list.
- The section is `aria-labelledby` its h2. The capture form is `aria-labelledby` its h3 "Quick capture". The edit form likewise by "Edit item".
- Heading levels: h2 Knowledge, h3 form and item titles, h4–h6 Markdown headings. In Material, item titles are h4.
- Links that open a new tab keep their own text. No added icon or "(opens in new tab)" copy.

## Design contract

### "Quick capture" link (`App.tsx`)

`<a className="quick-link" href="#quick-capture">`, first in the signed-in content.
Plain text link in `--accent`, underlined, `inline-flex`, `align-items: center`, `min-height: 44px`, `margin-top: 0.75rem`.

### Knowledge section (`KnowledgePanel.tsx`)

`section.status-card`, direct child of `.curriculum` so it gets the usual width and gap. Order:

1. h2 "Knowledge". No intro text.
2. Capture form `#quick-capture`: h3, Kind, Title, URL or Book reference, textarea, `Alert`, primary "Capture". Plain `.field` stack, no inner card.
3. `fieldset.filters`, legend "Filter material": Status first (full width by the existing rule), then Tag and Competency side by side.
4. `ul.item-list`, or the empty / no-match text.

The capture form needs `margin-bottom: 1.5rem` to separate it from the filters.

### List entry

```
li
  details
    summary: h3 title + span.status-detail "Link · Inbox · tag, tag"
    source      Link: <p><a target=_blank rel="noopener noreferrer">; not http(s): plain <p>
                Book: Parts [['Book reference', source]]
    Markdown body
    Parts [['Competencies', competencyNames(...)]]
  Evidence (label "Files")
  button.button-quiet "Edit" (aria-label "Edit {title}")
```

No tags: the subtitle is "Link · Inbox". Empty source or body renders nothing.

### Edit form

Same shape as `ExerciseForm`: h3 "Edit item", Title, URL or Book reference, textarea, `Choice` "Status", "Tags (comma separated)", `CompetencyPicker`, `Alert`, `div.actions` with primary "Save" and quiet "Cancel".

### Material (`Material.tsx`, under `MasteryPanel`)

- `details.material`, summary "Material" in weight 600, like the "Evidence" summary. No count.
- Loading: `p.status-detail` "Loading your material…". Empty: "No linked material."
- Failure: `p.form-error role="alert"` "Could not load your material.", then "Retry loading material".
- Entries: `ul.item-list`, each an always-open block: h4 title, `p.status-detail` with exactly "Kind · Status", source and body as in the list entry.
- No edit, files, tags or competency names here.

### `Markdown.tsx`

Wrapper `div.markdown`. Paragraphs are `<p>` and keep their newlines (`.item-list p` already has `pre-wrap`; set it on `.markdown p` too).

### Styles (`styles.css`, append after the existing rules)

- `.curriculum a { color: var(--accent); }` for source and body links. The graph attribution rule is more specific and keeps winning.
- `.quick-link`: as above.
- `#quick-capture { margin-bottom: 1.5rem; }`, and add `#quick-capture:focus-visible` to the existing focus-outline selector list.
- `.markdown :is(h4, h5, h6)`: `font-size: 1rem; margin: 0 0 0.5rem`.
- `.markdown ul, .markdown ol`: `margin: 0 0 0.5rem; padding-left: 1.5rem`. `.markdown ul` is `disc`, `.markdown ol` is `decimal`.
- `.markdown ul li, .markdown ol li`: `display: list-item; margin: 0`. It must beat `.item-list ul li` (flex).
- `.markdown code`: `background: var(--background); border-radius: 0.35rem; padding: 0 0.25rem`.
- `.markdown pre`: `white-space: pre-wrap; overflow-wrap: anywhere; margin: 0 0 0.5rem; padding: 0.75rem; border: 1px solid var(--border); border-radius: 0.5rem; background: var(--background)`. Wrap, so no scroll box needs keyboard access. `.markdown pre code` has no padding.
- `.material > summary`: `padding-block: 0.6rem; font-weight: 600`. `.material[open] > summary`: `margin-bottom: 0.5rem`.
- `.material .item-list > li`: `display: block; margin: 0`. Needed because Material is nested in the competency `.item-list`.

## Verification

Run the app (or the Playwright flow) and check at 1280×800 and 375×800, in light and dark:

1. No horizontal page scroll with: a 2000-character URL, a 120-character title without spaces, a long code line, a 40-character tag.
2. Keyboard only: "Quick capture" + Enter focuses the form with a visible outline; Tab goes to "Kind". Capture with Enter.
3. Keyboard only: open an item, Edit (focus on Title), Cancel (focus back on "Edit {title}"), Save with a status that leaves the filter (focus on "Knowledge").
4. Markdown inside a list entry and inside Material: bullets and numbers show, items are not spread apart by flex, headings are not larger than the item title, line breaks stay.
5. Links and code blocks are readable in both themes; links are accent-coloured, not browser blue.
6. Targets: link, summaries, buttons, selects and checkbox rows are at least 44px high. Links inside body text are exempt.
7. Errors: a bad URL shows the 400 alert above "Capture" with input kept.
8. States: load failure with retry, empty inbox, no match, "No linked material.".
9. The capture form and the filters read as two separate groups, and both "Status" selects are clear from their surroundings.
10. Existing Exercises, Practice session and competency entries look as before.

No screenshot was taken for this design: the screens do not exist yet. It rests on the code and `styles.css`.
