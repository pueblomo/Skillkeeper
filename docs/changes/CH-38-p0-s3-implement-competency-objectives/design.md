RUN: 361

# Mastery part of a competency — design

Labels and messages are fixed in `plan.md` step 11 and in the locked tests. This file fixes structure, look, focus and states. It adds one sentence of copy (step 2) and no colour, icon file, badge or shared component.

## Existing design

**Where it lives.** The Competencies card in `frontend/src/features/curriculum/CurriculumPanel.tsx`. Each competency is an `li` in `ul.item-list`: `h3` name, `p.status-detail` type, texts, prerequisites, then a quiet "Edit" button. The mastery part comes after that button.

**Neighbours to match**
- `features/practice/SessionPanel.tsx`: two-step form, polite live region, `details.history`.
- `features/practice/Evidence.tsx`: a part per item that loads on first opening and stays mounted.
- `features/practice/ExercisePanel.tsx`: list item with a solid "Start" next to a quiet "Edit".

**Reuse**
- `usePanel`, `Alert`, `sentence`, `TextField` (for Notes), and `Parts` and `levelNames` once they are in `shared/ui/form.tsx`.
- Classes `field`, `check`, `field-hint`, `form-error`, `status-detail`, `actions`, `button-quiet`, `history`, `item-list`.
- Tokens `--text`, `--muted`, `--border`, `--accent`, `--status-error`. They already cover light and dark.

**Conventions to keep**
- Solid button for the one main action, `button-quiet` for the rest. The main action comes first.
- Every control is at least 44 px high. Focus is a 3 px accent outline.
- Visible labels sit above their fields. Validation is native (`required`), then the server's answer in an `Alert`.
- While a request runs, buttons are disabled and fields are not.

**Must not change:** the look and order of everything already in the competency item, the class `evidence`, the class `filters`, and all existing selectors' effect outside the new part.

## Interaction and states

**Journey**
1. Press "Mastery". The part opens below the button. Focus stays on the button.
2. Read the levels and criteria. Press "Assess" or "Edit rubric".
3. The form takes the place of the criteria and the two buttons. Level lines and history stay visible.
4. Save, confirm or cancel. The form closes and focus returns to the button that opened it.

**States**

| State | What is shown |
| --- | --- |
| Closed | Only the toggle |
| Loading | `p.status-detail` "Loading mastery…" |
| Load failed | `Alert` look (`p.form-error`, `role="alert"`) and the retry button. Data that is already loaded stays below it |
| No criteria at all | The empty text once, not once per dimension |
| Criteria in one dimension only | Nothing extra under the other one |
| No assessments | `p.status-detail.history` "No assessments yet.", no empty `details` |
| Request running | All buttons of the part disabled, except the toggle |
| Rubric saved | The form closes and the new criteria show. No message |
| Assessment saved | "Assessment saved." in the live region. Clear it when a form opens |

**Focus**

| Action | Focus goes to |
| --- | --- |
| Open rubric editor | "Dimension for criterion 1"; with no criteria "Add criterion" |
| Add criterion | The Dimension field of the new row |
| Remove criterion n | The text field now called "Criterion n", else the one before it, else "Add criterion". Never the next Remove button: a repeated Enter would delete another row |
| Open assessment | "Dimension" |
| Review | Heading "Confirm assessment" |
| Back | "Review" |
| Cancel, or a successful save | The button that opened the form |
| 409 on Confirm | "Review" on step 1 |
| Any other refusal | The pressed button |
| Retry succeeds | The first level heading |

Three things to watch:
- **Review.** `usePanel` moves focus only when it is on `body` or on a disabled button. "Review" is hidden here, not removed. Chromium 149 then reports `body` (checked); other browsers were not checked. Prefer a mount effect in step 2 that focuses its heading: it does not depend on this.
- **`autoFocus`.** React applies it to form controls and buttons, but not to a heading.
- **Filter.** If a draft kept the competency listed and the form closes, the item may leave the list. Then focus goes to the "Competencies" heading, through `focusAfter` in `CurriculumPanel`. Do this only when the item's status differs from the filter, so it never competes with the target above.

**Keyboard.** Tab order in step 1 is Dimension, Level, checkboxes, Notes, Evidence, Review, Cancel. Put nothing focusable between them. Enter in a criterion field submits the rubric form, so "Remove" and "Add criterion" need `type="button"`.

**Screen readers**
- Toggle: `aria-expanded`, and the name from the plan.
- Forms have no visible title, because the pressed button already said it. Give them `aria-label`: "Rubric of {name}" and "Assessment of {name}".
- Outline: `h3` competency, `h4` for level lines, "Confirm assessment" and "History (n)". No `h5`.
- The live region `div` stays mounted while the part is loaded, also when empty.
- "Not assessed" and "level 0" differ by words, never by colour alone.

**Hiding.** Put `hidden` only on elements without a class that sets `display`. `.actions[hidden]` would stay visible.

**Responsive.** One column at 375 px. In the wide card only Dimension and Level of a criterion share a line. Long words wrap through `overflow-wrap` on `.curriculum`; nothing scrolls sideways.

## Design contract

### 1. Toggle and frame (`MasteryPanel.tsx`)
- Root: `<div className="mastery">`, first child the toggle button with `button-quiet`.
- The label stays "Mastery", so the state needs a visible sign: a small triangle, right when closed and down when open, like the marker of `details`. Draw it in CSS from `aria-expanded`.
- The content is a plain `div` below, with `hidden` when closed. No box, background or second border: it is already inside a card.

### 2. Overview, top to bottom
1. Load error with retry, if any.
2. For each shown dimension an `h4` with the level line, "Understanding: level 3 (Practitioner)". This line is also the heading of the criteria below it, so there is no separate "Levels" or "Criteria" title. The first one has `tabIndex={-1}`.
3. Under it a `dl`: `dt` "Level 2 (Apprentice)", one `dd` per criterion. List only levels that have criteria, ascending; keep the saved order inside a level. Use `dl`, not nested `ul`: the existing styles fit and `.item-list ul li` does not get in the way.
4. The empty text, if there are no criteria at all, as `p.status-detail`.
5. Live region.
6. `div.actions`: "Assess" solid, then "Edit rubric" quiet. Or the open form.
7. History.

While a form is open, leave out the `dl`s and the empty text. Both forms show the criteria themselves.

### 3. Rubric editor (`RubricForm.tsx`)
- One `div.criterion` per row with four children in this order: field Dimension, field Level, field Criterion, quiet "Remove". No legend or row title: each label carries its number.
- Criterion is `<input type="text">`, not a textarea. The API refuses control characters, so a line break would always fail.
- Level options read "1 – Novice" to "5 – Master". No empty option and no level 0.
- Dimension options: what the type allows, plus the dimension this row already had.
- A new row copies dimension and level from the row above. The first row uses the first allowed dimension and level 1.
- Rows have stable keys, so removing one never moves typed text to another.
- After the rows: "Add criterion" quiet, on its own line. Then the `Alert`. Then `div.actions`: "Save rubric" solid, "Cancel" quiet.
- With zero rows only "Add criterion" and the actions show. Do not add a blank row: it would block saving an empty rubric.

### 4. Assessment, step 1 (`AssessmentForm.tsx`)
- `p.status-detail` with the self-assessment text, then fields Dimension and Level.
- Keep Dimension as a select also when it has one option. The form then looks the same for every type.
- `fieldset` with `legend` "What can you do?" and `label.check` rows, ordered by level. Leave the whole group out if the dimension has no criteria.
- Notes: `TextField multiline`. Evidence: the same markup written out, plus `p.field-hint` tied by `aria-describedby`, like the minutes field in `SessionPanel.tsx`.
- No `maxLength` on Notes and Evidence. It would cut a long paste without a word; the refused save keeps the text.
- `div.actions`: "Review" solid (submit), "Cancel" quiet.

### 5. Assessment, step 2
- `h4` "Confirm assessment" with `tabIndex={-1}`.
- `p` with the change of level, in normal text. No colour or arrow icon for up or down: a lower level is not an error.
- `p` "n of m criteria checked". Leave it out when m is 0.
- `Parts` for Notes and Evidence. It already skips empty ones.
- `p.status-detail`: "You cannot change or delete it later. You can always assess again." History is permanent, so the user should know before the click.
- `div.actions`: "Confirm assessment" solid, "Back" quiet.
- The assessment's `Alert` sits once, directly after both steps. There it is next to the buttons in either step, and near "Review" when a 409 leads back.

### 6. History
- `details.history` with `summary > h4` "History (n)" and `ul.item-list`, as in `SessionPanel`. It stays mounted, so it stays open while a form opens or closes.
- Each entry is a `details`. Its `summary`: the level line as plain text, then `span.status-detail` "27 Dec 2026 · self-assessment". Same date format as the sessions.
- Opened: `Parts` with "Notes", "Evidence", "Criteria met", "Criteria not met", "Rubric version". Join criteria with line breaks, each as "Level 2: text"; `dd` keeps line breaks.
- Evidence stays plain text. No link.

### 7. Styles
Extend existing rules:
- `h3:focus-visible` list: add `h4:focus-visible`.
- `.curriculum h3`: add `.curriculum h4`. Same size; the position shows the rank.
- `summary h3`: add `summary h4`.

Add before `.graph`, and nothing more unless the browser shows a need:
```css
.mastery {
  margin-top: 0.5rem;
}
.mastery > button {
  margin-bottom: 0.75rem;
}
.mastery > button::before {
  content: '▸ ' / '';
}
.mastery > button[aria-expanded='true']::before {
  content: '▾ ' / '';
}
.mastery dl,
.mastery .actions {
  margin-bottom: 0.75rem;
}
/* These also have to win over .item-list. */
.mastery .field-hint {
  margin-top: 0.35rem;
}
.mastery .item-list > li {
  display: block;
  margin: 0;
}
.criterion {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
  column-gap: 1rem;
  align-items: end;
  margin-bottom: 1rem;
  padding-bottom: 1rem;
  border-bottom: 1px solid var(--border);
}
.criterion > :nth-child(3) {
  grid-column: 1 / -1;
}
.criterion > button {
  justify-self: start;
}
```

## Verification

**How.** The cached Playwright Chromium is revision 1228, while the installed Playwright expects 1260. So a local script must pass `executablePath` to `chromium.launch`; this was tried and starts. The binary is `~/Library/Caches/ms-playwright/chromium_headless_shell-1228/chrome-headless-shell-mac-arm64/chrome-headless-shell`. Run the frontend dev server and stub `/api/v1` and `/health` with `page.route`, using the data of `frontend/src/App.mastery.test.tsx`. Keep the script outside the repository. The full journey in `frontend/e2e/auth.spec.ts` runs in CI.

**Sizes and themes.** 375 × 812 and 1280 × 800, each in light and dark. Screenshot: closed, overview with criteria in both dimensions, rubric editor with 3 rows, step 1, step 2, open history.

**Look**
- [ ] The closed item looks as before, plus one quiet button with a triangle. The triangle turns when opened.
- [ ] No extra box or colour. At most one solid button in the mastery part at any time.
- [ ] 375 px: `scrollWidth` equals `clientWidth` in every state, also with a 300-character criterion without spaces. Dimension and Level are stacked, "Understanding" is not cut off.
- [ ] 1280 px: Dimension and Level share a line and their boxes align. The criterion field spans both.
- [ ] The evidence hint does not touch its field. History entries use the full width.
- [ ] Session history, files, exercises and the graph look unchanged.

**Behaviour, keyboard only**
- [ ] Every row of the focus table, in a real browser. Check Review, Remove and 409 on Confirm first.
- [ ] Hidden content cannot be reached with Tab, neither in the closed part nor step 1 during step 2.
- [ ] Review without a level shows the browser's own message at "Level".
- [ ] After a 409 the alert is visible without scrolling from "Review", and the history shows the new entry.
- [ ] Open a form, change the filter, cancel: the item leaves and focus is on "Competencies".

**States**
- [ ] KNOWLEDGE, PRACTICAL and MIXED; a level that no longer fits the type; no criteria; criteria in one dimension only; 40 criteria.
- [ ] Loading, load failed and retried, offline, 401, 404, 409.
- [ ] The accessibility tree gives the toggle its plain name, without the triangle, and headings go `h3` to `h4`.
