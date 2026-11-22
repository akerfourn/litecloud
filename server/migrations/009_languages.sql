ALTER TABLE users ADD COLUMN preferred_language TEXT CHECK (preferred_language IN ('en', 'fr'));

CREATE TABLE instance_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    default_language TEXT NOT NULL CHECK (default_language IN ('en', 'fr'))
);

INSERT INTO instance_settings (id, default_language) VALUES (1, 'en');

PRAGMA user_version = 9;
