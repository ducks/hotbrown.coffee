BEGIN IMMEDIATE;
CREATE TABLE IF NOT EXISTS captures(
 id INTEGER PRIMARY KEY, source TEXT NOT NULL, external_id TEXT NOT NULL,
 machine TEXT NOT NULL, batch INTEGER, started TEXT, profile TEXT,
 record TEXT NOT NULL CHECK(json_valid(record)),
 raw_metadata BLOB NOT NULL, raw_samples BLOB NOT NULL,
 imported_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
 UNIQUE(source,external_id)
);
CREATE INDEX IF NOT EXISTS scope ON captures(source,machine,batch);
CREATE TABLE IF NOT EXISTS annotations(
 roast TEXT PRIMARY KEY, fields TEXT NOT NULL CHECK(json_valid(fields))
);
CREATE TABLE IF NOT EXISTS tastings(
 id INTEGER PRIMARY KEY, roast TEXT NOT NULL, fields TEXT NOT NULL CHECK(json_valid(fields))
);
CREATE TABLE IF NOT EXISTS releases(
 roast TEXT PRIMARY KEY, snapshot TEXT NOT NULL CHECK(json_valid(snapshot)),
 released_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS studies(
 id INTEGER PRIMARY KEY, fields TEXT NOT NULL CHECK(json_valid(fields))
);
CREATE TABLE IF NOT EXISTS members(
 study INTEGER NOT NULL REFERENCES studies(id), roast TEXT NOT NULL,
 PRIMARY KEY(study,roast)
);
PRAGMA user_version=2;
COMMIT;
