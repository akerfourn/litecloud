CREATE TABLE public_shares (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  entry_id INTEGER NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
  token_hash TEXT NOT NULL UNIQUE,
  token_secret TEXT NOT NULL,
  password_hash TEXT,
  starts_at INTEGER CHECK (starts_at IS NULL OR starts_at BETWEEN 0 AND 253402300799),
  expires_at INTEGER CHECK (expires_at IS NULL OR expires_at BETWEEN 0 AND 253402300799),
  created_at INTEGER NOT NULL,
  revision INTEGER NOT NULL DEFAULT 1,
  suspended INTEGER NOT NULL DEFAULT 0 CHECK (suspended IN (0, 1)),
  failed_attempts INTEGER NOT NULL DEFAULT 0,
  blocked_until INTEGER NOT NULL DEFAULT 0,
  CHECK (starts_at IS NULL OR expires_at IS NULL OR starts_at < expires_at)
);
CREATE INDEX public_shares_user ON public_shares(user_id);
CREATE INDEX public_shares_entry ON public_shares(entry_id);
CREATE TABLE share_grants (
  token_hash TEXT PRIMARY KEY,
  share_id INTEGER NOT NULL REFERENCES public_shares(id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX share_grants_share ON share_grants(share_id, created_at);
CREATE INDEX share_grants_expiry ON share_grants(expires_at);
PRAGMA user_version = 8;
