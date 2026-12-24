-- A hosted bot's seat logs in from its user's own address (docs/hosted-engine.md §12.3): the one the website recorded
-- of the request that last started or assigned it, as it records a request's (0.0.0.0 under public_clients_only for one
-- naming no public client), empty for a bot neither since, whose seat logs in from 0.0.0.0.

ALTER TABLE hosted_bots ADD COLUMN address text NOT NULL DEFAULT '';
