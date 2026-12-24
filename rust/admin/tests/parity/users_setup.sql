-- users_parity's characters, one statement on the test's own connection after the script made the accounts: Kestrel's
-- and Plain Joe's in radium, Rex's in kimchi.
INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour, top_colour, trouser_colour, skin_colour,
        head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse,
        sound_off, cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item,
        eq_amount, eq_noted, inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points,
        pk_kills, pk_deaths, npc_kills, combat_style, fatigue, x, y)
SELECT a.id, r.id, v.seen, '10.0.0.5', 2, 8, 14, 0, 1, 2, true, 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}',
        '{}', v.npc, v.kills, '{}', '{}', '{}', '{}', '{10,546}', '{1,30}', '{false,false}', '{true,false}', v.cur, v.max,
        v.xp, v.qp, 0, 0, 7, 0, 75000, 120, 650
FROM (VALUES
        ('Kestrel', 'radium', 1000::bigint, '{40,40,45,3,40,1,1,1,1,1,1,1,1,1,1,1,1,1}'::int[],
            '{40,40,45,3,40,1,1,1,1,1,1,1,1,1,1,1,1,1}'::int[],
            '{150000,150000,250000,4000,150000,0,0,0,0,0,0,0,0,0,0,0,0,0}'::bigint[], 4, '{3,11}'::int[],
            '{5,2}'::int[]),
        ('Plain Joe', 'radium', 2000::bigint, '{30,31,30,10,30,1,1,1,1,1,1,1,1,1,1,1,1,1}'::int[],
            '{30,31,30,10,30,1,1,1,1,1,1,1,1,1,1,1,1,1}'::int[],
            '{55000,60000,55000,4500,55000,0,0,0,0,0,0,0,0,0,0,0,0,0}'::bigint[], 1, '{3}'::int[], '{9}'::int[]),
        ('Rex', 'kimchi', 3000::bigint, '{1,1,1,10,1,1,1,1,1,1,1,1,1,1,1,1,1,1}'::int[],
            '{1,1,1,10,1,1,1,1,1,1,1,1,1,1,1,1,1,1}'::int[],
            '{0,0,0,4600,0,0,0,0,0,0,0,0,0,0,0,0,0,0}'::bigint[], 0, '{}'::int[], '{}'::int[]))
        v(name, realm, seen, cur, max, xp, qp, npc, kills)
JOIN accounts a ON a.username = v.name
JOIN realms r ON r.name = v.realm
ORDER BY a.id;
