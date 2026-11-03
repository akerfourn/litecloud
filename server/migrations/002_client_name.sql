ALTER TABLE login_flows ADD COLUMN client_name TEXT NOT NULL DEFAULT 'Client Nextcloud';
PRAGMA user_version = 2;
