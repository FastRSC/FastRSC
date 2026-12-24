-- The rows rust/admin/tests/staff_reads_parity.rs's script reads, written once its accounts are made, the same in
-- Java's scratch database and in Rust's. The log's day is 23148 (T its noon, 2000030400), the script's clock an hour
-- later.

-- World 3 up and live; world 4 down.
INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at)
    SELECT 3, id, 'Three', 1, true, now() + interval '1 day', now() FROM realms WHERE name = 'radium';
INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at)
    SELECT 4, id, 'Four', 1, false, now(), now() FROM realms WHERE name = 'radium';

-- Victim in both realms, Other in Radium; Victim's Radium character with everything a page shows.
INSERT INTO cache_keys (name) VALUES ('tutorial'), ('last_spell');
INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour, top_colour, trouser_colour, skin_colour,
        head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse,
        sound_off, iron_mode, iron_restriction, iron_hc_death, cache_key, cache_type, cache_value, quest_id, quest_stage,
        kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted, inv_worn,
        skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style, fatigue, x, y, holder,
        saved_at)
    SELECT a.id, r.id, v.login, v.ip, 2, 8, 14, 0, 1, 2, true, v.block, 0, 1, 0, false, true, false, v.iron, v.iron,
        NULL, v.ck, v.ct, v.cv, v.qi, v.qs, v.kn, v.kc, v.es, v.ei, v.ea, v.en, v.ii, v.ia, v.inn, v.iw, v.sc, v.sm, v.sx,
        v.qp, 2, 1, 40, 1, 750, v.x, 648, v.holder, '2033-05-18 03:33:20+00'
    FROM (VALUES
        ('Victim', 'radium', 2000030400::bigint, '10.9.9.9', 1, 1, '{1,2}'::smallint[], '{0,1}'::smallint[],
            '{1,fire}'::text[], '{0,3}'::int[], '{1,-1}'::int[], '{11}'::int[], '{5}'::int[], '{0,4}'::int[],
            '{1291,4}'::int[], '{1,1}'::int[], '{f,f}'::boolean[], '{10,546,1291}'::int[], '{5,2,1}'::int[],
            '{f,t,f}'::boolean[], '{f,f,t}'::boolean[], '{7,1,1,10,1,1,1}'::int[], '{8,1,1,10,1,1,1}'::int[],
            '{397,0,0,4000,0,0,0}'::bigint[], 3, 120, 1::bigint),
        ('Victim', 'kimchi', 2000000000, '10.9.9.8', 0, NULL, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',
            '{}', '{10}', '{5}', '{f}', '{f}', '{7}', '{8}', '{397}', 0, 121, 0),
        ('Other', 'radium', 2000020000, '10.8.8.8', 2, NULL, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',
            '{}', '{}', '{}', '{}', '{}', '{1,1,1,10,1,1,1}', '{1,1,1,10,1,1,1}', '{0,0,0,4000,0,0,0}', 0, 122, 0))
        AS v(account, realm, login, ip, block, iron, ck, ct, cv, qi, qs, kn, kc, es, ei, ea, en, ii, ia, inn, iw, sc, sm, sx,
            qp, x, holder)
    JOIN accounts a ON a.username = v.account JOIN realms r ON r.name = v.realm;
INSERT INTO character_banks (character_id, item, amount, noted)
    SELECT ch.id, '{995,1291}', '{1234,1}', '{t,f}' FROM characters ch JOIN accounts a ON a.id = ch.account_id
    WHERE a.username = 'Victim';
INSERT INTO character_presets (character_id, preset, inv_slot, inv_item, inv_amount, inv_noted, eq_slot, eq_item,
        eq_amount, eq_noted)
    SELECT ch.id, p, '{0,1}', '{10,11}', '{1,2}', '{f,t}', '{4}', '{1291}', '{1}', '{f}'
    FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm, generate_series(0, 1) p
    WHERE a.username = 'Victim' AND r.name = 'radium';

-- Victim online on world 3; Other last on world 2.
INSERT INTO game_sessions (account_id, realm, world, instance, epoch)
    SELECT a.id, r.id, 3, 1, 1 FROM accounts a, realms r WHERE a.username = 'Victim' AND r.name = 'radium';
INSERT INTO character_last_world (character_id, login_ms, world)
    SELECT ch.id, 2000020000000, 2 FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Other';

INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason)
    SELECT id, 0, 'Vic', 1, 1000, 'Grp1', '' FROM accounts WHERE username = 'Victim'
    UNION ALL SELECT id, 1, 'Victor', 2, 2000, 'Grp0', 'asked' FROM accounts WHERE username = 'Victim';

-- Handovers between the two Radium characters, each side's row.
INSERT INTO handovers (at, realm, world, save_pass, pairing, giver, taker, item_id, noted, amount, cause)
    SELECT to_timestamp(2000030000 + v.s), r.id, 3, 1, v.pairing, g.id, t.id, v.item, v.noted, v.amount, v.cause
    FROM (VALUES (10, 1, 'Victim', 'Other', 995, false, 100::bigint, 'trade'),
                 (10, 1, 'Other', 'Victim', 10, false, 5::bigint, 'trade'),
                 (20, 2, 'Victim', 'Other', 1291, true, 3::bigint, 'duel'),
                 (30, 3, 'Other', 'Victim', 546, false, 1::bigint, 'drop'))
        AS v(s, pairing, giver, taker, item, noted, amount, cause)
    JOIN realms r ON r.name = 'radium'
    JOIN characters g ON g.realm = r.id AND g.account_id = (SELECT id FROM accounts WHERE username = v.giver)
    JOIN characters t ON t.realm = r.id AND t.account_id = (SELECT id FROM accounts WHERE username = v.taker);

-- The log: day 23148's chat, private messages, a global line, a trade with addresses, a drop; the two days before, a
-- line each and a trade; the day before, 300 chunks of Other's chat, more than a fetch.
INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, target, message, detail)
    SELECT 2000030400 + v.at, 2000030400 + v.at, 3, v.kind::log_kind, ARRAY[2000030400 + v.at],
        ARRAY[(SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = v.actor
            AND ch.realm = 1)],
        CASE WHEN v.target IS NULL THEN NULL ELSE ARRAY[(SELECT ch.id FROM characters ch JOIN accounts a
            ON a.id = ch.account_id WHERE a.username = v.target AND ch.realm = 1)] END,
        CASE WHEN v.message IS NULL THEN NULL ELSE ARRAY[v.message] END,
        CASE WHEN v.detail IS NULL THEN NULL ELSE ARRAY[v.detail::jsonb] END
    FROM (VALUES
        (-100, 'chat', 'Victim', NULL, 'hello', NULL),
        (-90, 'private', 'Victim', 'Other', 'secret', NULL),
        (-80, 'private', 'Victim', NULL, 'to all', '{"receiver": "Global$"}'),
        (-70, 'trade', 'Victim', 'Other', NULL, '{"player1_items": "10:5,546:2,", "player2_items": "", "player1_ip": "10.9.9.9", "player2_ip": "10.8.8.8"}'),
        (-60, 'generic', 'Victim', NULL, 'Victim dropped bones at 10.9.9.9', NULL),
        (-50, 'drop', 'Victim', NULL, NULL, '{"item": 20, "amount": 1}'),
        (10, 'chat', 'Other', NULL, 'reply', NULL),
        (900, 'chat', 'Other', NULL, 'too late for the evidence', NULL),
        (-172800, 'chat', 'Victim', NULL, 'two days ago', NULL),
        (-86400, 'chat', 'Victim', NULL, 'yesterday', NULL),
        (-129600, 'trade', 'Other', 'Victim', NULL, '{"player1_items": "", "player2_items": "995:1000,", "player1_ip": "10.8.8.8", "player2_ip": "10.9.9.9"}'))
        AS v(at, kind, actor, target, message, detail);
INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message)
    SELECT 2000030400 - 86400 + g, 2000030400 - 86400 + g, 3, 'chat', ARRAY[2000030400 - 86400 + g],
        ARRAY[(SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Other')],
        ARRAY['line ' || g]
    FROM generate_series(1, 300) g;

INSERT INTO abuse_reports (at_ws, world, reporter, reporter_name, reported, reported_name, reason, chatlog, reporter_x,
        reporter_y, reported_x, reported_y)
    SELECT 2000030400, 3, o.id, 'Other', v.id, 'Victim', 4, '[12:00] Victim: hello', 120, 648, 121, 648
    FROM characters o JOIN accounts oa ON oa.id = o.account_id, characters v JOIN accounts va ON va.id = v.account_id
    WHERE oa.username = 'Other' AND va.username = 'Victim' AND v.realm = 1;
INSERT INTO abuse_reports (at_ws, world, reporter, reporter_name, reported, reported_name, reason, chatlog, reporter_x,
        reporter_y, reported_x, reported_y, suggests_or_mutes, tried_apply_action)
    VALUES (2000020000, 3, NULL, 'Gone', NULL, 'Nobody', 2, NULL, 1, 2, 3, 4, true, false);

INSERT INTO staff_actions (world, account_id, issuer, action, detail)
    SELECT 3, id, 'Grp1', 'staff_log ipmute', '{"staff_ip": "10.7.7.7", "extra": "Grp1 muted IP 10.9.9.9 for 60 minutes"}'
    FROM accounts WHERE username = 'Victim';
INSERT INTO staff_actions (world, account_id, issuer, action, detail)
    SELECT 1, id, 'Grp3', a, '{"reason": "spam from 10.9.9.9", "list": ["10.9.9.9", {"ip": "x"}]}'
    FROM accounts, unnest(ARRAY['kick', 'mute', 'kick']) a WHERE username = 'Other';

-- Victim's sessions and two refused logins.
INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id, character_id, user_id, username, ip, net,
        port, websocket, client_family, client_version, android, client_uid, reconnect, response, login_x, logout_ms,
        logout_reason)
    SELECT 2000030400000 + v.at, 7, v.seq, 3, 1, a.id, ch.id, a.user_id, 'Victim', v.ip, v.ip::inet, 50001, false,
        'custom', 10010, false, 99, false, 64, 120, v.logout, v.reason::session_end
    FROM (VALUES (1, -5000::bigint, '10.9.9.9', 2000030399000::bigint, 'logout'), (2, -1000, '10.9.9.7', NULL, NULL))
        AS v(seq, at, ip, logout, reason),
        accounts a JOIN characters ch ON ch.account_id = a.id AND ch.realm = 1
    WHERE a.username = 'Victim';
INSERT INTO login_refusals (at_ms, world, realm, name, account_id, refusal, response, reconnect, ip, net, port, websocket,
        client_version, android)
    SELECT 2000030400000 + v.at, 3, 1, v.name, a.id, v.refusal::login_refusal, 3, false, v.ip, v.ip::inet, 50002, false,
        10010, false
    FROM (VALUES (-3000, 'Victim', 'invalid_credentials', '10.9.9.9'), (-2000, 'nobody', 'other', '10.6.6.6'))
        AS v(at, name, refusal, ip)
    LEFT JOIN accounts a ON a.username = v.name;

INSERT INTO filter_words (kind, word) VALUES ('bad', 'darn'), ('bad', 'heck'), ('good', 'scunthorpe'), ('alert', 'bot');
INSERT INTO ip_sanctions (kind, host, expires_ms) VALUES ('ban', '10.9.9.9', NULL), ('mute', '10.8.8.8', 2000040000000),
    ('mute', '10.6.6.6', 1000);
INSERT INTO ip_sanction_list (kind, host) VALUES ('ban', '10.5.5.5');
