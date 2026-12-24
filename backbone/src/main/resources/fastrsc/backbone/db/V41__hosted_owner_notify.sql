-- The owners' doorbell: any change of a user's hosted bot, or of a file of theirs a bot's behind reads, rings it with the
-- user's id. A realm's JVM reads the user's bots again on each ring and sends them to the user's open pages
-- (docs/hosted-engine.md §13).
CREATE FUNCTION hosted_owner_notify() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        PERFORM pg_notify('fastrsc_hosted_owner', OLD.user_id::text);
    ELSE
        PERFORM pg_notify('fastrsc_hosted_owner', NEW.user_id::text);
    END IF;
    RETURN NULL;
END
$$;

CREATE TRIGGER hosted_owner_notify_change AFTER INSERT OR DELETE ON hosted_bots
    FOR EACH ROW EXECUTE FUNCTION hosted_owner_notify();

CREATE TRIGGER hosted_owner_notify_update AFTER UPDATE ON hosted_bots
    FOR EACH ROW WHEN (OLD.* IS DISTINCT FROM NEW.*) EXECUTE FUNCTION hosted_owner_notify();

CREATE TRIGGER hosted_owner_notify_files AFTER INSERT OR DELETE OR UPDATE OF text ON script_files
    FOR EACH ROW EXECUTE FUNCTION hosted_owner_notify();
