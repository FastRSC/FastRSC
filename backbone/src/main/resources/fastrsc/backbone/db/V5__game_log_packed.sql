-- The game logs packed (docs/schema.md §2.2, Logs and records): a row a chunk of one world's lines of one kind, the
-- lines' columns as parallel arrays in the lines' order, which TOAST compresses together. game_log is a view of the
-- lines, so a reader names the same columns as of a table of lines.

-- A chunk's lines are of one world, one kind and one UTC day: the world's log writer (GameLogWriter) writes a chunk a
-- kind and day each drain, and the partitions' upkeep may pack a closed day's again. from_ws and to_ws are its earliest
-- and latest lines' wall seconds;
-- a day's partition (its from_ws) holds only that day's chunks, its CHECK on to_ws saying so to the planner, so a read
-- that bounds both prunes the days outside. An array whose every line is NULL is NULL. A partition's toast_tuple_target
-- of 128 moves any chunk of more than a few lines to TOAST, compressed (lz4 by Postgres 19's default where it is
-- built with it).
CREATE TABLE game_log_chunks (
    id      bigint   GENERATED ALWAYS AS IDENTITY,
    from_ws bigint   NOT NULL,
    to_ws   bigint   NOT NULL,
    world   integer  NOT NULL,
    kind    log_kind NOT NULL,
    at_ws   bigint[] NOT NULL,
    actor   bigint[],
    target  bigint[],
    message text[],
    detail  jsonb[]
) PARTITION BY RANGE (from_ws);
CREATE TABLE game_log_chunks_default PARTITION OF game_log_chunks DEFAULT WITH (toast_tuple_target = 128);
CREATE INDEX game_log_chunks_at ON game_log_chunks USING brin (from_ws, to_ws);

-- Each day of game_log becomes that day of game_log_chunks, its lines a chunk a world, kind and second, in their order
-- in the table; its index by actor is made again by the partitions' upkeep, as for any closed day.
DO $$
DECLARE
    p record;
    bounds text[];
    day text;
BEGIN
    FOR p IN SELECT c.oid::regclass AS old, c.relname, pg_get_expr(c.relpartbound, c.oid) AS bound
            FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid WHERE i.inhparent = 'game_log'::regclass ORDER BY c.relname LOOP
        day := 'game_log_chunks_' || substr(p.relname, length('game_log_') + 1);
        bounds := regexp_match(p.bound, '^FOR VALUES FROM \(''?(-?\d+)''?\) TO \(''?(-?\d+)''?\)$');
        IF p.bound = 'DEFAULT' THEN
            day := 'game_log_chunks_default';
        ELSIF bounds IS NULL THEN
            EXECUTE format('CREATE TABLE %I PARTITION OF game_log_chunks %s WITH (toast_tuple_target = 128)', day, p.bound);
        ELSE
            EXECUTE format('CREATE TABLE %I PARTITION OF game_log_chunks (CHECK (to_ws < %s)) %s WITH (toast_tuple_target = 128)',
                day, bounds[2], p.bound);
        END IF;
        EXECUTE format('INSERT INTO %I (from_ws, to_ws, world, kind, at_ws, actor, target, message, detail)'
            ' SELECT at_ws, at_ws, world, kind, array_agg(at_ws ORDER BY ctid),'
            ' CASE WHEN count(actor) > 0 THEN array_agg(actor ORDER BY ctid) END,'
            ' CASE WHEN count(target) > 0 THEN array_agg(target ORDER BY ctid) END,'
            ' CASE WHEN count(message) > 0 THEN array_agg(message ORDER BY ctid) END,'
            ' CASE WHEN count(detail) > 0 THEN array_agg(detail ORDER BY ctid) END'
            ' FROM %s GROUP BY at_ws, world, kind ORDER BY at_ws, world, kind', day, p.old);
    END LOOP;
END
$$;

DROP TABLE game_log;

-- A line a row, with the columns of a line first. chunk and line, ordered by, give a world's lines of a kind in the
-- order they were written; chunk_from_ws and chunk_to_ws are the line's chunk's wall seconds. A read of the view itself
-- unpacks every chunk of the days it reads: game_log_between and game_log_by_actor read only the chunks of a time or of
-- an actor, and the planner inlines them, so a read's other bounds prune as on the view.
CREATE VIEW game_log AS
SELECT l.at_ws, c.world, c.kind, l.actor, l.target, l.message, l.detail,
       c.id AS chunk, l.line, c.from_ws AS chunk_from_ws, c.to_ws AS chunk_to_ws
FROM game_log_chunks c
CROSS JOIN LATERAL unnest(c.at_ws, c.actor, c.target, c.message, c.detail) WITH ORDINALITY
    AS l (at_ws, actor, target, message, detail, line);

-- game_log's lines of the wall seconds from from_ws up to but not including to_ws, by the days' partitions and BRIN on
-- the chunks' seconds.
CREATE FUNCTION game_log_between(from_ws bigint, to_ws bigint) RETURNS SETOF game_log LANGUAGE sql STABLE AS $$
SELECT * FROM game_log
WHERE at_ws >= game_log_between.from_ws AND at_ws < game_log_between.to_ws
    AND chunk_to_ws >= game_log_between.from_ws AND chunk_from_ws < game_log_between.to_ws
$$;

-- game_log's lines of one actor, by a closed day's GIN on its chunks' actors.
CREATE FUNCTION game_log_by_actor(who bigint) RETURNS SETOF game_log LANGUAGE sql STABLE AS $$
SELECT l.at_ws, c.world, c.kind, l.actor, l.target, l.message, l.detail, c.id, l.line, c.from_ws, c.to_ws
FROM game_log_chunks c
CROSS JOIN LATERAL unnest(c.at_ws, c.actor, c.target, c.message, c.detail) WITH ORDINALITY
    AS l (at_ws, actor, target, message, detail, line)
WHERE c.actor @> ARRAY[who] AND l.actor = who
$$;
