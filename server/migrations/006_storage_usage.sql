ALTER TABLE folder_sizes RENAME TO folder_sizes_v5;
DROP INDEX folder_sizes_parent;
DROP INDEX folder_sizes_pending;

CREATE TABLE folder_sizes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  area TEXT NOT NULL DEFAULT 'files' CHECK (area IN ('files', 'trash', 'temporary', 'chunks')),
  path TEXT NOT NULL,
  parent TEXT,
  direct_size INTEGER CHECK (direct_size >= 0),
  size INTEGER CHECK (size >= 0),
  ready INTEGER NOT NULL DEFAULT 0 CHECK (ready IN (0, 1)),
  dirty INTEGER NOT NULL DEFAULT 1 CHECK (dirty IN (0, 1)),
  revision INTEGER NOT NULL DEFAULT 0,
  queued_at INTEGER NOT NULL DEFAULT 0,
  retry_after INTEGER NOT NULL DEFAULT 0,
  UNIQUE (user_id, area, path),
  CHECK (ready = 0 OR (size IS NOT NULL AND direct_size IS NOT NULL AND dirty = 0))
);
INSERT INTO folder_sizes
  (id, user_id, path, parent, direct_size, size, ready, dirty, revision, queued_at, retry_after)
  SELECT id, user_id, path, parent, direct_size, size, ready, dirty, revision, queued_at, retry_after
  FROM folder_sizes_v5;
DROP TABLE folder_sizes_v5;
CREATE INDEX folder_sizes_parent ON folder_sizes(user_id, area, parent);
CREATE INDEX folder_sizes_roots ON folder_sizes(user_id) WHERE path = '';
CREATE INDEX folder_sizes_pending ON folder_sizes(queued_at, user_id, area, path)
  WHERE dirty = 1;
CREATE TABLE user_storage_totals (
  user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  files INTEGER NOT NULL CHECK (files >= 0),
  trash INTEGER NOT NULL CHECK (trash >= 0),
  transfers INTEGER NOT NULL CHECK (transfers >= 0)
);
PRAGMA user_version = 6;
