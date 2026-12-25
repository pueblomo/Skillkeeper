RUN: 147

# First-run identity — design

## Existing design
- `frontend/src/App.tsx`: header wordmark, skip link, one `main.overview` column: `h1`, `.intro`, `section.status-card`, `.setup-note`. It is the only screen. There is no component library or router.
- `frontend/src/styles.css`: colour tokens with a dark variant through `prefers-color-scheme`, one solid `button` style (44px min height, disabled state), `:focus-visible` outline in `--accent`.
- Reuse `.status-card` (with its `h2`), `.status-detail`, the `button` style and the tokens. Follow `health.ts` for requests.
- Keep unchanged: header, `h1`, intro, the status card and its copy, the tokens, the button style.

## Interaction and states
`AuthPanel` is one card with one view at a time. Each view has an `h2`.

| View | `h2` | Content |
| --- | --- | --- |
| Loading | Account | "Checking sign-in…" (`.status-detail`). No button. |
| Unavailable | Account | `role="alert"`: "Sign-in is unavailable. Check your server connection." Button "Retry sign-in". |
| Setup | Create your account | Setup token, Username, Password, button "Create account". |
| Sign-in | Sign in | Username, Password, button "Sign in". |
| Signed in | Account | "Signed in as {name}", button "Sign out". |

- Never use `role="status"` in the panel. Show at most one `role="alert"` at a time.
- The words "Signed in as" appear only in the signed-in view.

Fields:

| Label | `type` | `autocomplete` | Other |
| --- | --- | --- | --- |
| Setup token | password | off | `required` |
| Username (setup, sign-in) | text | username | `required`, `autoCapitalize="none"`, `spellCheck={false}`; setup adds `minLength={3}` |
| Password (setup) | password | new-password | `required`, `minLength={12}` |
| Password (sign-in) | password | current-password | `required` |

- No `maxLength`: it silently cuts pasted passwords. The server rejects too-long input.
- Setup hints, under their inputs and linked with `aria-describedby` (not inside `<label>`, so the accessible name stays exact):
  - Setup token: "The SKILLKEEPER_SETUP_TOKEN value set on the server."
  - Username: "3–64 characters."
  - Password: "12–128 characters."
- No placeholders, no show-password toggle, no confirm field, no `autoFocus`.

Pending:
- Disable only the button. Keep its label. Inputs stay enabled, so Enter keeps focus where it was. A disabled button also blocks a second Enter.
- Clear the old error when a new request starts.
- A failed submit keeps the form and the typed values.

Messages (`role="alert"`, directly above the button):

| Case | Text |
| --- | --- |
| 401 on sign-in | Wrong username or password. |
| 403 on setup | The setup token was not accepted. Check SKILLKEEPER_SETUP_TOKEN on the server. |
| 400 | Invalid input. Use 3–64 characters for the username and 12–128 for the password. |
| 429 | Too many attempts. Wait a minute, then try again. |
| Network failure | Could not reach the server. Check your connection, then try again. |
| Other or malformed response | Something went wrong. Try again. |
| 409 on setup (now on the sign-in view) | An account already exists. Sign in instead. |
| Sign-out failed (not 401) | Could not sign out. You are still signed in. Reload the page if this continues. |

Focus:
- When a user action changes the view (setup, sign-in, sign-out, 409, retry result), focus the new `h2` (`tabIndex={-1}`). Otherwise focus falls to `body`.
- Do not move focus on the first load.
- Tab order is document order. Submit works with Enter.

## Design contract
`App.tsx`:
- Order: status card, `AuthPanel`, `.setup-note`.
- Note text: "The application foundation is ready for development. Learning features are not available in this build."

`AuthPanel.tsx`:
- `<section className="status-card auth-card" aria-labelledby="auth-heading">`. No icons, badges or extra intro copy.
- Each view uses `<form method="post">` with `preventDefault` where it submits data. Sign out and Retry are `type="button"`.
- Field: `<div className="field">` with `label`, `input`, optional `p.field-hint`.
- Error: `<p className="form-error" role="alert">`.
- A long username must wrap (`overflow-wrap: anywhere`).

`styles.css`, only these additions:
- `.auth-card { margin-top: 1.5rem; overflow-wrap: anywhere; }`
- `.field { margin-bottom: 1rem; }`
- `.field label { display: block; font-weight: 600; margin-bottom: 0.35rem; }`
- `input`: `font: inherit; width: 100%; min-height: 44px; padding: 0.5rem 0.75rem; border: 1px solid var(--muted); border-radius: 0.5rem; background: var(--background); color: var(--text);`
  - Use `--muted` for the border. `--border` is below 3:1 against the card.
- Add `input:focus-visible` and `h2:focus-visible` to the existing focus-outline rule.
- `.field-hint { margin: 0.35rem 0 0; color: var(--muted); font-size: 0.875rem; }`
- `.form-error { margin: 0 0 1rem; color: var(--status-error); font-weight: 650; }`

No new tokens, colours or button variants.

## Verification
- At 1280×800 and 375×812, in light and dark: setup, sign-in, signed in, unavailable and one error each. Card matches the status card in width, padding and radius.
- At 320px wide, and with a 64-character username: no horizontal scroll (`scrollWidth <= clientWidth`).
- Keyboard only: setup → sign out → sign in. Focus is always visible and lands on the new heading after each view change. First load does not move focus.
- Each label focuses its input when clicked. Hints are read as descriptions. Errors are announced.
- While a request is pending, the button is disabled and a second Enter sends nothing.
- "Refresh status" and "Try again" still work, and the panel adds no `role="status"`.
- Tools: `vitest run src`, and the Playwright browser tools for screenshots against a local server with a temporary data directory and setup token.
