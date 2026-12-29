-- Delivery state of each outbox event per consumer. The key is also the consumption key.
CREATE TABLE event_deliveries (
  consumer TEXT NOT NULL,
  event_id INTEGER NOT NULL REFERENCES outbox_events(id) ON DELETE CASCADE,
  attempts INTEGER NOT NULL DEFAULT 0,
  next_attempt_at INTEGER NOT NULL,      -- unix seconds
  done_at INTEGER,                       -- set: consumed
  last_error TEXT,
  PRIMARY KEY (consumer, event_id)
) STRICT;
CREATE INDEX event_deliveries_open ON event_deliveries(consumer, event_id) WHERE done_at IS NULL;
