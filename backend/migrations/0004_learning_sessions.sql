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
