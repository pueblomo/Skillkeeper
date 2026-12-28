-- One row per stored file. The bytes are in `attachments/<id>` in the data directory.
-- A module that uses attachments adds its own link table with the key (owner_id, attachment_id)
-- and no ON DELETE action: an attachment then cannot be deleted while anything refers to it.
CREATE TABLE attachments (
  id TEXT PRIMARY KEY NOT NULL,
  owner_id TEXT NOT NULL REFERENCES users(id),  -- no cascade: the files would stay behind
  name TEXT NOT NULL,
  media_type TEXT NOT NULL,
  byte_size INTEGER NOT NULL CHECK (byte_size > 0),
  sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
  created_at INTEGER NOT NULL,           -- unix seconds
  UNIQUE (owner_id, id)
) STRICT;
CREATE TABLE learning_session_evidence (
  owner_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  attachment_id TEXT NOT NULL,
  PRIMARY KEY (session_id, attachment_id),
  FOREIGN KEY (owner_id, session_id) REFERENCES learning_sessions(owner_id, id),
  FOREIGN KEY (owner_id, attachment_id) REFERENCES attachments(owner_id, id)
) STRICT;
CREATE INDEX learning_session_evidence_attachment
  ON learning_session_evidence(owner_id, attachment_id);
