RUN: 268

# Learning evidence — design

The texts and labels in `plan.md` step 10 are exact and tested. This file adds layout, semantics and behaviour. It repeats a text only to place it.

## Existing design
**Reuse**
- `frontend/src/features/practice/SessionPanel.tsx`: the only screen that changes. `HistoryEntry` shows the `details` pattern.
- `frontend/src/features/practice/parts.tsx`: `Parts`. Evidence comes directly after it, in both places.
- `frontend/src/shared/ui/form.tsx`: `Alert`.
- `frontend/src/shared/ui/usePanel.ts`: loading, retry, writing, pending, focus.
- `frontend/src/styles.css`: `.item-list`, `.field`, `.field-hint`, `.status-detail`, `.form-error`, `.button-quiet`, `summary`.

**Conventions**
- One column of cards, at most 34rem wide.
- The submit button of a form is solid. Secondary buttons are quiet.
- An alert sits directly above the control it belongs to.
- Success is a `p.status-detail` in a polite live region.
- Light and dark follow `prefers-color-scheme` through the tokens.

**Unchanged**
- All tokens and all other cards.
- The texts, order and behaviour of the timer, the finish form, Finish, Abandon and the history.
- The history summary line. It gets no file count: the count is in "Evidence (n)" inside the entry.

## Interaction and states
### Journeys
- **Add:** open Evidence → choose a file → Upload → "{name} added.", the file is in the list, the form is empty.
- **Download:** press the file name. The browser saves the file, the page stays.
- **Remove:** Remove → confirm → "{name} removed."
- **While finishing:** the same section stays above the finish form. Neither affects the other.

### States
| State | What is shown inside the opened section |
| --- | --- |
| Loading | Loading text only. |
| First load failed | Alert and Retry only. No list, empty text or form. |
| Later reload failed | Alert and Retry, then list and form as they were. |
| Empty | "No files yet.", then the form. |
| Files | List, then the form. |
| Uploading | "Uploading {name}…". Upload, every Remove and the file input are disabled. |
| Removing | The same controls are disabled. No extra text. |
| Write failed | The alert at its place. The chosen file stays. |
| Write succeeded | The message in the live region. |

- Pending disables only the controls of this section. Finish, Abandon, Save session and other evidence sections stay usable.
- The file input is disabled while a write runs. Otherwise a file chosen during an upload would be lost by the reset.
- A new write removes the old message and the old alert. A failed upload also removes "Uploading {name}…".
- Never show "{name} added." together with an upload alert.

### Where alerts go
- Upload: between the file field and the Upload button.
- Remove: above the list, or above "No files yet." if the list became empty.
- Load: at the top of the section, with Retry below it.

### Open and closed
- The browser owns the open state. Do not set `open` from React.
- Remember only that the section was opened once, and mount the content from then on.
- Saving a session moves it to the history. Its section is closed there and loads again when opened.
- A file that was chosen but not uploaded is then gone. This is accepted: no warning, and Save must not wait.

### Focus and keyboard
- Everything is native. Tab order: summary, then link and Remove for each file, file input, Upload.
- Opening the section does not move focus.
- After Upload, success or failure: the Upload button.
- After a successful Remove, or a 404: the file input.
- After another failed Remove, or Cancel: the same Remove button.
- After a successful Retry: the file input. After a failed one: the new Retry button.
- Focus never ends on `body`, and is never taken from a place the user moved to, such as Reflection.

### Screen readers
- The summary is plain text, not a heading. The session title above it is the heading.
- The live region exists before a message is put into it. Alerts stay outside it.
- The link's name is the file name only. The size is text beside it.
- "Remove" is the visible text, "Remove {name}" the accessible name.
- The form needs no heading and no accessible name. "Add a file" labels the input.

## Design contract
### `Evidence`
A new component is needed: no existing one lists files or uploads. It stays in `features/practice` and adds no shared primitive.
```
details.evidence
  summary                          "Evidence (2)"
  [once opened:]
    div[aria-live=polite]          [p.status-detail]
    [div.field                     load alert + Retry, as in SessionPanel]
    [p.status-detail               loading text]
    [remove alert]
    ul.item-list
      li
        span
          a[href][download]        "take 1.png"
          span.status-detail       "340 KB"
        button.button-quiet        "Remove"
    or p.status-detail             "No files yet."
    form
      div.field
        label                      "Add a file"
        input[type=file]
        p.field-hint               types and size
      [upload alert]
      button[type=submit]          "Upload" (solid)
```
- Put a space between link and size, so they do not read as one word.
- Show the whole name. It wraps. Do not shorten it with an ellipsis: endings such as "take 1" and "take 2" matter.
- Render names as text only.
- Keep the order the server sends. Key items by id.
- Use the file input as the browser draws it, with the button styled below. No drop zone and no hidden input behind a fake button.

### Sizes
- Below 1 MB: whole KB, at least "1 KB".
- From 1 MB: one decimal, without ".0". So "2.4 MB" and "25 MB".
- 1 KB is 1024 bytes, 1 MB is 1024 KB, as in the limit.

### Placement in `SessionPanel.tsx`
- Running session: after `Parts`, before the hint or the finish form, and outside that form.
- History entry: after `Parts`, inside the entry's `details`.

### `styles.css`
Add only this, before `.graph`. No new tokens.
```css
.evidence {
  margin-bottom: 1rem;
}
.evidence > summary {
  padding-block: 0.6rem;
  font-weight: 600;
}
.evidence .item-list > li {
  display: flex;
  flex-wrap: nowrap;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  margin: 0;
  padding: 0.5rem 0;
}
.evidence .item-list button {
  flex-shrink: 0;
}
.evidence .field-hint {
  margin-top: 0.35rem;
}
.evidence a {
  color: var(--accent);
}
input[type='file'] {
  padding: 0.35rem;
}
input::file-selector-button {
  font: inherit;
  font-weight: 600;
  min-height: 32px;
  margin-right: 0.75rem;
  padding: 0.25rem 0.75rem;
  border: 1px solid var(--muted);
  border-radius: 0.35rem;
  background: transparent;
  color: var(--accent);
  cursor: pointer;
}
```
Why some of these are needed:
- In the history the list is inside another `.item-list`, whose nested rules would change it. The `.evidence` rules make both places look the same.
- Without `flex-shrink: 0` a long file name squeezes "Remove" to one letter per line.
- The browser's default link blue does not belong to the palette.

A static mock with the real `styles.css` and exactly these rules was measured in Playwright's Chromium:
- No horizontal overflow at 1280, 375 and 320px, with a 120-character unbroken file name.
- Summaries 44px high, file inputs and buttons 47px or more.
- Screenshots were looked at for 1280px light and 375px dark only.

The mock is not the app: check the built screen again.

No icons, thumbnails, type badges, percentages, progress bar, toast, custom dialog or intro copy.

## Verification
Use a browser against a local server with a temporary data directory and setup token. `@playwright/test` with its installed Chromium starts in this sandbox. If no browser is available, say which checks did not run.

**Layout**, at 1280×800 and 375×812, light and dark
- [ ] The section looks the same in the running session and in a history entry.
- [ ] Name and size are on the left, Remove on the right, for short and long names.
- [ ] "Choose File" and links use the accent colour, also in dark.
- [ ] Summary, file input, Upload, Remove and Retry are at least 44px high.
- [ ] Hint and alert have space around them and do not touch the input or button.

**Long content**, at 375px and 320px
- [ ] 120-character unbroken name in the list, in the messages and chosen in the input: `scrollWidth <= clientWidth`.
- [ ] "Remove" stays on one line.

**States**
- [ ] See each state in the table. Delay the request to see loading and uploading.
- [ ] During an upload, Finish and typing a reflection still work.
- [ ] Refused type, too large and empty file: the alert is above Upload, the file stays chosen, nothing is added.
- [ ] Remove the same file in two tabs: the second shows "This file is already removed." above the list.
- [ ] Stop the server after opening, then upload: "Could not reach the server.", and the list stays.
- [ ] Save a session with evidence: its history entry shows the right count and files.

**Keyboard only**
- [ ] Open, choose, upload, download, remove, cancel a removal, retry a failed load.
- [ ] Focus follows the rules above. The outline is visible in both themes and is not cut off.

**Accessibility snapshot**
- [ ] Input "Add a file" with the hint as its description, and required.
- [ ] Links named by file, buttons named "Remove {name}".
- [ ] Messages are in the live region, alerts are not.
- [ ] No new heading, and no form inside a form.

**Covered by locked tests** (do not edit): texts, requests, counts, kept file and reflection, focus after Upload and Remove (`SessionPanel.evidence.test.tsx`), and the real-server flow (`frontend/e2e/auth.spec.ts`, CI only).

**Not covered by tests:** target sizes, wrapping, colours, focus after Retry, disabled input while writing, the state after a later reload fails. The designer review checks these.
