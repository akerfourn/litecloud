CREATE TABLE account_links (
  id TEXT PRIMARY KEY,
  token_hash TEXT NOT NULL UNIQUE,
  purpose TEXT NOT NULL CHECK (purpose IN ('invite', 'password_reset')),
  username TEXT NOT NULL,
  quota INTEGER CHECK (quota > 0),
  user_id TEXT REFERENCES users(id) ON DELETE CASCADE,
  issuer_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  CHECK ((purpose = 'invite' AND user_id IS NULL AND quota IS NOT NULL)
    OR (purpose = 'password_reset' AND user_id IS NOT NULL AND quota IS NULL))
);
CREATE INDEX account_links_expiry ON account_links(expires_at);
CREATE INDEX account_links_user ON account_links(user_id);
CREATE INDEX account_links_issuer ON account_links(issuer_id);
CREATE UNIQUE INDEX account_links_invitation ON account_links(username) WHERE purpose = 'invite';
CREATE UNIQUE INDEX account_links_reset ON account_links(user_id) WHERE purpose = 'password_reset';
PRAGMA user_version = 7;
