CREATE TABLE folder_sizes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  path TEXT NOT NULL,
  parent TEXT,
  direct_size INTEGER CHECK (direct_size >= 0),
  size INTEGER CHECK (size >= 0),
  ready INTEGER NOT NULL DEFAULT 0 CHECK (ready IN (0, 1)),
  dirty INTEGER NOT NULL DEFAULT 1 CHECK (dirty IN (0, 1)),
  revision INTEGER NOT NULL DEFAULT 0,
  queued_at INTEGER NOT NULL DEFAULT 0,
  retry_after INTEGER NOT NULL DEFAULT 0,
  UNIQUE (user_id, path),
  CHECK (ready = 0 OR (size IS NOT NULL AND direct_size IS NOT NULL AND dirty = 0))
);
CREATE INDEX folder_sizes_parent ON folder_sizes(user_id, parent);
CREATE INDEX folder_sizes_pending ON folder_sizes(queued_at, user_id, path)
  WHERE dirty = 1;
PRAGMA user_version = 4;
