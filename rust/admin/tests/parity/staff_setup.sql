-- The rows rust/admin/tests/staff_parity.rs's script reads, the same in Java's scratch database and in Rust's.
INSERT INTO realms (name) VALUES ('radium'), ('kimchi');
INSERT INTO users (label, rank, password, created_ms, handle) VALUES
    ('Ada', 1, 'x', 1000, 'adahandl'), ('Mo', 3, 'x', 2000, 'mohandle'), ('Pat', 10, 'x', 3000, 'pathandl'),
    ('Zed', 10, 'x', 4000, 'zedhandl'), ('Quinn', 2, 'x', 5000, 'quinnhan');
INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip)
    SELECT label, id, id, 100 * id, '10.0.0.' || id FROM users ORDER BY id;

-- Sessions: Pat's three (two open), Zed's two, and others' over two worlds, a session of each end, an address of each
-- form (an IPv4, an IPv6, an IPv4-mapped IPv6, one that is no literal), every optional column set on some and left out
-- on others.
INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id, character_id, user_id, username, ip, net,
        port, websocket, tls, user_agent, origin, forwarded_for, client_family, client_version, android, client_uid,
        client_hash, reconnect, response, login_x, login_y, login_combat, login_total, login_coins, login_wealth,
        login_played_ms, logout_ms, logout_reason, logout_detail, logout_estimated, logout_x, logout_y, logout_combat,
        logout_total, logout_coins, logout_wealth, logout_played_ms)
    SELECT v.login_ms, v.instance, v.seq, v.world, 1, a.id, v.character_id, a.user_id, a.username, v.ip,
        CASE WHEN pg_input_is_valid(v.ip, 'inet') THEN v.ip::inet END, v.port, v.websocket, v.tls, v.user_agent, v.origin,
        v.forwarded_for, v.family, 10010, v.android, v.uid, v.hash, v.reconnect, 64, 120, 648, 3, 30, 10, 99, 5000,
        v.logout_ms, v.reason::session_end, v.detail, v.estimated, v.lx, v.ly, v.lc, v.lt, v.lco, v.lw, v.lp
    FROM (VALUES
        ('Pat', 1000::bigint, 7::bigint, 1, 1, 11::bigint, '10.0.0.5', 50001, false, NULL::boolean, NULL, NULL, NULL,
            'custom', false, 99::bigint, 'abc', false, 5000::bigint, 'logout', NULL, false, 121, 649, 3, 31, 11::bigint,
            100::bigint, 9000::bigint),
        ('Pat', 6000, 7, 2, 1, 11, '10.0.0.77', 50002, true, true, 'Mozilla/5.0', 'https://example.org', '10.1.1.1',
            'web', false, NULL, NULL, true, NULL, NULL, NULL, false, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
        ('Pat', 7000, 7, 3, 2, 11, '2001:db8:1:3::1', 50003, false, NULL, NULL, NULL, NULL, 'custom', true, 99, 'abc',
            false, NULL, NULL, NULL, false, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
        ('Zed', 2000, 7, 4, 2, 12, '10.0.0.200', 50004, false, NULL, NULL, NULL, NULL, 'r235', false, NULL, NULL, false,
            9000, 'kicked', 'by Mo', false, 130, 640, 4, 40, 12, 120, 15000),
        ('Zed', 3000, 7, 5, 1, 12, '2001:db8:1:2::5', 50005, false, NULL, NULL, NULL, NULL, NULL, false, NULL, NULL,
            false, 4000, 'server_stop', NULL, true, NULL, NULL, NULL, 32, NULL, NULL, NULL),
        ('Mo', 3000, 8, 1, 1, 13, '::ffff:10.0.0.9', 50006, false, NULL, NULL, NULL, NULL, 'custom', false, 7, 'def',
            false, 3500, 'idle', NULL, false, 120, 648, 3, 30, 10, 99, 5000),
        ('Mo', 3000, 8, 2, 2, 13, 'not-an-address', 50007, false, NULL, NULL, NULL, NULL, 'custom', false, 7, 'def',
            false, 3000, 'connection_lost', NULL, false, 120, 648, 3, 30, 10, 99, 5000),
        ('Ada', 500, 8, 3, 1, 14, '10.0.0.5', 50008, false, NULL, NULL, NULL, NULL, 'custom', false, NULL, NULL, false,
            NULL, NULL, NULL, false, NULL, NULL, NULL, NULL, NULL, NULL, NULL))
        AS v(name, login_ms, instance, seq, world, character_id, ip, port, websocket, tls, user_agent, origin,
            forwarded_for, family, android, uid, hash, reconnect, logout_ms, reason, detail, estimated, lx, ly, lc, lt, lco,
            lw, lp)
    JOIN accounts a ON a.username = v.name;

INSERT INTO login_refusals (at_ms, world, realm, name, account_id, character_id, refusal, response, reconnect, ip, net, port,
        websocket, tls, user_agent, origin, forwarded_for, client_family, client_version, android, client_uid, client_hash)
    VALUES
    (8000, 1, 1, 'PAT', (SELECT id FROM accounts WHERE username = 'Pat'), 11, 'invalid_credentials', 3, false, '10.9.9.9',
        '10.9.9.9', 1, false, NULL, NULL, NULL, NULL, 'custom', 10010, false, 5, 'h'),
    (8500, 1, 1, 'nobody', NULL, NULL, 'attempts_exceeded', 7, false, '10.9.9.10', '10.9.9.10', 1, false, NULL, NULL, NULL,
        NULL, NULL, 10010, false, NULL, NULL),
    (8500, 2, 2, 'pat', NULL, NULL, 'already_logged_in', 4, true, '2001:db8::9', '2001:db8::9', 2, true, true, 'Mozilla/5.0',
        'https://example.org', '10.1.1.2', 'web', 10010, true, NULL, NULL),
    (9000, 1, 1, 'Zed', NULL, NULL, 'banned', 11, false, 'junk', NULL, 3, false, NULL, NULL, NULL, NULL, 'custom', 10010,
        false, NULL, NULL);
