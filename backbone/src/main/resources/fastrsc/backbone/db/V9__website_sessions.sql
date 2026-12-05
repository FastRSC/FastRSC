-- The website's sessions (docs/deploy.md, The website): the world map's login is the whole website's, any account's, so
-- its sessions are the website's. Renamed in place: every row, and so every login, stays as it is. Each session's
-- start and end stays a staff_actions row of action map_session, as before.
ALTER TABLE map_sessions RENAME TO website_sessions;
ALTER TABLE website_sessions RENAME CONSTRAINT map_sessions_pkey TO website_sessions_pkey;
ALTER TABLE website_sessions RENAME CONSTRAINT map_sessions_token_sha256_key TO website_sessions_token_sha256_key;
ALTER TABLE website_sessions RENAME CONSTRAINT map_sessions_account_id_fkey TO website_sessions_account_id_fkey;
ALTER INDEX map_sessions_account RENAME TO website_sessions_account;
ALTER INDEX map_sessions_expires RENAME TO website_sessions_expires;
-- staff was rank <= 3 at the login; it is now the group's staff-ness under the staff rules (a Player Moderator's too),
-- a ban aside: each row takes it as the default rules give it, so no session of an unchanged group ends at its next
-- resolve as a change of group. A deployment whose staff_rules rows already move where staff ends ends the sessions of
-- the groups they move, once each, at the next resolve: a login again.
UPDATE website_sessions s SET staff = a.rank IN (0, 1, 2, 3, 8) FROM accounts a WHERE a.id = s.account_id;
