INSERT INTO realms (name) VALUES ('radium') ON CONFLICT DO NOTHING;
INSERT INTO users (label, rank, password, created_ms, handle) VALUES ('Mod One', 3, 'x', 0, 'modone'), ('Alice', 10, 'x', 0, 'alice');
INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip)
    SELECT label, CASE label WHEN 'Mod One' THEN 1 ELSE 2 END, id, 0, '127.0.0.1' FROM users ORDER BY id;
INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour, top_colour, trouser_colour, skin_colour,
        head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse, sound_off,
        cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted,
        inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills,
        combat_style, fatigue, x, y)
    SELECT a.id, r.id, 0, '127.0.0.1', 2, 8, 14, 0, 1, 2, true, 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}',
        '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', 0, 0, 0, 0, 0, 0, 120, 648
    FROM accounts a, realms r WHERE a.username = 'Alice' AND r.name = 'radium';
