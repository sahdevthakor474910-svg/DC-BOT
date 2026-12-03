CREATE TABLE IF NOT EXISTS seen_telegram (
    video_id TEXT NOT NULL PRIMARY KEY,
    seen_at  INTEGER NOT NULL DEFAULT (strftime('%s','now'))
);
