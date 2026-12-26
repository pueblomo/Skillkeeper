RUN: 187

# Skills and competencies — design

## Existing design
- `frontend/src/styles.css`: colour tokens with a dark variant via `prefers-color-scheme`; one solid `button` (44px, disabled state); `input`, `.field`, `.field-hint`, `.form-error`, `.status-detail`; `:focus-visible` outline in `--accent`.
- `frontend/src/features/auth/AuthPanel.tsx`: card `<section className="status-card auth-card" aria-labelledby>` with an `h2`; the `Field` label pattern; the `pressed` ref that gives focus back after a disabled button.
- `frontend/src/App.tsx`: one column in `.overview` (54rem); cards are at most 34rem.
- Unchanged: header, intro, status card, every auth view and its text, all tokens.
- The panel adds no `role="status"`.

## Interaction and states
One signed-in panel with no routing. The subsections give the journeys, states, focus, keyboard and responsive rules.

### User flows
No router. Every flow starts signed in, with the panel under the Account card.
- **Start:** "New skill" → Add skill. "New competency" → Add competency. It starts Unassigned.
- **Share a competency:** pick it under each skill → Link. It stays one item, listing every skill after "In:".
- **Change:** Edit → change fields or Status → Save. Cancel discards.
- **Pause or archive:** Edit → Status → Save. The item leaves the Active view.
- **Reactivate:** Show "Paused" or "Archived" → Edit → Status "Active" → Save.
- **Unlink:** Remove under the skill. Skill and competency both stay.
- **Session ended:** a write shows "Your session ended. Reload the page to sign in." and keeps the input. A failed load shows the load error.
- **Sign out:** the panel unmounts. Loaded data and unsaved input are dropped, so none carries to another account.

**Load**
- Loading: one card with `p.status-detail` "Loading your skills…". No forms yet.
- Load failure: the same card with `p.form-error[role=alert]` "Could not load your skills." and button "Retry loading".
- A failed reload after a write keeps the lists and open forms, and shows that alert and button above them.
- The first load never moves focus. After a successful Retry, focus the "Skills" heading.

**View**
- Select "Show": Active (default), Paused, Archived. It filters both lists. Changing it keeps focus on the select.
- The item being edited stays listed whatever its status or the view, so typed input is never lost.
- A successful create switches the view to Active, so the new item is visible.
- Empty: `p.status-detail` "No {view} skills yet." / "No {view} competencies yet.". The create form below is the next action.

**Forms**
- Uncontrolled, `onSubmit` with `preventDefault`. Enter submits from inputs.
- Name is `required`. No `maxLength`: it counts differently from the server and would cut emoji. The server's 400 message covers limits.
- Defaults: Priority Normal, Type Knowledge.
- Create success: reset that form. Focus stays on its submit button.
- Edit: one open form per section. Opening another in the same section discards the first.
- Edit fields start from the values and revision at open time. A reload does not remount the form.
- Cancel closes, discards, and clears that form's error.

**Writes**
- While one is pending, every write button and Cancel are disabled. A second Enter sends nothing.
- One error at a time, directly above the buttons of the form or control that failed. Cleared by the next write.
- Messages are the ones in plan step 8. Typed and selected values stay.

**Focus**
- Edit → the form's Name field.
- Save success or Cancel → that item's "Edit {name}" button. If the item left the view → the section `h2`.
- Failed write → back to the pressed button (the `pressed` pattern from `AuthPanel`).
- Remove or Link success, when the pressed button is gone → that skill's `h3`.
- Move focus only after the reload has rendered the target, and only if focus is on `body` or was inside the closed form.

**Archive and pause**
- Status is changed only in the edit form. There is no delete, archive shortcut or confirmation.
- Only the edited item changes. Its fields and memberships stay.
- A paused or archived competency stays listed under its skills, marked "(paused)" or "(archived)". It can still be removed.
- A paused or archived skill keeps its competencies and its Link picker.
- Paused competencies can be linked. Archived ones are not offered.

**Responsive and theme**
- One column at every width. There is no breakpoint-specific layout.
- Long names, text and option labels wrap or stay inside their control. Item rows and button groups wrap.
- Light and dark follow `prefers-color-scheme` through the existing tokens. State is always given in words, never by colour alone.

**Membership**
- The picker is a `<form>` with a `required` select. First option: value `""`, text "Choose a competency".
- Nothing left to link → no picker and no button.
- No confirmation for Remove: it can be linked again.

## Data, API and security contract
`spec.md` (Data, API) is exact. The UI and backend rely on this:

**Relationships**
- A user owns skills and competencies. `skill_memberships` joins them, many-to-many, one row per pair.
- Composite `(owner_id, id)` foreign keys make a cross-user link impossible in the database.
- A skill carries `competencyIds`. "In:" is derived from the skills on the client.

**Owner scoping, session, CSRF**
- The owner comes only from the session (`Extension<Owner>`). No request field names it.
- All curriculum routes sit inside the existing `protected` router: no session 401, non-GET without a valid CSRF header 403, `no-store` on responses. Do not change that check.
- Every query filters by `owner_id`. Another user's id, in path or body, gives the same 404 as an unknown id, never 409, and changes nothing.
- The UI sends `X-CSRF-Token` from `account.csrfToken` on every write. It keeps no token or data in browser storage.

**Validation**
- The server decides. Name: trimmed, 1–120 characters, no control characters. Description and target: at most 2000. Else 400.
- Missing field or unknown status, type or priority: 422. Unknown list filter: 400. Body limit: 64 KiB.
- An update sends every field plus `revision`. Stale gives 409. A duplicate link gives 409.
- The client validates API responses as `unknown` before use, and renders user text as text only.

## Design contract
Reuse the existing cards, fields, buttons and tokens. The only new variant is `.button-quiet`.


### Structure
`CurriculumPanel.tsx`:
```
div.curriculum
  div.field                      label "Show" + select
  section.status-card            aria-labelledby → h2 "Skills" (tabIndex -1)
    ul.item-list | p.status-detail
    form.new-item                h3 "New skill"
  section.status-card            h2 "Competencies" (tabIndex -1)
    ul.item-list | p.status-detail
    form.new-item                h3 "New competency"
```
- Every create and edit form has `aria-labelledby` pointing to its heading (edit: `h3` "Edit skill" / "Edit competency"). The repeated "Name" labels then have context.
- Ids come from `useId` or carry the item id, so they are unique with both edit forms open.
- Labels are exactly: Name, Description, Target, Priority, Type, Status. Use `label htmlFor`; never wrap a `select` in its label.
- Name is `input type="text"`. Description and Target are `textarea rows={3}`.
- Option texts are sentence case: Low/Normal/High, Knowledge/Practical/Mixed, Active/Paused/Archived.

**Skill item** (`li`), in order:
1. `h3` name (`tabIndex={-1}`).
2. `p.status-detail`: "High priority" (or "Normal priority", "Low priority").
3. Description, then "Target: …". Omit empty ones. `white-space: pre-wrap`.
4. Nested `ul`: "{name} · Practical", plus " (paused)" or " (archived)"; quiet button, visible "Remove", `aria-label="Remove {competency} from {skill}"`.
5. Picker: select labelled "Competency for {skill}"; quiet button, visible "Link", `aria-label="Link to {skill}"`.
6. Quiet button, visible "Edit", `aria-label="Edit {skill}"`.

**Competency item** (`li`): `h3` name; `p.status-detail` type; description if any; "In: {skill}, {skill}" (same status suffixes) or "Unassigned"; quiet "Edit" button with `aria-label="Edit {name}"`.

**Editing:** the form replaces the item's content inside the same `li`. Buttons: "Save" (solid), "Cancel" (quiet), in `div.actions`.

No icons, badges, colour coding, counts or intro copy. Status and priority are always words.

`AuthPanel.tsx`: return the card, then `children(account)` as a sibling while signed in.

`App.tsx`: pass the panel; remove `.setup-note`.

### `styles.css`
Only these changes. No new tokens.
- Extend the `input` rule to `input, select, textarea`. Add `textarea { resize: vertical; }`.
- Add `select`, `textarea`, `h3` to the `:focus-visible` outline rule.
- Remove `.setup-note`.
- `.curriculum { margin-top: 1.5rem; overflow-wrap: anywhere; }`
- `.curriculum > * { max-width: 34rem; }`
- `.curriculum > .status-card + .status-card { margin-top: 1.5rem; }`
- `.curriculum h3 { font-size: 1rem; margin: 0 0 0.5rem; }`
- `.item-list { list-style: none; margin: 0 0 1.5rem; padding: 0; }`
- `.item-list > li { border-bottom: 1px solid var(--border); padding: 1rem 0; }`
- `.item-list > li:first-child { padding-top: 0; }`
- `.item-list p { margin: 0 0 0.5rem; white-space: pre-wrap; }`
- `.item-list ul { list-style: none; margin: 0 0 1rem; padding: 0; }`
- `.item-list ul li { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.5rem; margin-bottom: 0.5rem; }`
- `.actions { display: flex; flex-wrap: wrap; gap: 0.5rem; }`
- `.button-quiet { background: transparent; color: var(--accent); border-color: var(--muted); }`

`.button-quiet` is the one new variant. Lists repeat Remove, Link and Edit on every item; solid, they would bury Add and Save. The existing `button:disabled` rule already outranks it.

## Verification
At 1280×800 and 375×812, light and dark:
- Loading, load error, empty (all three views), filled list, edit form, save error, conflict.
- Cards match the Account card in width, radius and padding, with 1.5rem between them.
- At 320px, with 120-character unbroken names and 2000-character text: `scrollWidth <= clientWidth`.
- Every button, input and select is at least 44px high.
- Input borders, quiet buttons and focus outlines are clearly visible in both themes.

Keyboard only:
- Create a skill and a competency, link, remove, edit, archive, switch view, reactivate.
- Focus is always visible and follows the Focus rules; it never ends on `body`.

Screen reader semantics (accessibility snapshot):
- Headings run `h1` → `h2` → `h3`. Forms are named. Errors are alerts. No new `status` role.
- Button names include the item name.

Test coverage (locked tests; do not edit them):

| Area | Where |
| --- | --- |
| Create, update, pause, archive, reactivate, shared membership, filters | `backend/tests/curriculum.rs` |
| Other user's ids, 401, CSRF 403, limits, 422, stale revision | `backend/tests/curriculum.rs` |
| Loading, errors, retry, create, edit, link, conflict, focus, unique ids | `CurriculumPanel.test.tsx` |
| Panel only when signed in | `AuthPanel.test.tsx` |
| Real-server flow, reload, 375px overflow in both themes (CI only) | `frontend/e2e/auth.spec.ts` |

The tests do not check target sizes, contrast, 320px wrapping or focus after Link and Remove. The designer review checks those in the browser.

Tools: `vitest run src`; Playwright browser tools against a local server with a temporary data directory and setup token.
