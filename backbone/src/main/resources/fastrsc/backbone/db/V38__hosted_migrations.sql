-- The bot language's API version each stored script is written for (docs/hosted-engine.md §12.4): a file's, and a
-- hosted bot's program's, with the text before its last migration kept, as the lab's page keeps a file's, and why the
-- last migration left a file as it was (stuck). The rows already there are of version 9, the API they were written for.

ALTER TABLE script_files
    ADD COLUMN api          integer NOT NULL DEFAULT 9 CHECK (api >= 0),
    ADD COLUMN original     text,
    ADD COLUMN original_api integer,
    ADD COLUMN stuck        text    NOT NULL DEFAULT '';
ALTER TABLE script_files ALTER COLUMN api DROP DEFAULT;

-- A bot's sources are the texts it was compiled from, by path: its program is compiled from them again, migrated, when
-- the API moves on, whatever its owner's files have become since.
ALTER TABLE hosted_bots
    ADD COLUMN api              integer NOT NULL DEFAULT 9 CHECK (api >= 0),
    ADD COLUMN sources          jsonb,
    ADD COLUMN original_sources jsonb,
    ADD COLUMN original_api     integer;
UPDATE hosted_bots h SET sources = coalesce((SELECT jsonb_object_agg(f.path, f.text) FROM script_files f
    JOIN jsonb_each_text(h.files) v ON v.key = f.path AND v.value::bigint = f.version WHERE f.user_id = h.user_id), '{}');
ALTER TABLE hosted_bots ALTER COLUMN api DROP DEFAULT, ALTER COLUMN sources SET NOT NULL;
