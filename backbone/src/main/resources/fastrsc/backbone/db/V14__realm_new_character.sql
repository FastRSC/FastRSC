-- The character a registration in each realm makes (docs/schema.md, Realms): its tile, levels and experience from the
-- realm's conf, written by each of its worlds at boot, null until one has. An account is made with its character in
-- every realm that has one, and a world's boot makes it for every account still without one in its realm.
ALTER TABLE realms ADD COLUMN new_x integer, ADD COLUMN new_y integer, ADD COLUMN new_level integer[], ADD COLUMN new_xp integer[];
