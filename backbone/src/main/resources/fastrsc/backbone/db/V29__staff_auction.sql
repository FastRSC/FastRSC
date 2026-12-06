-- A staff member's delete of an auction house listing from the website (docs/staff-pages.md, Auction house): one row per
-- click, keyed by the id the page drew for it, so a POST sent again finds the request it made. pending: posted to world
-- (its instance), the listing at version as the page read it; applied is written by the removal's own transaction in the
-- world (AuctionOps), refused by the world or by the website once no live world of the realm can make it. issuer_user is
-- null once the issuer's user is deleted, issuer_name kept, as staff_actions keeps its issuers.
CREATE TABLE staff_auction_ops (
    request_id   uuid        PRIMARY KEY,
    realm        smallint    NOT NULL REFERENCES realms,
    auction_id   integer     NOT NULL,
    version      integer     NOT NULL,
    op           text        NOT NULL CHECK (op IN ('delete')),
    issuer_user  bigint      REFERENCES users ON DELETE SET NULL,
    issuer_name  text        NOT NULL,
    issuer_group integer     NOT NULL,
    status       text        NOT NULL CHECK (status IN ('pending', 'applied', 'refused')),
    world        integer,
    instance     bigint,
    result       text,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX staff_auction_ops_open ON staff_auction_ops (updated_at) WHERE status = 'pending';

-- The instance of the world that takes the website's auction house requests: its boot writes it, so a boot of an older
-- jar, which writes another instance, leaves the world with none.
ALTER TABLE worlds ADD COLUMN staff_auction bigint;

-- A request's outcome rings the staff edits' doorbell, which wakes the request's waiting page.
CREATE FUNCTION staff_auction_ops_rang() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('fastrsc_staff_edits', 'r:' || NEW.request_id::text);
    RETURN NULL;
END $$;
CREATE TRIGGER staff_auction_ops_rang AFTER UPDATE OF status ON staff_auction_ops FOR EACH ROW EXECUTE FUNCTION staff_auction_ops_rang();
