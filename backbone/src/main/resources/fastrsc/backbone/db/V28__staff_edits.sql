-- A staff member's edit of a character from the website (docs/staff-edits.md): one row per click, keyed by the id the
-- page drew for it, so a POST sent again finds the edit it made. pending: posted to the world holding the character at
-- (world, epoch), attempt the post's number; applied and refused are final; missed: the world found no player of that
-- session, and the edit is picked again under the session's lock. before and after are what the edit read and left;
-- posted marks the staff channel's line sent. issuer_user is null once the issuer's user is deleted, issuer_name kept, as
-- staff_actions keeps its issuers. failures counts the looks at an open edit that failed in a row, each waiting longer
-- (retry_at) before the next.
CREATE TABLE staff_edits (
    request_id   uuid        PRIMARY KEY,
    character_id bigint      NOT NULL REFERENCES characters,
    account_id   bigint      NOT NULL REFERENCES accounts,
    issuer_user  bigint      REFERENCES users ON DELETE SET NULL,
    issuer_name  text        NOT NULL,
    issuer_group integer     NOT NULL,
    op           jsonb       NOT NULL,
    status       text        NOT NULL CHECK (status IN ('pending', 'applied', 'refused', 'missed')),
    world        integer,
    epoch        bigint,
    attempt      integer     NOT NULL DEFAULT 0,
    failures     integer     NOT NULL DEFAULT 0,
    before       jsonb,
    after        jsonb,
    result       text,
    posted       boolean     NOT NULL DEFAULT false,
    retry_at     timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX staff_edits_open ON staff_edits (account_id) WHERE status IN ('pending', 'missed');
CREATE INDEX staff_edits_character ON staff_edits (character_id, created_at);
CREATE INDEX staff_edits_unposted ON staff_edits (created_at) WHERE NOT posted AND status IN ('applied', 'refused');

-- The instance of the world that takes staff edits: its boot writes it, so a boot of an older jar, which writes another
-- instance, leaves the world with none.
ALTER TABLE worlds ADD COLUMN staff_edits bigint;

-- An edit's outcome, and a session that moved while an edit of its account is open, ring the website's doorbell.
CREATE FUNCTION staff_edits_rang() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('fastrsc_staff_edits', 'r:' || NEW.request_id::text);
    RETURN NULL;
END $$;
CREATE TRIGGER staff_edits_rang AFTER INSERT OR UPDATE OF status ON staff_edits FOR EACH ROW EXECUTE FUNCTION staff_edits_rang();

CREATE FUNCTION staff_edits_session_moved() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM staff_edits WHERE account_id = NEW.account_id AND status IN ('pending', 'missed')) THEN
        PERFORM pg_notify('fastrsc_staff_edits', 's:' || NEW.account_id::text);
    END IF;
    RETURN NULL;
END $$;
CREATE TRIGGER staff_edits_session_moved AFTER UPDATE OF epoch, world ON game_sessions FOR EACH ROW
    WHEN (OLD.epoch IS DISTINCT FROM NEW.epoch OR OLD.world IS DISTINCT FROM NEW.world) EXECUTE FUNCTION staff_edits_session_moved();
