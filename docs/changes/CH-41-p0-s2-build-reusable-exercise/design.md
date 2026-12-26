RUN: 211

# Exercise library and detail — design

The texts, labels and messages in `plan.md` step 9 are exact and tested. This file adds layout, semantics and behaviour. It repeats a text only where it needs placing.

## Existing design
**Reuse**
- `frontend/src/features/curriculum/CurriculumPanel.tsx`: the neighbouring screen and the pattern to follow. Card, `ul.item-list`, edit form replacing the item inside its `li`, `form.new-item` below the list.
- Its `Alert`, `TextField`, `Choice` and `sentence`, once moved to `shared/ui/form.tsx`.
- Its load, retry, write and focus logic, once moved to `shared/ui/usePanel.ts`.
- Its `suffix` (" (paused)", " (archived)"). The plan leaves it behind, but `ExercisePanel` needs the same words. Move it to `shared/ui/form.tsx` too. Do not copy it, and do not import it from the other feature.
- `frontend/src/styles.css`: `.status-card`, `.field`, `.item-list`, `.actions`, `.button-quiet`, `.status-detail`, `.form-error`.

**Conventions**
- One column of cards, at most 34rem wide, 1.5rem apart.
- Solid button for Add and Save. Quiet button for everything repeated or secondary.
- Status is always words, never colour alone.
- Light and dark follow `prefers-color-scheme` through the tokens.

**Unchanged**
- All tokens, and the look, texts and behaviour of the Account, Skills and Competencies cards.
- The "Show" select. It does not affect exercises.

## Interaction and states
### Journeys
- **Find:** set filters. The list updates at once. There is no Apply button.
- **Read:** activate an exercise's summary to open its detail in place. Several can be open.
- **Create:** fill in "New exercise" → "Add exercise".
- **Change, archive, reactivate:** Edit → change fields or Status → Save. No archive shortcut, no confirmation, no delete.

### States
| State | What is shown |
| --- | --- |
| Loading | Card with the h2 and the loading text (`p.status-detail`). No filters or form. |
| First load failed | Card with the h2, the alert and the Retry button. No filters or form. |
| Later reload failed | Alert and Retry between the h2 and the filters. List and open forms stay. |
| Empty library | Filters, the empty text, the form. |
| No match | Filters, the no-match text, the form. |
| Write pending | Every Edit, Add, Save, Cancel and Retry button in this card is disabled. Filters and details stay usable. |
| Write failed | One alert directly above that form's buttons. All input stays. |
| Write succeeded | The changed list is the confirmation. No success message. |

- "Empty library" means there are no exercises at all, whatever the filters say. If all are archived, the Active view shows the no-match text.
- Filters stay visible in an empty library. Two locked tests use them there.
- The loading text has no `role="status"`.

### Filters
- They are live, combine with AND, and never move focus.
- They are not in a `<form>`, so Enter does nothing.
- "Time available" is controlled by its string value. An empty or incomplete number means any time.
- A successful create resets all five. A failed create and an edit leave them alone.
- An exercise being edited stays listed whatever the filters say.

### Detail
- Closed at first. The browser owns the open state: do not set `open` from React.
- It stays open while filtering or reloading, as long as the item stays listed.
- It is closed after an edit, because the form replaced it. That is accepted.

### Forms
- Uncontrolled, as in `CurriculumPanel`. A reload or a new `competencies` value must not remount a form or clear input.
- Browser validation covers the required title and duration, and the 1–1440 whole-number range. No extra hint text.
- No `maxLength`. The server's 400 message covers text limits.
- One edit form at a time. Opening another discards the first.

### Focus and keyboard
- Everything is native: Tab moves, Enter or Space toggles a summary, Space toggles a checkbox.
- Tab order is DOM order: filters, then per item summary and Edit, then the form.
- Edit → Title. Save or Cancel → "Edit {title}", or the h2 if the item left the list.
- Create success → focus stays on "Add exercise".
- Failed write → back to the pressed button.
- Successful Retry → the h2. The first load never moves focus.

### Screen readers
- Headings: h2 "Exercises"; h3 for each exercise title, "New exercise" and "Edit exercise".
- The section is labelled by its h2, so it is the region "Exercises". This holds while loading too.
- Every form has `aria-labelledby` pointing to its h3. "Mode" and "Status" repeat, so this context matters.
- The empty and no-match texts sit in a `<div aria-live="polite">` that is always present once loaded. Filtering to nothing is then announced. Use no `role="status"`.
- Edit shows "Edit" and has `aria-label="Edit {title}"`.

## Design contract
### Structure
The root is always the `section`, a direct child of `.curriculum`. The existing width and gap rules then apply without new CSS.
```
section.status-card               aria-labelledby → h2
  h2 "Exercises"                  tabIndex -1
  [load alert + Retry]            in div.field, as in CurriculumPanel
  fieldset.filters                legend "Filter exercises"
    div.field × 5                 Time, Mode, Difficulty, Competency, Status
  ul.item-list                    left out when nothing matches
    li
      details
        summary                   h3 title, span.status-detail "Practice · 25 min · Medium"
        dl                        dt/dd per part
      button.button-quiet         "Edit"
  div[aria-live=polite]           holds p.status-detail when nothing matches
  form.new-item                   h3 "New exercise"
```
- `<fieldset>` already has the `group` role, so it needs no `role` attribute. It also serves the Competencies checkboxes.
- The Edit button goes below `details`, left-aligned, as on the cards above. It is a sibling of `details`, never inside it.
- `summary` may hold only headings and inline elements. Use a `span` for the meta line, not a `p`.

### Detail parts
- Order: Instructions, Materials, Success criteria, Competencies.
- Leave out an empty text part. Always show Competencies.
- Competencies is one `dd` with names joined by ", " and the status suffix: "Testing, Lifetimes (paused)". This matches "In: …" on the card above.
- "No linked competencies." appears only when `competencyIds` is empty.
- Linked ids missing from `competencies` are added at the end as "{n} not loaded, reload the page". Otherwise the detail would hide links that exist.
- User text is rendered as text only, with its line breaks.

### Form
- One column. Order: Title, Instructions, Mode, Duration (minutes), Difficulty, Materials, Success criteria, Competencies, then Status (edit only), alert, buttons.
- Instructions, Materials and Success criteria are `textarea rows={3}`.
- Competencies is a `fieldset` with a `legend` and one row per competency:
  `<label className="check"><input type="checkbox" name="competencyIds" value={id} /><span>{name}{suffix}</span></label>`
- Do not put this fieldset in `.field`: `.field label` would make every name bold.
- With no competencies to offer, the fieldset stays and holds the "No competencies yet…" text as `p.status-detail`.
- Buttons: "Add exercise" (solid), or "Save" (solid) and "Cancel" (quiet) in `div.actions`.

### `styles.css`
Add `summary:focus-visible` to the existing outline rule. Then add only this. No new tokens.
```css
fieldset {
  min-width: 0;
  margin: 0 0 1rem;
  padding: 0;
  border: 0;
}
legend {
  margin-bottom: 0.35rem;
  padding: 0;
  font-weight: 600;
}
.filters {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(max(8rem, 40%), 1fr));
  column-gap: 1rem;
}
.filters > .field:first-of-type {
  grid-column: 1 / -1;
}
.check {
  display: flex;
  align-items: center;
  gap: 0.65rem;
  min-height: 44px;
}
.check input {
  flex-shrink: 0;
  width: 1.25rem;
  height: 1.25rem;
  min-height: 0;
  margin: 0;
  accent-color: var(--accent);
}
summary {
  min-height: 44px;
  cursor: pointer;
}
summary h3 {
  display: inline;
}
summary .status-detail {
  display: block;
}
.item-list details {
  margin-bottom: 0.5rem;
}
.item-list dl {
  margin: 0.75rem 0 0;
}
.item-list dt {
  font-weight: 600;
}
.item-list dd {
  margin: 0 0 0.75rem;
  white-space: pre-wrap;
}
```
Why these are needed:
- `.filters`: five full-width fields would push the list off a phone screen. Time gets a full row and the four selects form two columns. Below about 340px it becomes one column.
- `summary h3 { display: inline }`: a block heading drops onto the line below the disclosure triangle.
- `.check`: the shared `input` rule would stretch a checkbox to full width.

These rules were tried in a static mock with the real `styles.css` in Chrome, at 1280, 375 and 320px. There was no horizontal overflow, summaries were 50px high, and no checked target was below 44px. The mock is not the app: check the built screen again.

No icons, badges, colour coding, result counts, intro copy, "Clear filters" button or custom disclosure.

## Verification
Use the Playwright browser tools against a local server with a temporary data directory and setup token. If no browser is available, say which checks did not run.

**Layout**, at 1280×800 and 375×812, light and dark:
- [ ] The Exercises card has the same width, padding and radius as Competencies, 1.5rem below it.
- [ ] Filters: Time on a full row, then Mode and Difficulty, then Competency and Status.
- [ ] The triangle is on the same line as a normal title, with the meta line below.
- [ ] Checkboxes are 20px squares with the name beside them, not bold.
- [ ] Summaries, checkbox rows, buttons, inputs and selects are at least 44px high.
- [ ] Skills and Competencies look the same as before.

**Long content**, at 375px and 320px:
- [ ] 120-character unbroken title and competency name, 2000-character texts: `scrollWidth <= clientWidth`, with a detail open and an edit form open.
- [ ] At 320px the filters are one column.
- [ ] Line breaks in Instructions are kept.

**States**
- [ ] See each one: loading, first load failed, later reload failed, empty library, no match (Active and Archived), write pending, write failed, conflict.
- [ ] Failed saves keep all text and ticks. The alert is directly above the buttons.
- [ ] The h2 is present while loading and after a failed load.
- [ ] An open detail stays open when a filter changes and the item still matches.
- [ ] A competency added above appears in the filter and the form, and typed text stays.

**Keyboard only**
- [ ] Filter, open and close a detail, create with two competencies, edit, archive, find under Archived, reactivate.
- [ ] The outline is visible on summary, checkbox, select and button in both themes. Focus follows the rules above and never ends on `body`.

**Accessibility snapshot**
- [ ] Region "Exercises"; groups "Filter exercises" and "Competencies"; named forms; h2 → h3.
- [ ] No new `status` role. The no-match text is inside the `aria-live` container.
- [ ] Edit buttons include the title.

**Covered by locked tests** (do not edit): texts, filters, request bodies, link preservation, conflict, focus after edit, unique ids (`ExercisePanel.test.tsx`), signed-in only (`App.exercises.test.tsx`), and the real-server flow (`frontend/e2e/auth.spec.ts`, CI only).

**Not covered by tests:** target sizes, contrast, wrapping, the live region, focus after create and after Retry, and the "not loaded" text. The designer review checks these.
