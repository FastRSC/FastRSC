-- A hosted bot whose owner's latest version of its script does not compile runs on the program it has: why, in its
-- owner's words ('' for none), and the newest version of the owner's files when that compile was tried, so that only a
-- write after it tries again (docs/hosted-engine.md §12.4). A bot follows its files of itself, so a write of a file no
-- longer rings the owners' doorbell: the bot's row it changes rings it.
ALTER TABLE hosted_bots ADD COLUMN update_error text NOT NULL DEFAULT '', ADD COLUMN update_version bigint NOT NULL DEFAULT 0;

DROP TRIGGER hosted_owner_notify_files ON script_files;
