CREATE TABLE skills (
  id TEXT PRIMARY KEY NOT NULL,
  owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  description TEXT NOT NULL,
  target_description TEXT NOT NULL,
  priority TEXT NOT NULL CHECK (priority IN ('LOW', 'NORMAL', 'HIGH')),
  status TEXT NOT NULL CHECK (status IN ('ACTIVE', 'PAUSED', 'ARCHIVED')),
  revision INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL,           -- unix seconds
  updated_at INTEGER NOT NULL,
  UNIQUE (owner_id, id)
) STRICT;
CREATE TABLE competencies (
  id TEXT PRIMARY KEY NOT NULL,
  owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  description TEXT NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('KNOWLEDGE', 'PRACTICAL', 'MIXED')),
  status TEXT NOT NULL CHECK (status IN ('ACTIVE', 'PAUSED', 'ARCHIVED')),
  revision INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  UNIQUE (owner_id, id)
) STRICT;
-- The composite keys make a membership between two users' items impossible.
CREATE TABLE skill_memberships (
  owner_id TEXT NOT NULL,
  skill_id TEXT NOT NULL,
  competency_id TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (skill_id, competency_id),
  FOREIGN KEY (owner_id, skill_id) REFERENCES skills(owner_id, id) ON DELETE CASCADE,
  FOREIGN KEY (owner_id, competency_id) REFERENCES competencies(owner_id, id) ON DELETE CASCADE
) STRICT;
CREATE INDEX skill_memberships_owner ON skill_memberships(owner_id);
