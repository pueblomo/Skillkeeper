CREATE TABLE exercises (
  id TEXT PRIMARY KEY NOT NULL,
  owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  instructions TEXT NOT NULL,
  mode TEXT NOT NULL CHECK (mode IN ('LEARN', 'PRACTICE', 'REVIEW', 'APPLY')),
  duration_minutes INTEGER NOT NULL CHECK (duration_minutes BETWEEN 1 AND 1440),
  difficulty TEXT NOT NULL CHECK (difficulty IN ('EASY', 'MEDIUM', 'HARD')),
  materials TEXT NOT NULL,
  success_criteria TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('ACTIVE', 'ARCHIVED')),
  revision INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL,           -- unix seconds
  updated_at INTEGER NOT NULL,
  UNIQUE (owner_id, id)
) STRICT;
-- The composite keys make a link between two users' items impossible.
CREATE TABLE exercise_competencies (
  owner_id TEXT NOT NULL,
  exercise_id TEXT NOT NULL,
  competency_id TEXT NOT NULL,
  PRIMARY KEY (exercise_id, competency_id),
  FOREIGN KEY (owner_id, exercise_id) REFERENCES exercises(owner_id, id) ON DELETE CASCADE,
  FOREIGN KEY (owner_id, competency_id) REFERENCES competencies(owner_id, id) ON DELETE CASCADE
) STRICT;
CREATE INDEX exercise_competencies_owner ON exercise_competencies(owner_id);
-- One unchanged copy per saved revision, so later sessions can point at what was practised.
CREATE TABLE exercise_revisions (
  owner_id TEXT NOT NULL,
  exercise_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  snapshot TEXT NOT NULL CHECK (json_valid(snapshot)),
  created_at INTEGER NOT NULL,
  PRIMARY KEY (exercise_id, revision),
  FOREIGN KEY (owner_id, exercise_id) REFERENCES exercises(owner_id, id) ON DELETE CASCADE
) STRICT;
