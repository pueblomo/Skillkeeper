---
id: CH-12-p0-s1-implement-first-run
stage: spec
status: draft
---

# First-run identity, authentication and owner authorization — spec

## Requirements
1. On start the server creates the data directory if needed, opens `skillkeeper.db` (WAL, foreign keys, busy timeout) and applies versioned migrations. Reopening an existing database succeeds and keeps its data.
2. Setup needs the operator's `SKILLKEEPER_SETUP_TOKEN`. Unset or empty: setup is refused and the server still starts. Set but shorter than 16 characters: startup fails. There is no default token or password.
3. Setup creates the first user only while the users table is empty, atomically. Afterwards it returns 409, with or without the right token.
4. Username: trimmed, 3–64 characters, no control characters, unique ignoring case. Password: 12–128 characters. Request bodies over 4 KiB are refused.
5. Passwords are stored as Argon2id PHC strings. Passwords, setup token, session token and hashes are never logged or returned.
6. A session is a random 256-bit token in an `HttpOnly; SameSite=Strict; Path=/; Max-Age=604800` cookie, `Secure` unless `SKILLKEEPER_COOKIE_SECURE=false`. The database holds only its SHA-256. It expires 7 days after login (absolute, no sliding renewal).
7. Logout deletes the session server-side and clears the cookie. A replayed old cookie gets 401.
8. Every `/api/v1` route except setup status, setup and login requires a live session, else 401. The owner comes only from the session.
9. Unsafe authenticated requests need the session's `X-CSRF-Token`, else 403 and nothing changes. Setup and login accept only `application/json` (415 otherwise). No CORS headers are sent.
10. Setup and login together allow 10 attempts per 60 seconds per process, then 429, even with correct credentials. Password hashing runs one at a time, off the async threads.
11. Unknown user and wrong password give the same 401 `invalid_credentials`, and both do the Argon2 work.
12. A user can list and revoke only their own sessions. Another user's session id gives 404 and leaves it untouched.
13. The web app shows: loading, unavailable with retry, setup form, sign-in form, or "Signed in as …" with Sign out.
14. All `/api/v1` responses carry `Cache-Control: no-store`.

## Design

### Configuration
| Variable | Default | Container |
| --- | --- | --- |
| `SKILLKEEPER_DATA_DIR` | `../data` | `/data` |
| `SKILLKEEPER_SETUP_TOKEN` | unset (setup off) | from compose env |
| `SKILLKEEPER_COOKIE_SECURE` | `true`; only `true`/`false` accepted | from compose env |

### Data (`backend/migrations/0001_identity.sql`)
```sql
CREATE TABLE users (
  id TEXT PRIMARY KEY NOT NULL,
  username TEXT NOT NULL UNIQUE COLLATE NOCASE,
  password_hash TEXT NOT NULL,
  created_at INTEGER NOT NULL            -- unix seconds
) STRICT;
CREATE TABLE sessions (
  id TEXT PRIMARY KEY NOT NULL,          -- public id, not the token
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  token_hash BLOB NOT NULL UNIQUE,       -- SHA-256 of the cookie value
  csrf_token TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
) STRICT;
CREATE INDEX sessions_user ON sessions(user_id);
```
Ids are 128 random bits as hex. Tokens are 256 random bits as hex.

### API
Errors are `{"error":"<code>"}`.

| Route | Request | Success | Errors |
| --- | --- | --- | --- |
| `GET /api/v1/auth/setup` | – | 200 `{"required":bool}` | |
| `POST /api/v1/auth/setup` | `{"setupToken","username","password"}` | 201 session body + cookie | 400 `invalid_input`, 403 `invalid_setup_token`, 409 `already_initialized`, 429 `rate_limited` |
| `POST /api/v1/auth/login` | `{"username","password"}` | 200 session body + cookie | 401 `invalid_credentials`, 429 `rate_limited` |
| `GET /api/v1/auth/session` | cookie | 200 session body | 401 `unauthenticated` |
| `POST /api/v1/auth/logout` | cookie, CSRF | 204, cookie cleared | 401, 403 `csrf_failed` |
| `GET /api/v1/auth/sessions` | cookie | 200 `[{"id","createdAt","expiresAt","current"}]`, unexpired only | 401 |
| `DELETE /api/v1/auth/sessions/{id}` | cookie, CSRF | 204 | 401, 403, 404 `not_found` |

Session body: `{"userId","username","csrfToken"}`. Cookie name: `skillkeeper_session`.

Check order for setup: rate limit, already initialized (409), token (403), input (400).
Framework rejections (413, 415, malformed JSON) keep axum's default response.

### Backend modules
- `backend/src/database.rs`: `open_database`.
- `backend/src/identity.rs` plus `identity/{domain,repository,api}.rs`: validation and rate window (pure), SQL (parameterized, every session query bound to `user_id` where an id comes from the client), handlers and the session middleware.
- The middleware is applied with `route_layer` to one protected router. Later modules add routes there and read `Extension<Owner>`.
- `app()` keeps its static routes, security headers and 404 for unknown paths.

### Frontend
`features/auth/AuthPanel.tsx` with `shared/api/auth.ts`, rendered by `App` below the existing status card. It reuses the `.status-card` style and the tokens `--surface`, `--border`, `--accent`, `--muted`, `--status-error`. The CSRF token stays in memory only.

## Concerns
- **Size.** About 1200 added lines are `Cargo.lock` (SQLx). The PR will exceed `max_diff_lines = 800`, which only adds a warning. SQLx is ADR-011's choice. The probe lockfile lists `sqlx-mysql`/`sqlx-postgres` as unbuilt optional entries but no `rsa`; CI's RustSec audit is the real check.
- **Owner review.** Risk paths change: identity code, a migration, `Cargo.*`, `Dockerfile`, `compose.yml`, `playwright.config.ts`, `vite.config.ts`. None weakens a gate.
- **Rate limit is global.** Someone who can reach the port can block sign-in for up to a minute at a time. Behind Docker or a proxy every client has the same IP, so per-IP would be no better. Acceptable for a private deployment. It resets on restart.
- **Secure cookie by default.** Plain HTTP on a LAN address needs `SKILLKEEPER_COOKIE_SECURE=false`, or the browser drops the cookie. Safari may also drop it on `http://localhost`. README says so.
- **No password reset or change.** A forgotten password needs direct database work. No learning data exists yet.
- **Memory.** Argon2id default (19 MiB, t=2) is serialised so it fits the 128 MiB limit.
- **`/health`** still reports the process only; a broken database stops startup, not later health checks.
- **Ticket dependencies.** #1 is in the tree. #36 could not be checked from the planner (no `gh` access).
- Checked and fine: owner scoping, parameterized SQL, no unsafe/unwrap/panic, no AI calls, no transaction across a network call, domain code free of axum/sqlx, frontend layer direction, one app service.
