-- The game log read by target and by either party (docs/schema.md §2.2, §3.5). Every day has GINs on its chunks'
-- actors and targets, which the partitions' upkeep makes (Partitions): a day being written its own, with fastupdate, as
-- it makes the day, and a closed day its pair once it is packed again. These two functions read through them as
-- game_log_by_actor reads through the actors', and the planner inlines them alike.

-- game_log's lines to or about one character.
CREATE FUNCTION game_log_by_target(who bigint) RETURNS SETOF game_log LANGUAGE sql STABLE AS $$
SELECT l.at_ws, c.world, c.kind, l.actor, l.target, l.message, l.detail, c.id, l.line, c.from_ws, c.to_ws
FROM game_log_chunks c
CROSS JOIN LATERAL unnest(c.at_ws, c.actor, c.target, c.message, c.detail) WITH ORDINALITY
    AS l (at_ws, actor, target, message, detail, line)
WHERE c.target @> ARRAY[who] AND l.target = who
$$;

-- game_log's lines by, to or about one character: either GIN finds its chunks.
CREATE FUNCTION game_log_by_party(who bigint) RETURNS SETOF game_log LANGUAGE sql STABLE AS $$
SELECT l.at_ws, c.world, c.kind, l.actor, l.target, l.message, l.detail, c.id, l.line, c.from_ws, c.to_ws
FROM game_log_chunks c
CROSS JOIN LATERAL unnest(c.at_ws, c.actor, c.target, c.message, c.detail) WITH ORDINALITY
    AS l (at_ws, actor, target, message, detail, line)
WHERE (c.actor @> ARRAY[who] OR c.target @> ARRAY[who]) AND (l.actor = who OR l.target = who)
$$;
