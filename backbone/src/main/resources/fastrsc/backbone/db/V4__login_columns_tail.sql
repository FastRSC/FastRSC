-- The login's time and IP, which a character's first save after each login changes, move to the end of its row, after
-- the columns every save changes: a same-page update logs only the bytes from its first changed column to its last, so
-- with them near the row's start that save logged the whole row. A column added goes after every other; the old ones
-- are dropped, and each row's next update writes them as nulls, which take no bytes.
ALTER TABLE characters ADD COLUMN last_login_tail bigint, ADD COLUMN last_ip_tail text;
UPDATE characters SET last_login_tail = last_login_ws, last_ip_tail = last_ip;
ALTER TABLE characters DROP COLUMN last_login_ws, DROP COLUMN last_ip;
ALTER TABLE characters RENAME COLUMN last_login_tail TO last_login_ws;
ALTER TABLE characters RENAME COLUMN last_ip_tail TO last_ip;
ALTER TABLE characters ALTER COLUMN last_login_ws SET NOT NULL, ALTER COLUMN last_ip SET NOT NULL;
