-- Sealed shares (ADR-0041), in a database of their own. Times are milliseconds since 1970, days UTC.
-- `chars` is the length of `sealed` as stored; `sealed` comes last, so other columns read without it.
CREATE TABLE shares (
  id TEXT PRIMARY KEY,
  owner_hash TEXT NOT NULL,
  write_id TEXT NOT NULL,
  size INTEGER NOT NULL,
  chars INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  sealed TEXT NOT NULL
);

CREATE INDEX shares_by_expiry ON shares (expires_at, chars, size);

-- A day's uploads by one address, under a keyed hash of the day and the address, or by everyone ('').
CREATE TABLE share_uploads (
  day TEXT NOT NULL,
  who TEXT NOT NULL,
  uploads INTEGER NOT NULL,
  chars INTEGER NOT NULL,
  PRIMARY KEY (day, who)
) WITHOUT ROWID;

-- The characters held now, kept by the triggers so an upload never has to sum the shares.
CREATE TABLE shares_held (chars INTEGER NOT NULL);
INSERT INTO shares_held (chars) VALUES (0);

CREATE TRIGGER share_added AFTER INSERT ON shares
BEGIN
  UPDATE shares_held SET chars = chars + NEW.chars;
END;

CREATE TRIGGER share_replaced AFTER UPDATE OF chars ON shares
BEGIN
  UPDATE shares_held SET chars = chars + NEW.chars - OLD.chars;
END;

CREATE TRIGGER share_removed AFTER DELETE ON shares
BEGIN
  UPDATE shares_held SET chars = chars - OLD.chars;
END;
