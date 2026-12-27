-- A hosted bot the game logged out idle starts again once a back-off has passed (docs/hosted-engine.md §12.5): the idle
-- logouts in a row of its generation (idle_generation), the run of them broken by a stay in the world of twice its
-- world's idle_timer, and when its back-off ends; the JVM reads no bot of its generation before then. online_at is
-- when it last came into its world.
ALTER TABLE hosted_bots ADD COLUMN online_at timestamptz, ADD COLUMN idle_logouts integer NOT NULL DEFAULT 0,
    ADD COLUMN idle_until timestamptz, ADD COLUMN idle_generation bigint NOT NULL DEFAULT 0;
