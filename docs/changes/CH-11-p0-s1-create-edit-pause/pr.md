CH-11-p0-s1-create-edit-pause: Skills and competencies

Add a `curriculum` backend module (one migration, eight routes behind the existing session and CSRF check) and a `CurriculumPanel` shown when signed in. API, schema and limits are in `spec.md`. No new dependency.

Plan: [docs/changes/CH-11-p0-s1-create-edit-pause/plan.md](docs/changes/CH-11-p0-s1-create-edit-pause/plan.md)

Needs owner review: it changes `identity` (router wiring, shared error code moved to `web.rs`), adds a migration and touches `shared/api/auth.ts`. Back up `/data` before upgrading: the old binary rejects a database with migration 0002.

## Open findings

none

## Decisions made without the human

- Linking uses one `INSERT … SELECT` of the owner's two items, so another user's existing pair answers 404, not 409. The composite foreign keys stay as a backstop.
- `identity::router` takes a finished `Router` for the other module's routes.
- A failed Remove shows its message in the same place as a failed Link for that skill.

## Follow-ups

none
