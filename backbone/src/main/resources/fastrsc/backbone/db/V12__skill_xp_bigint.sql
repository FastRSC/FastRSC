-- A character's experience as the true count of quarter points, a bigint (docs/schema.md, D-uncapped-experience): a world
-- with uncapped_experience counts past what an int holds. Upstream's int is read unsigned (Skills.java:214), so a value
-- stored negative, a skill past 2^31 on a world without the switch, is that int's unsigned value.
CREATE FUNCTION pg_temp.unsigned_xp(xp integer[]) RETURNS bigint[] LANGUAGE sql IMMUTABLE AS $$
    SELECT coalesce(array_agg(CASE WHEN v < 0 THEN v::bigint + 4294967296 ELSE v::bigint END ORDER BY o), '{}'::bigint[])
    FROM unnest(xp) WITH ORDINALITY AS u (v, o)
$$;
ALTER TABLE characters ALTER COLUMN skill_xp TYPE bigint[] USING pg_temp.unsigned_xp(skill_xp);
