PRAGMA journal_mode=WAL;
PRAGMA synchronous=FULL;
PRAGMA wal_autocheckpoint=32;
PRAGMA journal_size_limit=131072;
PRAGMA foreign_keys=ON;
CREATE TABLE IF NOT EXISTS profiles (
  revision INTEGER PRIMARY KEY, document BLOB NOT NULL
);
CREATE TABLE IF NOT EXISTS bookmarks (
  revision INTEGER REFERENCES profiles ON DELETE CASCADE,
  verse TEXT NOT NULL,
  PRIMARY KEY (revision,verse)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS completions (
  revision INTEGER REFERENCES profiles ON DELETE CASCADE,
  month TEXT NOT NULL, day INTEGER CHECK(day BETWEEN 1 AND 30),
  PRIMARY KEY (revision,month,day)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS activity (
  revision INTEGER REFERENCES profiles ON DELETE CASCADE,
  month TEXT NOT NULL, day INTEGER CHECK(day BETWEEN 1 AND 30),
  PRIMARY KEY (revision,month,day)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS positions (
  revision INTEGER REFERENCES profiles ON DELETE CASCADE,
  day INTEGER CHECK(day BETWEEN 1 AND 30), month TEXT NOT NULL,
  surah INTEGER NOT NULL, verse INTEGER NOT NULL,
  PRIMARY KEY(revision,day)
) WITHOUT ROWID;
CREATE VIEW IF NOT EXISTS monthly_totals AS
  SELECT month, count(*) AS completed FROM completions
  WHERE revision=(SELECT max(revision) FROM profiles) GROUP BY month;
PRAGMA user_version=1;
