-- Public handles: what the website names a user, and a launcher's or runner's session, by wherever no name is unique
-- (the staff pages, the account page's Sessions), so no page, address or answer carries a row's id.

-- A user's handle: 8 characters of a base32 alphabet without look-alikes (no i, l, o or u), random, unique. Every way a
-- user is made takes it from the column's default.
CREATE FUNCTION user_handle() RETURNS text LANGUAGE plpgsql VOLATILE AS $$
DECLARE
    alphabet constant text := '0123456789abcdefghjkmnpqrstvwxyz';
    h text;
BEGIN
    LOOP
        h := '';
        FOR i IN 1..8 LOOP
            h := h || substr(alphabet, 1 + floor(random() * 32)::int, 1);
        END LOOP;
        EXIT WHEN NOT EXISTS (SELECT 1 FROM users WHERE handle = h);
    END LOOP;
    RETURN h;
END
$$;

ALTER TABLE users ADD COLUMN handle text;
CREATE UNIQUE INDEX users_handle ON users (handle);
-- One statement a user, so each handle's test sees those given before it.
DO $$
DECLARE
    r record;
BEGIN
    FOR r IN SELECT id FROM users ORDER BY id LOOP
        UPDATE users SET handle = user_handle() WHERE id = r.id;
    END LOOP;
END
$$;
ALTER TABLE users ALTER COLUMN handle SET DEFAULT user_handle();
ALTER TABLE users ALTER COLUMN handle SET NOT NULL;

-- A login token's handle, as a website session's id is: 32 hex characters, random (a version 4 UUID's). The account
-- page's Sessions name a launcher's or runner's session by it; a browser token's is in no list.
ALTER TABLE login_tokens ADD COLUMN handle text NOT NULL DEFAULT replace(gen_random_uuid()::text, '-', '') UNIQUE;
