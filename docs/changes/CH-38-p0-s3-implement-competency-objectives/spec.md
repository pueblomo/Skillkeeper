---
id: CH-38-p0-s3-implement-competency-objectives
stage: spec
status: draft
---

# Competency objectives, rubrics and confirmed mastery — spec

A **criterion** is one observable objective of a competency, for one dimension and one level. The **rubric** is all criteria of a competency. An **assessment** is one confirmed statement "I am at this level in this dimension".

## Requirements
1. Every owned competency has a rubric. Before the first edit it is empty and has version 0.
2. A user replaces the whole rubric in one save. An accepted save raises the version by exactly 1. An empty rubric is allowed.
3. A criterion has a dimension (UNDERSTANDING or APPLICATION), a level from 1 to 5, and a text of 1–300 characters after trimming, without control characters. A rubric has at most 40 criteria. Anything else is 400 `invalid_input`; an unknown dimension is 422.
4. A rubric save names the version it is based on. A stale one is 409 `conflict` and changes nothing.
5. A KNOWLEDGE competency can be assessed in Understanding, a PRACTICAL one in Application, a MIXED one in both. Another dimension is 400.
6. The level of an assessment is a whole number from 0 to 5. Outside is 400.
7. Current mastery has one value per dimension. It is `null` until that dimension is assessed. `null` and 0 look different in the API and on the page.
8. Current mastery is the level of the latest assessment of that dimension, higher or lower than before. Assessing one dimension leaves the other as it is.
9. An assessment is stored only with `confirmed: true`. `false` is 400, a missing field is 422. Neither stores anything.
10. Ticked criteria, notes and evidence are optional. Notes and evidence are texts of up to 2000 characters. Ticked criteria are given by their position in the rubric. An unknown position, a repeated one, or one of the other dimension is 400.
11. An assessment stores the rubric version and a copy of every criterion of its dimension: level, text, ticked or not.
12. Editing the rubric, or the competency's name, type or status, changes no stored assessment and no current level.
13. No route changes or deletes an assessment. A correction is a new assessment.
14. An assessment names the rubric version and the mastery revision it is based on. A stale one is 409 `conflict`. So a repeated request cannot store the same assessment twice, and of two sent at the same time exactly one is stored.
15. Starting, completing or abandoning a practice session changes no assessment and no level, whatever its result. Time passing changes nothing either.
16. Another user's competency gives the same 404 as an unknown id on every route, and nothing changes. No response shows another user's data.
17. Reads need a session (else 401). Writes also need the CSRF header (else 403).
18. Each stored assessment has exactly one `AssessmentCompleted` event, written in the same transaction.
19. On the page the user opens a competency's mastery part and sees current levels, criteria and history. From there they edit the rubric and assess.
20. Assessing has two steps: fill in, then review and confirm. Going back keeps everything typed. Nothing is sent before Confirm.
21. The level choice starts empty. Level 0 is never preselected.
22. Typed text is not lost by a refused save, by hiding the mastery part, by editing the competency next to it, or by changing the status filter.
23. The page calls the result a self-assessment. It never presents evidence as verified.
24. Everything works with a keyboard and at 375 px.

## Design

### Data — `backend/migrations/0007_mastery.sql` (STRICT)
- `rubrics`: `competency_id` PRIMARY KEY, `owner_id`, `version` (≥ 1), `updated_at`. `UNIQUE (owner_id, competency_id)`. No row means version 0.
- `rubric_criteria`: `owner_id`, `competency_id`, `position`, `dimension`, `level` (1–5), `description`. `PRIMARY KEY (competency_id, position)`. Foreign key to `rubrics(owner_id, competency_id)`, ON DELETE CASCADE.
- `assessments`: `id` PRIMARY KEY, `owner_id` → `users` ON DELETE CASCADE, `competency_id`, `revision` (≥ 1), `dimension`, `level` (0–5), `rubric_version` (≥ 0), `notes`, `evidence`, `created_at`. `UNIQUE (owner_id, id)`, `UNIQUE (competency_id, revision)`.
- `assessment_criteria`: `owner_id`, `assessment_id`, `position`, `level` (1–5), `description`, `met` (0 or 1). `PRIMARY KEY (assessment_id, position)`. Foreign key to `assessments(owner_id, id)`, ON DELETE CASCADE.
- `rubrics` and `assessments` have the composite key `(owner_id, competency_id)` → `competencies(owner_id, id)`. For `rubrics` it cascades. For `assessments` it does not, as for practice sessions, so history cannot vanish with a competency.
- CHECKs repeat all ranges and both dimension names.

The mastery **revision** is the number of assessments of a competency. There is no table for current mastery: it is read from the history, so the two can never disagree.

### API (under `/api/v1`, JSON, camelCase)

| Route | Input | Success |
| --- | --- | --- |
| `GET /competencies/{id}/rubric` | – | 200 `{version, criteria: [{dimension, level, description}]}` |
| `PUT /competencies/{id}/rubric` | `version`, `criteria` | 204 |
| `GET /competencies/{id}/assessments` | – | 200 `{revision, understandingLevel, applicationLevel, assessments: […]}` |
| `POST /competencies/{id}/assessments` | `dimension`, `level`, `rubricVersion`, `revision`, `confirmed`; optional `metCriteria` (`[]`), `notes`, `evidence` (`""`) | 201 `{id}` |

- One entry of `assessments`: `{id, revision, dimension, level, rubricVersion, notes, evidence, createdAt, criteria: [{level, description, met}]}`. `met` is a boolean. Newest first, by `revision`.
- Criteria keep the order they were saved in. `metCriteria` holds zero-based positions in the `criteria` of `GET …/rubric`.
- `understandingLevel` and `applicationLevel` are always present, `null` when unassessed. They show the stored value also when the competency's type no longer fits.
- Checks run in this order, first failure wins.
  - PUT: criteria (400), competency owned (404), version (409).
  - POST: level, `confirmed`, texts (400); competency owned (404); rubric version and revision (409); dimension fits type, then `metCriteria` (400).

### Backend
- Rubrics belong to `curriculum`, assessments to a new module `mastery`, as in `domain-model.md`. The rubric is a submodule like `practice/session`.
- `curriculum` exposes one query, `rubric(connection, owner_id, competency_id)`. It returns type, version and criteria, or `None` when the user has no such competency. `mastery` uses it for the 404 and, inside its own transaction, for the snapshot.
- Both writes run in one `BEGIN IMMEDIATE` transaction: read, check, write, commit.
- Pure rules sit in `curriculum/domain.rs` and `mastery/domain.rs`.
- Both new routers set `DefaultBodyLimit` to 64 KiB, like the existing ones: 40 criteria or two long texts exceed the 4 KiB used for sign-in.
- No new crate. Criteria are rows, not JSON: neither `serde_json` nor the `json` feature of sqlx is a production dependency today.

### UI
- New `MasteryPanel` in `features/mastery`, one per competency, below the Edit button. It starts closed and loads its data on first opening, so the start page sends no extra requests.
- `App.tsx` passes it into `CurriculumPanel` through a new optional prop `detail`. So the two features do not import each other.
- It uses `usePanel`, `Alert`, `sentence` and `Parts`. `Parts` moves from the practice feature to `shared/ui/form.tsx`.
- A type that no longer fits hides no data: a dimension is shown if the type allows it, or if it has a level or criteria.

## Concerns
- **Dependency #7 is merged, but only for practice sessions.** It links files to a session, not to an assessment. The accepted decision stays: evidence of an assessment is a text, a description or a link. It is shown as plain text, never as a clickable link, so no unsafe URL can run. Files can be added later without changing stored rows: `0006_attachments.sql` asks each module for its own link table.
- **The docs say types "may omit" a dimension.** This spec reads it as: the type decides which dimension can be assessed. Accepted in the plan.
- **Rubric accepts both dimensions for every type.** Otherwise, after MIXED → KNOWLEDGE, the next rubric save would have to drop the Application criteria. The page offers only what fits, plus what is already there.
- **Generic level names live in the page, not in the snapshot.** Changing "Practitioner" later would relabel old records. The number and the criteria stay. This is noted in a code comment.
- **Old rubric versions are not kept as such.** Only those used by an assessment survive, as its copy. That covers "store rubric version/snapshot".
- **Event without a consumer.** The domain model lists `AssessmentCompleted`, and CH-40 writes its event the same way. `MasteryLevelChanged` is not written: it can be derived from the history.
- **Route differs from the architecture table.** That lists `POST /assessments`. The nested route matches prerequisites and gives the 404 for free. The plan updates the row.
- **No pagination.** The history is returned whole, as sessions and lists are today, but only for one opened competency. Marked with a `shortcut:` comment.
- **Shared code.** `LOCK` moves to `database.rs`, `Parts` and the level names to `shared/`. All three move unchanged; existing tests must pass without edits.
- **Risk paths.** A new migration needs owner review. 0001–0006 stay untouched.
- Checked, no strain: owner scoping, parameterized SQL, no logged input, no network call in a transaction, no unsafe/unwrap, layer direction, gate configs, AI (none involved).
