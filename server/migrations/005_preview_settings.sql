CREATE TABLE preview_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  image_auto_bytes INTEGER NOT NULL CHECK (image_auto_bytes BETWEEN 0 AND 104857600),
  pdf_auto_bytes INTEGER NOT NULL CHECK (pdf_auto_bytes BETWEEN 0 AND 104857600),
  text_auto_bytes INTEGER NOT NULL CHECK (text_auto_bytes BETWEEN 0 AND 4194304)
);
INSERT INTO preview_settings VALUES (1, 20971520, 10485760, 1048576);
PRAGMA user_version = 5;
