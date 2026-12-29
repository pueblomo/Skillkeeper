CREATE TABLE knowledge_items (
  id TEXT PRIMARY KEY NOT NULL,
  owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('LINK', 'BOOK', 'NOTE', 'QUESTION')),
  title TEXT NOT NULL,
  source TEXT NOT NULL,
  body TEXT NOT NULL,
  status TEXT NOT NULL
    CHECK (status IN ('INBOX', 'SAVED', 'IN_PROGRESS', 'COMPLETED', 'ARCHIVED')),
  revision INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL,           -- unix seconds
  updated_at INTEGER NOT NULL,
  UNIQUE (owner_id, id)
) STRICT;
-- The composite keys make a link between two users' items impossible.
CREATE TABLE knowledge_item_tags (
  owner_id TEXT NOT NULL,
  item_id TEXT NOT NULL,
  tag TEXT NOT NULL,
  PRIMARY KEY (item_id, tag),
  FOREIGN KEY (owner_id, item_id) REFERENCES knowledge_items(owner_id, id) ON DELETE CASCADE
) STRICT;
CREATE INDEX knowledge_item_tags_owner ON knowledge_item_tags(owner_id);
CREATE TABLE knowledge_item_competencies (
  owner_id TEXT NOT NULL,
  item_id TEXT NOT NULL,
  competency_id TEXT NOT NULL,
  PRIMARY KEY (item_id, competency_id),
  FOREIGN KEY (owner_id, item_id) REFERENCES knowledge_items(owner_id, id) ON DELETE CASCADE,
  FOREIGN KEY (owner_id, competency_id) REFERENCES competencies(owner_id, id)
) STRICT;
CREATE INDEX knowledge_item_competencies_owner ON knowledge_item_competencies(owner_id);
-- No ON DELETE action on the attachment, as 0006 asks.
CREATE TABLE knowledge_item_files (
  owner_id TEXT NOT NULL,
  item_id TEXT NOT NULL,
  attachment_id TEXT NOT NULL,
  PRIMARY KEY (item_id, attachment_id),
  FOREIGN KEY (owner_id, item_id) REFERENCES knowledge_items(owner_id, id),
  FOREIGN KEY (owner_id, attachment_id) REFERENCES attachments(owner_id, id)
) STRICT;
CREATE INDEX knowledge_item_files_attachment ON knowledge_item_files(owner_id, attachment_id);
