CREATE TABLE IF NOT EXISTS toggles_flags (
  name        TEXT PRIMARY KEY,
  boolean     INTEGER NULL,
  percentage  SMALLINT NULL CHECK (percentage BETWEEN 0 AND 100),
  updated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS toggles_actors (
  flag  TEXT NOT NULL REFERENCES toggles_flags(name) ON DELETE CASCADE,
  actor TEXT NOT NULL,
  PRIMARY KEY (flag, actor)
);
