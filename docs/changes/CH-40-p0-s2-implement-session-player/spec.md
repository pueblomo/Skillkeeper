---
id: CH-40-p0-s2-implement-session-player
stage: spec
status: draft
---

# Session player — spec

"Session" here means a practice session. The existing `sessions` table and `/auth/sessions` are sign-ins and do not change.

## Requirements
1. A signed-in user starts a session from one of their active exercises, or as free practice with a mode (default PRACTICE) and any number of competencies (default none).
2. A session is STARTED, COMPLETED or ABANDONED. Only STARTED can change, and only to one of the other two.
3. A user has at most one STARTED session. Starting another gives 409 `conflict` and writes nothing. Two users can each have one.
4. A session from an exercise takes its mode, competencies and current revision. Later edits or archiving of the exercise change nothing in the session.
5. A session started from an archived, unknown or another user's exercise gives 404 and writes nothing. So does free practice with an unknown or another user's competency.
6. `exerciseId` together with `mode` or `competencyIds` is 400 `invalid_input`. So is the same competency twice. An unknown mode is 422.
7. Completing needs only `durationMinutes`, a whole number from 1 to 1440. Other whole numbers are 400. A fraction, text or missing value is 422.
8. Outcome is optional: STRUGGLED, MOSTLY_WORKED or CONFIDENT. Another value is 422. Reflection is optional, at most 2000 characters, else 400.
9. The typed duration may differ from the time since the start. This is how a practice done without the timer is logged.
10. Completing again with the same values gives 204 and changes nothing. With other values it gives 409 and changes nothing.
11. Abandoning again gives 204 and changes nothing. Completing an abandoned session, or abandoning a completed one, gives 409.
12. A completed session has exactly one `LearningSessionCompleted` event, written in the same transaction. Starting and abandoning write none.
13. `GET /sessions` returns all of the user's sessions, newest first, with result and exercise context. It survives a server restart, and so does a running session.
14. Every read and write is scoped to the signed-in user. Another user's session id gives 404 like an unknown one, whatever its state.
15. Writes need the session cookie (else 401) and the CSRF header (else 403). Reads need the cookie.
16. The UI shows the running session with its exercise text and a timer. The timer counts from the stored start time, also after a reload.
17. The UI fills in the duration from the timer. The user can change it.
18. The UI never loses typed feedback when a save fails or the session ended elsewhere.
19. The UI shows the history with title, date, duration and result. Opening an entry shows the reflection and the exercise as it was.
20. The UI has loading, empty, load error and write error states. It works by keyboard, at 375 px width, in light and dark theme.

## Design

### Data — `backend/migrations/0004_learning_sessions.sql`
Tried in SQLite: keys, checks and the one-running index behave as described.
```sql
-- Lets a session point at a revision and its owner in one key.
CREATE UNIQUE INDEX exercise_revisions_owner ON exercise_revisions(owner_id, exercise_id, revision);
-- Practice sessions. The table `sessions` holds sign-ins.
CREATE TABLE learning_sessions (
  id TEXT PRIMARY KEY NOT NULL,
  owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  exercise_id TEXT,                      -- NULL for free practice
  exercise_revision INTEGER,
  mode TEXT NOT NULL CHECK (mode IN ('LEARN', 'PRACTICE', 'REVIEW', 'APPLY')),
  status TEXT NOT NULL CHECK (status IN ('STARTED', 'COMPLETED', 'ABANDONED')),
  started_at INTEGER NOT NULL,           -- unix seconds
  ended_at INTEGER,
  duration_minutes INTEGER CHECK (duration_minutes BETWEEN 1 AND 1440),
  outcome TEXT CHECK (outcome IN ('STRUGGLED', 'MOSTLY_WORKED', 'CONFIDENT')),
  reflection TEXT NOT NULL DEFAULT '',
  UNIQUE (owner_id, id),
  CHECK ((exercise_id IS NULL) = (exercise_revision IS NULL)),
  CHECK ((status = 'STARTED') = (ended_at IS NULL)),
  CHECK ((status = 'COMPLETED') = (duration_minutes IS NOT NULL)),
  CHECK (status = 'COMPLETED' OR (outcome IS NULL AND reflection = '')),
  FOREIGN KEY (owner_id, exercise_id, exercise_revision)
    REFERENCES exercise_revisions(owner_id, exercise_id, revision)
) STRICT;
CREATE UNIQUE INDEX learning_sessions_running ON learning_sessions(owner_id) WHERE status = 'STARTED';
CREATE TABLE learning_session_competencies (
  owner_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  competency_id TEXT NOT NULL,
  PRIMARY KEY (session_id, competency_id),
  FOREIGN KEY (owner_id, session_id) REFERENCES learning_sessions(owner_id, id) ON DELETE CASCADE,
  FOREIGN KEY (owner_id, competency_id) REFERENCES competencies(owner_id, id)
) STRICT;
CREATE INDEX learning_session_competencies_owner ON learning_session_competencies(owner_id);
-- Written with the change it reports. Consumers come later; the id gives the order.
CREATE TABLE outbox_events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  type TEXT NOT NULL,
  subject_id TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  UNIQUE (type, subject_id)
) STRICT;
```
There is no cascade from exercises or competencies: practice history must not vanish with them.

### API (under `/api/v1`, JSON, camelCase)

| Route | Body | Success |
| --- | --- | --- |
| `GET /sessions` | – | 200 array, newest first |
| `POST /sessions` | `{exerciseId}`, or optional `mode` and `competencyIds` | 201 `{id}` |
| `POST /sessions/{id}/complete` | `durationMinutes`; optional `outcome` (or null), `reflection` | 204 |
| `POST /sessions/{id}/abandon` | none | 204 |

One session in the list:
- `id, status, mode, startedAt, endedAt|null, durationMinutes|null, outcome|null, reflection, competencyIds`
- `elapsedSeconds`: seconds from start to end, or to now while running, never negative. The server computes it, so a wrong device clock cannot distort the timer.
- `exerciseId|null, title|null, instructions, materials, successCriteria, plannedMinutes|null, difficulty|null`: read from the stored revision. Free practice has null or empty text.

Errors keep the `{"error": code}` shape. The body limit is 64 KiB, as for exercises. The query string is ignored: the shared frontend helper sends `?status=ALL`, which is what the route returns.

### Backend structure
- The `practice` module owns sessions in the domain model, so they live in a submodule `practice/session`.
- Reused: `Mode`, `valid_duration`, `distinct`, `Update`, `write_error`, `text::valid_text` and the `web` helpers.
- The CH-41 table `exercise_revisions` is the snapshot. Nothing is copied.

### UI
- New card "Practice session" between Competencies and Exercises.
- It gives `ExercisePanel` a start function through a `children` render prop, the pattern `AuthPanel` and `CurriculumPanel` use.
- Each active exercise gets a "Start" button.
- Loading, writing, errors and focus come from `usePanel`.

## Concerns
- **Events have no consumer yet.** The ticket asks for no duplicate events and the domain model asks for an outbox in the same transaction. So the row is written now. Delivery tracking comes with the first consumer.
- **Pagination:** the architecture asks for it. Skills, competencies and exercises left it out. History grows faster, so the query gets a `shortcut:` comment naming the limit.
- **Exercise edited just before Start:** the session takes the newest saved revision, not the one on screen. The running card shows what was taken.
- **Competency names are current, not historic.** The snapshot covers the exercise. A renamed competency shows its new name in old sessions.
- **Abandon cannot be undone.** The session stays in the history. The button is hidden while the finish form is open, so it cannot discard typed text.
- **A session left open for more than a day** exceeds the maximum duration. The field is then left empty for the user to fill, not cut to a wrong value.
- **Session wording:** the 401 message says "Your session ended", meaning the sign-in. The new card uses "You are signed out" to avoid confusion.
- **Domain model wording:** it lists reflection questions and difficulties. The ticket asks for an optional reflection, so there is one text.
- **Risk path:** a new migration needs owner review. An old binary refuses a database that has it.
- **API contract:** still no OpenAPI file. Parity rests on backend tests, response guards and the browser test.
- Checked, no strain: owner scoping, parameterized SQL, short transactions without network calls, no logging of input, no new dependency, no unsafe/unwrap, module and layer direction, no mastery change from a session.
