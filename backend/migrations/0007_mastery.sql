-- The criteria of a competency. No row means version 0 without criteria. The composite keys make
-- rows that mix two users impossible.
CREATE TABLE rubrics (
  competency_id TEXT PRIMARY KEY NOT NULL,
  owner_id TEXT NOT NULL,
  version INTEGER NOT NULL CHECK (version >= 1),
  updated_at INTEGER NOT NULL,           -- unix seconds
  UNIQUE (owner_id, competency_id),
  FOREIGN KEY (owner_id, competency_id) REFERENCES competencies(owner_id, id) ON DELETE CASCADE
) STRICT;
CREATE TABLE rubric_criteria (
  owner_id TEXT NOT NULL,
  competency_id TEXT NOT NULL,
  position INTEGER NOT NULL CHECK (position >= 0),
  dimension TEXT NOT NULL CHECK (dimension IN ('UNDERSTANDING', 'APPLICATION')),
  level INTEGER NOT NULL CHECK (level BETWEEN 1 AND 5),
  description TEXT NOT NULL,
  PRIMARY KEY (competency_id, position),
  FOREIGN KEY (owner_id, competency_id) REFERENCES rubrics(owner_id, competency_id)
    ON DELETE CASCADE
) STRICT;
-- Only ever added to. The current level of a dimension is its row with the highest revision.
-- No cascade from the competency: history cannot vanish with it.
CREATE TABLE assessments (
  id TEXT PRIMARY KEY NOT NULL,
  owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  competency_id TEXT NOT NULL,
  revision INTEGER NOT NULL CHECK (revision >= 1),
  dimension TEXT NOT NULL CHECK (dimension IN ('UNDERSTANDING', 'APPLICATION')),
  level INTEGER NOT NULL CHECK (level BETWEEN 0 AND 5),
  rubric_version INTEGER NOT NULL CHECK (rubric_version >= 0),
  notes TEXT NOT NULL,
  evidence TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  UNIQUE (owner_id, id),
  UNIQUE (competency_id, revision),
  FOREIGN KEY (owner_id, competency_id) REFERENCES competencies(owner_id, id)
) STRICT;
-- A copy of the criteria of the assessed dimension, so a later rubric cannot change it.
CREATE TABLE assessment_criteria (
  owner_id TEXT NOT NULL,
  assessment_id TEXT NOT NULL,
  position INTEGER NOT NULL CHECK (position >= 0),
  level INTEGER NOT NULL CHECK (level BETWEEN 1 AND 5),
  description TEXT NOT NULL,
  met INTEGER NOT NULL CHECK (met IN (0, 1)),
  PRIMARY KEY (assessment_id, position),
  FOREIGN KEY (owner_id, assessment_id) REFERENCES assessments(owner_id, id) ON DELETE CASCADE
) STRICT;
