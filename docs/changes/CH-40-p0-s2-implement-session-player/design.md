RUN: 225

# Session player — design

The texts, labels and messages in `plan.md` steps 8 and 9 are exact and tested. This file adds layout, semantics and behaviour. It repeats a text only where it needs placing.

## Existing design
**Reuse**
- `frontend/src/features/practice/ExercisePanel.tsx`: the neighbouring card and the pattern to follow. Its `dl` detail, competency checkboxes and link names move to `parts.tsx`.
- `frontend/src/shared/ui/form.tsx`: `Alert`, `TextField`, `Choice`, `sentence`, `suffix`.
- `frontend/src/shared/ui/usePanel.ts`: loading, retry, writing, focus.
- `frontend/src/styles.css`: `.status-card`, `.field`, `.field-hint`, `.item-list`, `.actions`, `.button-quiet`, `.status-detail`, `.form-error`, `.check`, `summary`.

**Conventions**
- One column of cards inside `.curriculum`, at most 34rem wide, 1.5rem apart.
- Solid button for the main action, quiet button for the secondary one.
- Status is always words, never colour alone.
- An alert sits directly above the buttons of its form.
- Light and dark follow `prefers-color-scheme` through the tokens.

**Unchanged**
- All tokens, and the texts and behaviour of the Account, Skills and Competencies cards.
- The Exercises card, apart from the Start button and its alert.

## Interaction and states
### Journeys
- **From an exercise:** Start → focus and view move up to the "Practice session" heading → read and practise → Finish → Save session.
- **Free practice:** choose mode and competencies, or neither → Start free practice.
- **Return later:** the running session is shown at once, with no resume step.
- **Abandon:** one press, no confirmation. The session stays in the history.
- **Look back:** open History, then an entry.

### States
| State | What is shown below the h2 |
| --- | --- |
| Loading | Loading text (`p.status-detail`) only. |
| First load failed | Alert and Retry only. |
| Later reload failed | Alert and Retry, then the content as it was. Open forms stay. |
| Nothing running | Free practice form, then history. |
| Running | Session, hint, Finish and Abandon, then history. |
| Finishing | Session, then the finish form in place of hint and buttons, then history. |
| Write pending | Every button in this card and every Start is disabled. Inputs stay usable. |
| Write succeeded | "Session saved." or "Session abandoned." under the h2. A start shows no message: the running session is the confirmation. |

- "No sessions yet." appears only when the user has no sessions at all. With a first session running and nothing ended, show neither that text nor an empty History.
- The exercises below are rendered in every one of these states.

### Where alerts go
- Free practice start (`start`): above "Start free practice".
- Finish: above "Save session" and "Back".
- Abandon (`abandon`): above "Finish" and "Abandon", below the hint.
- Exercise start (`start-{id}`): in that exercise's list item, above its buttons.
- **After a 409 or 404 the reload can remove the place an alert belongs to.** Then show it directly under the live region, above the content:
  - `start`, when a session turns out to be running
  - `abandon`, when nothing is running any more
- Never show the same alert twice.
- Pressing Finish or Back clears an old alert.

### Timer
- It keeps counting while the finish form is open. The duration field does not follow it.
- It shows digits only. There is no pause, progress bar or colour change, also past the planned minutes.
- `role="timer"` is silent by default. Do not add `aria-live`, or it would speak every second.
- Do not add an `aria-label`. It could replace the digits for a screen reader.

### Forms
- Uncontrolled, as in `ExercisePanel`. A reload must not remount an open form.
- Browser validation covers the duration. No `maxLength` on Reflection: the 400 message covers it.
- After 409 or 404 on finish, "Save session" stays enabled and all input stays.

### Focus and keyboard
- Everything is native: Tab moves, Enter or Space presses a button or toggles a summary.
- Tab order is DOM order.
- Start, Save session and Abandon → the h2. Finish → Duration. Back → Finish, or the h2 if the session is gone.
- Failed write → the pressed button. If it is gone or stays disabled → the h2.
- Successful Retry → the h2. The first load and the timer never move focus.
- React must not reuse one button for another action, for example "Finish" becoming "Save session". `usePanel` would then see the pressed button as still there.

### Screen readers
- The section is labelled by its h2, so it is the region "Practice session" in every state.
- h3: session title, "Free practice", "Finish session", "History ({n})" and each entry title.
- Both forms have `aria-labelledby` pointing to their h3.
- The over-a-day hint is linked to Duration with `aria-describedby`.
- The `aria-live="polite"` container exists from the first render, also while loading. It holds only the success message.
- Start shows "Start" and has `aria-label="Start {title}"`.

## Design contract
### Practice session card
`SessionPanel` returns a fragment: the section, then `children(…)`. No wrapper element, because the card width and gap depend on direct children of `.curriculum`.
```
section.status-card                aria-labelledby → h2
  h2 "Practice session"            tabIndex -1
  div[aria-live=polite]            holds p.status-detail after a success
  [alert whose place is gone]
  [load alert + Retry]             in div.field, as in ExercisePanel

  nothing running:
  form                             aria-labelledby → h3
    h3 "Free practice"
    Choice "Mode"
    CompetencyPicker
    [alert]
    button                         "Start free practice"

  running or finishing:
  h3                               exercise title or "Free practice"
  p.status-detail                  "Practice · started 14:05"
  p.timer[role=timer]              "4:05"
  Parts                            Instructions, Materials, Success criteria, Competencies

  running:
  p.status-detail                  the hint
  [alert]
  div.actions                      "Finish" (solid), "Abandon" (quiet)

  finishing:
  form                             aria-labelledby → h3
    h3 "Finish session"
    div.field                      Duration (minutes), [p.field-hint]
    Choice "Result"
    TextField "Reflection"         multiline
    [alert]
    div.actions                    "Save session" (solid), "Back" (quiet)

  history:
  details.history                  or p.status-detail.history "No sessions yet."
    summary > h3                   "History (3)"
    ul.item-list
      li > details
        summary                    h3 title, span.status-detail meta line
        Parts                      Reflection first, then as above
```
- Text parts are always open in the running session: they are what the user works from.
- Leave out empty parts. Always show Competencies.
- User text is rendered as text only, with its line breaks.
- The browser owns the open state of every `details`. Do not set `open` from React.
- Key the entries by session id, so an opened one stays open after a reload.
- Entries keep the order the server sends.

### Dates and times
- Use the browser's locale: `toLocaleTimeString` with `timeStyle: 'short'` for "started", `toLocaleDateString` with `dateStyle: 'medium'` for the history.
- The history date is the start date.
- Write each meta line as plain text in one element. A `<time>` element inside it would break the locked text lookups.

### Exercises card
- Active exercise: `div.actions` below `details` with "Start" (solid), then "Edit" (quiet). The alert is between `details` and `div.actions`.
- Archived exercise: "Edit" only.
- While an exercise is being edited, its form replaces the whole item, Start included.

### `styles.css`
Drop the `.item-list` prefix from the `dl`, `dt` and `dd` rules. Then add only this. No new tokens.
```css
.timer {
  margin: 0 0 1rem;
  font-size: 2rem;
  font-weight: 650;
  line-height: 1.2;
  font-variant-numeric: tabular-nums;
}
.history {
  margin-top: 1rem;
}
.history > summary {
  padding-block: 0.6rem;
}
```
In `button:disabled`, change `cursor: wait` to `cursor: default`. Start can now stay disabled for as long as a session runs, and a waiting cursor would say the page is busy.

These rules were tried in a static mock with the real `styles.css` in headless Chrome:
- No horizontal overflow at 1280, 375 and 320px, with 120-character unbroken titles and text.
- Summaries were at least 44px high and buttons 47px.
- Light and dark were looked at only at 375px.

The mock is not the app: check the built screen again.

No icons, badges, result colours, intro copy, success banner, dialog, sticky bar or new shared component.

## Verification
Use a browser against a local server with a temporary data directory and setup token. In this sandbox the Playwright MCP browser could not start. Headless Chrome through `@playwright/test` with `channel: 'chrome'` did. If no browser is available, say which checks did not run.

**Layout**, at 1280×800 and 375×812, light and dark
- [ ] The card has the width, padding and radius of its neighbours, with 1.5rem above and below.
- [ ] The timer is the largest text in the card, and its digits do not jump sideways.
- [ ] Start and Edit are side by side, Finish and Abandon too.
- [ ] Buttons, inputs, selects, checkbox rows and summaries are at least 44px high.
- [ ] Exercise details look as before the `dl` rules moved.

**Long content**, at 375px and 320px
- [ ] 120-character unbroken title and competency name, 2000-character reflection: `scrollWidth <= clientWidth`, while running, finishing and with a history entry open.
- [ ] Line breaks in Instructions and Reflection are kept.

**States**
- [ ] See each state in the table, with the exercises below it.
- [ ] First session running, none ended: no "No sessions yet." and no "History (0)".
- [ ] Two tabs: start in A, then free practice in B. B shows the running session and "A session is already running." under the heading.
- [ ] Two tabs: finish in A, then Abandon in B. B shows "This session already ended elsewhere." above the free practice form.
- [ ] Two tabs: finish in A, then Save session in B. B keeps all typed input, and Back leads to the free practice form.
- [ ] Reload while running: the timer continues.
- [ ] An open history entry stays open after another session is saved.

**Keyboard only**
- [ ] Start an exercise, finish it with a result, open its history entry, start free practice, abandon it.
- [ ] After Start on an exercise the "Practice session" heading is focused and in view.
- [ ] The outline is visible in both themes. Focus follows the rules above and never ends on `body`.

**Accessibility snapshot**
- [ ] Region "Practice session", forms "Free practice" and "Finish session", h2 → h3.
- [ ] One `timer`, without a live setting. No new `status` role.
- [ ] The success message is inside the live container, which is there before the message.
- [ ] Start buttons include the exercise title.

**Covered by locked tests** (do not edit): texts, request bodies, timer values, kept input, most focus moves, history content (`SessionPanel.test.tsx`), Start buttons (`ExercisePanel.start.test.tsx`), card order (`App.sessions.test.tsx`), and the real-server flow (`frontend/e2e/auth.spec.ts`, CI only).

**Not covered by tests:** target sizes, contrast, wrapping, focus after Retry, the free practice alert when a session is already running, and the empty text while a first session runs. The designer review checks these.
