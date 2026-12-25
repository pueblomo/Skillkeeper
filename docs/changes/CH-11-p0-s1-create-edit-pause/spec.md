---
id: CH-11-p0-s1-create-edit-pause
stage: spec
status: draft
---

# Skills and competencies — spec

## Requirements
1. A signed-in user creates any number of skills (name, description, target description, priority LOW/NORMAL/HIGH, status ACTIVE/PAUSED/ARCHIVED).
2. A signed-in user creates any number of competencies (name, description, type KNOWLEDGE/PRACTICAL/MIXED, status). A competency needs no skill.
3. Both can be updated, paused, archived and reactivated. There is no delete.
4. A competency can be a member of several skills. It stays one row with one id.
5. A second identical membership is rejected with 409 `duplicate`. The first one stays.
6. A membership can be removed. The skill and the competency stay.
7. `GET /skills` and `GET /competencies` return only ACTIVE items by default. `?status=PAUSED`, `ARCHIVED` or `ALL` select others. Any other query is 400.
8. Pausing or archiving changes only that item. Its memberships and fields are kept.
9. Every read and write is scoped to the session's user. Another user's skill or competency id (path or body) gives 404, the same as an unknown id, and changes nothing.
10. Writes need the session cookie (else 401) and the CSRF header (else 403).
11. Name is trimmed, 1–120 characters, no control characters. Description and target description are at most 2000 characters. Violations are 400 `invalid_input`.
12. A missing required field or an unknown status, type or priority is rejected (422) and writes nothing.
13. An update carries the `revision` it was based on. A stale one gives 409 `conflict` and writes nothing.
14. The UI, shown when signed in, lists, creates and edits skills and competencies, links and unlinks them, and switches between Active, Paused and Archived.
15. The UI has loading, empty and error states. A failed save keeps what the user typed.
16. The UI works with a keyboard and at 375 px width, in light and dark theme.

## Design

### Data — `backend/migrations/0002_curriculum.sql` (all tables STRICT)
- `skills`: `id` TEXT PK, `owner_id` → `users(id)` ON DELETE CASCADE, `name`, `description`, `target_description`, `priority` and `status` (TEXT with CHECK), `revision` INTEGER default 1, `created_at`, `updated_at` (unix seconds); `UNIQUE(owner_id, id)`.
- `competencies`: same, without `priority` and `target_description`, plus `type` TEXT with CHECK.
- `skill_memberships`: `owner_id`, `skill_id`, `competency_id`, `created_at`; `PRIMARY KEY(skill_id, competency_id)`; composite foreign keys `(owner_id, skill_id)` → `skills(owner_id, id)` and `(owner_id, competency_id)` → `competencies(owner_id, id)`, both ON DELETE CASCADE; index on `owner_id`.

The composite keys make a cross-user link impossible in the database itself.

### API (under `/api/v1`, JSON, camelCase)

| Route | Body | Success |
| --- | --- | --- |
| `GET /skills[?status=]` | – | 200 array: `id, name, description, targetDescription, priority, status, revision, createdAt, updatedAt, competencyIds` |
| `POST /skills` | `name`; optional `description`, `targetDescription`, `priority` (NORMAL) | 201 `{id}`, status ACTIVE |
| `PUT /skills/{id}` | all of `name, description, targetDescription, priority, status, revision` | 204 |
| `GET /competencies[?status=]` | – | 200 array: `id, name, description, type, status, revision, createdAt, updatedAt` |
| `POST /competencies` | `name`, `type`; optional `description` | 201 `{id}`, status ACTIVE |
| `PUT /competencies/{id}` | all of `name, description, type, status, revision` | 204 |
| `POST /skills/{id}/competencies` | `competencyId` | 204 |
| `DELETE /skills/{id}/competencies/{competencyId}` | – | 204, or 404 |

- Skills are ordered HIGH, NORMAL, LOW, then by name. Competencies by name.
- Errors use the existing `{"error": code}` shape: `invalid_input` 400, `not_found` 404, `duplicate` and `conflict` 409. Malformed JSON keeps axum's own 4xx, as in identity.
- Body limit for these routes: 64 KiB (2×2000 characters can exceed the identity limit of 4 KiB).

### Backend structure
- New module `curriculum` (`curriculum.rs` + `curriculum/{api,domain,repository}.rs`), per the architecture layout.
- `identity::router` takes the owner-scoped router and merges it into `protected`, so session, CSRF and `no-store` apply unchanged. Handlers read `Extension<Owner>`.
- `ApiError`, `internal`, `now`, `random_hex` move from `identity/api.rs` to a shared `web.rs`.

### UI
- `AuthPanel` gets an optional `children(account)` render prop, drawn below its card while signed in. `App` passes `CurriculumPanel`.
- `shared/api/http.ts` takes `ApiFailure`, the fetch wrapper and body parsing from `auth.ts`. `shared/api/curriculum.ts` is new and validates responses as `unknown`.
- `features/curriculum/CurriculumPanel.tsx` reuses the `status-card`, `field`, `form-error`, `status-detail` classes and the colour tokens in `styles.css`.

## Concerns
- **Pagination:** the architecture asks for it on collections. These lists are typed by hand by one user. Left out; see the plan's open question.
- **Domain events:** the domain model names `SkillCreated` and `CompetencyLinked`. No consumer exists, so no outbox yet.
- **API contract:** there is no OpenAPI file yet. Parity rests on the backend tests, the frontend response guards and the browser test.
- **Competency `origin`:** only manual creation exists. A later migration can add it with default `MANUAL`.
- **History:** "preserve history" means rows are never deleted by pause or archive. No change log is kept. Removing a membership is permanent but holds no user text.
- **Risk paths:** the change edits `identity` (auth), adds a migration and touches `shared/api/auth.ts`. All need owner review.
- Checked, no strain: owner scoping, parameterized SQL, no secrets or logging of input, single-statement writes (no long transaction), no new dependency, no unsafe/unwrap, frontend layer direction, module boundaries.
