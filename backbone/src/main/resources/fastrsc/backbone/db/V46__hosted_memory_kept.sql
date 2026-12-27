-- What each store of a hosted bot's memory takes against its cap, as the engine counts it (docs/hosted-engine.md §10):
-- written with the store, so a user's list of their stores shows what each store's page shows. A store saved before
-- this reads 0 until it is next written.
ALTER TABLE hosted_memory ADD COLUMN kept bigint NOT NULL DEFAULT 0;
ALTER TABLE hosted_world_memory ADD COLUMN kept bigint NOT NULL DEFAULT 0;
ALTER TABLE hosted_user_memory ADD COLUMN kept bigint NOT NULL DEFAULT 0;
