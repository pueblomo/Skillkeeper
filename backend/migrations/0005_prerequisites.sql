-- competency_id builds on prerequisite_id. The composite keys make an edge between two users' items
-- impossible.
CREATE TABLE competency_prerequisites (
  owner_id TEXT NOT NULL,
  competency_id TEXT NOT NULL,
  prerequisite_id TEXT NOT NULL,
  required_dimension TEXT CHECK (required_dimension IN ('UNDERSTANDING', 'APPLICATION')),
  recommended_level INTEGER CHECK (recommended_level BETWEEN 1 AND 5),
  created_at INTEGER NOT NULL,           -- unix seconds
  PRIMARY KEY (competency_id, prerequisite_id),
  CHECK (competency_id <> prerequisite_id),
  CHECK (recommended_level IS NULL OR required_dimension IS NOT NULL),
  FOREIGN KEY (owner_id, competency_id) REFERENCES competencies(owner_id, id) ON DELETE CASCADE,
  FOREIGN KEY (owner_id, prerequisite_id) REFERENCES competencies(owner_id, id) ON DELETE CASCADE
) STRICT;
CREATE INDEX competency_prerequisites_owner ON competency_prerequisites(owner_id);
-- One revision for all of a user's edges. No row means revision 0.
CREATE TABLE curriculum_graphs (
  owner_id TEXT PRIMARY KEY NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  revision INTEGER NOT NULL
) STRICT;
