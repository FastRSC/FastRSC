-- A session held for a map login (docs/2026-11-24-world-map.md §7.8): a character played from the map, which a direct
-- login of the character takes over, its world asked to log it out. Every claim sets it for its own login.
ALTER TABLE game_sessions ADD COLUMN via_map boolean NOT NULL DEFAULT false;
