CH-12-p0-s1-implement-first-run: First-run identity, authentication and owner authorization

## Summary
Add SQLite (SQLx, one migration) and an `identity` module: token-protected first-run setup, Argon2id passwords, server-side cookie sessions, CSRF token, rate limit and a session middleware that provides the owner. A small auth panel in the React shell covers setup, sign-in and sign-out. API, schema and limits are in `spec.md`.

Plan: [docs/changes/CH-12-p0-s1-implement-first-run/plan.md](plan.md)

## Requirements
| # | Code | Test |
| - | ---- | ---- |
| 1 | `database.rs`, migration 0001 | `identity.rs` database_*; `process.rs` real_process_* |
| 2 | `main.rs`, `api.rs` setup | setup_is_refused_*; `process.rs` unset_or_empty_*, short_setup_token_* |
| 3 | `repository.rs` create_first_user | setup_creates_the_first_user_once, concurrent_setups_* |
| 4 | `domain.rs`, body limit in `api.rs` | setup_rejects_*, setup_accepts_*, usernames_are_*, oversized_* |
| 5 | `api.rs` | only_hashes_are_stored_*; `process.rs` environment_configures_* |
| 6 | `api.rs` cookie, start_session | session_cookie_attributes_*, sessions_expire_* |
| 7 | `api.rs` logout | logout_deletes_* |
| 8 | `api.rs` authenticate | protected_routes_* |
| 9 | `api.rs` authenticate | unsafe_requests_*, cross_origin_*, oversized_and_non_json_* |
| 10 | `domain.rs` RateWindow, `api.rs` hashing | setup_and_login_share_*, the_window_resets_*; `api.rs` hashing_runs_one_at_a_time |
| 11 | `api.rs` login | unknown_user_and_wrong_password_* |
| 12 | `repository.rs` list/delete by user_id | users_see_and_revoke_*, expired_sessions_* |
| 13 | `AuthPanel.tsx`, `shared/api/auth.ts` | `AuthPanel.test.tsx`, `AuthPanel.focus.test.tsx`, `App.test.tsx` |
| 14 | `api.rs` router layer, `lib.rs` `/api/v1/` route | every request in `identity.rs` asserts `no-store`; unknown_api_paths_* |

## Open findings
- Major, fixed (review 1): unknown `/api/v1` paths answered without `Cache-Control: no-store`. The API router now has its own 404 fallback.
- Major, fixed (review 2): `/api/v1/` (trailing slash) answered without `no-store`. It now has its own 404 route.
- Minor, fixed (review 1): no test proved that password hashing runs one at a time. Added one.
- Minor, fixed (design review 1): keyboard focus was lost when sign-in, account creation or sign-out failed. The button now gets it back.
- Medium, declined (automated commit security review): the global rate limit lets anyone who reaches the port block sign-in for up to a minute. Spec requirement 10 asks for a per-process limit, and behind Docker or a proxy all clients share one IP. Noted in README and ADR-014.
- Not run locally: `npm run test:e2e` (Playwright's Chromium is not installed). The setup, reload, sign-out, wrong-password and sign-in flow was walked by script in headless Chrome against the release build.
- Not run locally: Rust coverage, dependency audits, image build and smoke test (CI only).
- CI failure, fixed, **needs owner approval**: Gitleaks flagged the made-up test token `exactly-16-chars` (`backend/tests/process.rs:205`, commit 609f0b3). History cannot be rewritten, so `.gitleaks.toml` allows that one value in that one file for `generic-api-key`. Gitleaks 8.24.3 finds no leaks with it, and still flags another value in that file and the same value elsewhere.
- Major, declined (review 1 of round 2, finding 1), **open, blocks the merge, needs owner approval**: the fix means editing the tester's locked tests, which only the owner can approve, and no approval is recorded. CodeQL (rust) on PR 46 has 10 blocking findings, all on lines of the locked tests (commit 609f0b3). No production line is reported. The builder may not edit those tests, and the gate and scan scope stay unchanged.
  - `rust/hard-coded-cryptographic-value` (9.8): `backend/tests/identity.rs` 21, 291, 363, 637, 664.
  - `rust/cleartext-logging` (7.5): `backend/tests/identity.rs` 130, 133.
  - `rust/log-injection` (error): `backend/tests/process.rs` 196, 218, 233.
  - To approve, comment: `amend tests: fix the 10 CodeQL findings in identity.rs and process.rs without weakening any assertion: generate test passwords at run time, and leave URI and response text out of assert messages`.

## Decisions made without the human
- An unknown user's submitted password is hashed, instead of verifying against a stored dummy hash. Same Argon2 work.
- Expired sessions of all users are deleted whenever a session is created.
- "Ignoring case" for usernames is SQLite `NOCASE`, which folds ASCII only. Only one account can be created, so no duplicate can arise through the API.

## Follow-ups
- Before adding a second account, compare usernames with Unicode case folding, not SQLite `NOCASE`.
- Add password change and reset.
- "Refresh status" loses keyboard focus while its request runs (predates this change); give it focus back.
