---
id: CH-12-p0-s1-implement-first-run
stage: plan
status: accepted
---

# First-run identity, authentication and owner authorization — plan

## Summary
Add SQLite (SQLx, one migration) and an `identity` module: token-protected first-run setup, Argon2id passwords, server-side cookie sessions, CSRF token, rate limit and a session middleware that provides the owner. A small auth panel in the React shell covers setup, sign-in and sign-out. API, schema and limits are in `spec.md`; build to them exactly.

UI/UX: required

## Files that change
- `backend/Cargo.toml`, `backend/Cargo.lock` — `sqlx = { version = "0.9.1", default-features = false, features = ["runtime-tokio", "sqlite", "migrate", "macros"] }`, `argon2 = "0.6"`, `sha2 = "0.11"`, `getrandom = "0.4"`; dev `serde_json = "1"`
- `backend/migrations/0001_identity.sql` — new (spec "Data")
- `backend/src/database.rs` — new
- `backend/src/identity.rs`, `backend/src/identity/{domain,repository,api}.rs` — new
- `backend/src/lib.rs` — modules, `AuthSettings`, new `app` signature, nest `/api/v1`
- `backend/src/main.rs` — read the three variables, open the database
- `backend/tests/identity.rs` — new; `backend/tests/http.rs`, `backend/tests/process.rs` — new signature and temp data dir
- `frontend/src/shared/api/auth.ts`, `frontend/src/features/auth/AuthPanel.tsx` (+ `.test.tsx`) — new
- `frontend/src/App.tsx` — render the panel, replace the "accounts are not available" note
- `frontend/src/App.test.tsx`, `frontend/src/main.test.tsx` — fetch stubs answer by URL
- `frontend/src/styles.css` — form, label, input, error styles
- `frontend/vite.config.ts` — add `/api` to the dev proxy
- `frontend/playwright.config.ts` — temp `SKILLKEEPER_DATA_DIR`, test `SKILLKEEPER_SETUP_TOKEN`; `frontend/e2e/auth.spec.ts` — new
- `Dockerfile` — `COPY backend/migrations/ ./migrations/`, `ENV SKILLKEEPER_DATA_DIR=/data`
- `compose.yml` — `SKILLKEEPER_SETUP_TOKEN: ${SKILLKEEPER_SETUP_TOKEN:-}`, `SKILLKEEPER_COOKIE_SECURE: ${SKILLKEEPER_COOKIE_SECURE:-true}`
- `.gitignore`, `.dockerignore` — `/data/`, `data`; also `backend/data/`
- `README.md` — status, setup with a token, variables, cookie note; `docs/architecture/decisions.md` — ADR-014 (provisioning and sessions)

## Public interface (tests and code both use this)
```rust
// skillkeeper::
pub async fn open_database(data_dir: &Path) -> Result<sqlx::SqlitePool, Box<dyn Error + Send + Sync>>;
pub struct AuthSettings {            // no Debug: holds the token
    pub pool: sqlx::SqlitePool,
    pub setup_token: Option<String>, // None = setup refused
    pub secure_cookies: bool,
}
pub fn app(static_dir: &Path, auth: AuthSettings) -> io::Result<Router>;
// Config and Config::new stay as they are.
```
- Each `app()` call has its own rate-limit window. A test that needs more than 10 setup/login calls builds a new router on the same pool.
- There is no "create second user" function. Cross-user tests insert user B with SQL plus an `argon2` hash, then log in through the API.
- Expiry tests set `sessions.expires_at` in the past with SQL.

## Code map
- `backend/src/lib.rs:20-40` `Config` — unchanged; add `DEFAULT_DATA_DIR` next to the constants
- `backend/src/lib.rs:53-81` `app` — static routes and security headers; the new API router is merged before the header layers
- `backend/src/main.rs:6-22` `main` — env parsing pattern to reuse; open the database before binding
- `backend/tests/http.rs:12-32` `fixture`, `request` — build an `AuthSettings` from a temp database
- `backend/tests/http.rs:101-113` — `/api/v1/unknown` must stay 404
- `backend/tests/process.rs:4-17` `command` — must set `SKILLKEEPER_DATA_DIR` to the temp dir
- `backend/tests/architecture.rs` — `identity/domain.rs` must not name axum or sqlx. Code outside `identity` (including `lib.rs`) must not write `crate::identity::repository`
- `frontend/src/App.tsx:12-75` `App` — status card, `setup-note` paragraph at line 68
- `frontend/src/health.ts` — `AbortSignal`, `unknown` + type-guard pattern to copy
- `frontend/src/App.test.tsx:8-32` — counts fetch calls; count only `/health` calls
- `frontend/src/main.test.tsx:4-19` — stub returns health for every URL
- `frontend/src/styles.css:1-33` tokens, `:94-105` `.status-card`, `:137-152` buttons
- `frontend/e2e/bootstrap.spec.ts` — relies on the only `role="status"` and on "Try again" being unique

## Order of work
1. Add the dependencies, then `cd backend && CARGO_HOME="$PWD/target/cargo-home" cargo fetch` (checks are offline). The tester may do this so the tests build.
2. Migration and `database.rs`: `SqliteConnectOptions` with `create_if_missing`, `foreign_keys(true)`, WAL, busy timeout 5 s; pool of 4; `sqlx::migrate!("./migrations")` — tests: fresh directory, reopen keeps the user, foreign keys on.
3. `identity/domain.rs`: username/password rules and a fixed-window limiter that takes `now` as an argument — inline unit tests, including window reset.
4. `identity/repository.rs`: conditional first-user insert (`INSERT … SELECT … WHERE NOT EXISTS (SELECT 1 FROM users)`, check rows affected); session create/find (`expires_at > now`)/list/delete, delete by `id AND user_id`; drop expired rows on login.
5. `identity/api.rs` and `identity.rs`:
   - `tokio::task::spawn_blocking` for Argon2, holding a shared `std::sync::Mutex` **inside** the closure (`unwrap_or_else(PoisonError::into_inner)`).
   - `argon2` 0.6: `Argon2::default().hash_password(pw)?.to_string()`, `verify_password(pw, &PasswordHash::new(&h)?)`. An unknown user's submitted password is hashed instead (same Argon2 work, no stored dummy hash).
   - `getrandom::fill` for tokens; compare setup and CSRF tokens by their SHA-256 digests.
   - `DefaultBodyLimit::max(4096)`, `no-store` on the API router.
   - Middleware: parse the cookie by exact name, find the live session, check CSRF for non-GET/HEAD, insert `Owner { user_id, session_id, … }`.
   - Database errors: `eprintln!` the error only, never request data; answer 500 `internal`. Request structs do not derive `Debug`.
6. `lib.rs`, `main.rs`: empty token = `None`; token under 16 characters or a bad `SKILLKEEPER_COOKIE_SECURE` = startup error. With no user and no token, print one line saying setup is disabled.
7. Backend tests in `tests/identity.rs`:
   - setup: success and cookie attributes; no token configured; wrong token; repeat → 409; two concurrent setups → one user; bad username/password lengths
   - hash starts `$argon2id$`; token stored only as its hash
   - login: success; wrong password and unknown user give identical responses; 11th attempt → 429; non-JSON → 415; oversized → 413
   - protected routes without, with garbage, and with expired cookie → 401
   - logout: without or with wrong CSRF → 403 and session still works; with it → 204 and replay → 401
   - two users: A lists only own sessions; A deleting B's id → 404 and B still signed in; own id → 204
   - `process.rs`: run the real server, send a setup and a bad login, assert neither password nor token is in stderr; short token fails startup
8. Frontend: `shared/api/auth.ts` (typed calls, validate responses as `unknown`, `credentials: 'same-origin'`), `AuthPanel`, styles.
   - States: loading; unavailable (`role="alert"`, button "Retry sign-in"); setup form ("Setup token", "Username", "Password", "Create account"); sign-in form ("Username", "Password", "Sign in"); signed in ("Signed in as {name}", "Sign out").
   - A malformed response counts as unavailable. Do not use `role="status"`.
   - Forms use `method="post"` and `preventDefault`; button disabled while pending; labelled inputs with `type="password"` and `autocomplete`.
   - Errors in `role="alert"`: wrong credentials, wrong setup token, invalid input, too many attempts, network failure. 409 on setup switches to sign-in. Sign-out returning 401 shows sign-in; any other failure stays signed in with an error.
   - Tests cover each state and message, and that logout sends `X-CSRF-Token`.
9. Vite proxy, Playwright config and `e2e/auth.spec.ts` (setup → sign out → sign in; CI only), Dockerfile, compose, ignore files, README, ADR-014.

## Risks
- Container cannot write the database: `/data` is already owned by UID 10001; the CI image smoke test starts the server on a volume.
- Cargo reaches C code (bundled SQLite) for the first time: `rust:alpine` ships `gcc` and `musl-dev` is installed; only CI proves the image build.
- Rust coverage gate (80% lines) is CI only: the tests above cover each error path that can be triggered.

## Left out deliberately
- User management and a second account — no public registration, one self-hoster.
- Password change and reset — not in the ticket.
- Session list in the UI — the endpoints exist for revocation and owner scoping.
- Sliding expiry, per-IP limits, `tracing`, OpenAPI, database readiness in `/health`.

## Proof
```bash
cd backend && CARGO_HOME="$PWD/target/cargo-home" cargo test --locked --offline --lib --test identity --test http --test process
cd frontend && ./node_modules/.bin/vitest run --reporter=verbose src
```

## Open questions
- [x] Should setup require an operator-set `SKILLKEEPER_SETUP_TOKEN`? Without it, whoever reaches a fresh instance first owns it. Default: yes, setup is disabled until the token is set. → yes, setup is disabled until the token is set (default)
- [x] Should the session cookie be `Secure` by default? Plain-HTTP LAN users must then opt out. Default: yes, with `SKILLKEEPER_COOKIE_SECURE=false` as the opt-out. → yes, with `SKILLKEEPER_COOKIE_SECURE=false` as the opt-out (default)
- [x] How long should a session last? Default: 7 days from sign-in, no renewal. → 7 days from sign-in, no renewal (default)
- [x] Is there any way to add a second account now? Default: no; cross-user tests insert it directly. → no; cross-user tests insert it directly (default)
