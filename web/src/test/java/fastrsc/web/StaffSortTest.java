package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.math.BigInteger;
import java.net.InetAddress;
import java.net.http.HttpResponse;
import java.nio.file.Path;
import java.sql.Connection;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.function.Function;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The staff tables' orders over a real database ({@link WebFixture}): every sortable column of a realm's characters, the
 * logins, the audit, a player's activity and sessions, and a character's staff rows, sessions and hand-overs, each in
 * its first way and reversed. Each order read a
 * page of three at a time is the order read whole, ties included, and reversed is the whole order the other way round;
 * its first way holds to the column's values, an empty one last, names as the database collates them. An unknown
 * column, a way that is not one, a column a Moderator may not sort by and a cursor of another order are refused; each
 * read's staff row names its order. Its tests are three classes, each a JVM's own.
 */
abstract class StaffSortTest {

    @TempDir
    Path dir;

    WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    /**
     * A column as the test reads it from a row: whether its first way is the most first, its value's parts in turn (a
     * number, an address as a {@link BigInteger}, a name, or null for empty, last its first way), and whether the data
     * has ties in it (null for no claim).
     */
    private record Col(boolean firstDesc, Function<JsonNode, List<Object>> key, Boolean ties) {}

    private static Col col(boolean firstDesc, Boolean ties, Function<JsonNode, List<Object>> key) {
        return new Col(firstDesc, key, ties);
    }

    /** {@code columns} with no claim on whether the data has ties. */
    private static Map<String, Col> anyTies(Map<String, Col> columns) {
        Map<String, Col> out = new LinkedHashMap<>();
        columns.forEach((k, c) -> out.put(k, new Col(c.firstDesc(), c.key(), null)));
        return out;
    }

    private static List<Object> parts(Object... p) {
        return java.util.Arrays.asList(p);
    }

    private static String lower(JsonNode n) {
        return n.isNull() || n.isMissingNode() ? null : n.asString().toLowerCase(java.util.Locale.ROOT);
    }

    private static Long number(JsonNode n) {
        return n.isNull() || n.isMissingNode() ? null : n.asLong();
    }

    /** An address as {@code inet} orders it, IPv4 before IPv6; null for none or text that is not one. */
    private static BigInteger inet(JsonNode n) {
        if (n.isNull() || n.isMissingNode()) {
            return null;
        }
        try {
            byte[] b = InetAddress.ofLiteral(n.asString()).getAddress();
            return new BigInteger(1, b).add(b.length == 4 ? BigInteger.ZERO : BigInteger.ONE.shiftLeft(129));
        } catch (IllegalArgumentException e) {
            return null;
        }
    }

    JsonNode read(String path, String cookie, int status) throws Exception {
        HttpResponse<String> r = f.get(path, "Cookie", cookie);
        assertEquals(status, r.statusCode(), path + ": " + r.body());
        JsonNode body = WebFixture.MAPPER.readTree(r.body());
        HomeEndpointsTest.assertNoId(body, path);
        return body;
    }

    /** Every row of {@code path} ({@code key}'s list), {@code limit} a page, following each page's cursor to the end. */
    List<JsonNode> all(String path, String key, String cookie, int limit) throws Exception {
        List<JsonNode> out = new ArrayList<>();
        String cursor = null;
        do {
            JsonNode page = read(path + "&limit=" + limit + (cursor == null ? "" : "&cursor=" + cursor), cookie, 200);
            assertTrue(page.path(key).size() <= limit, path);
            page.path(key).forEach(out::add);
            cursor = page.path("cursor").isNull() ? null : page.path("cursor").asString();
        } while (cursor != null);
        return out;
    }

    private static List<String> text(List<JsonNode> rows) {
        return rows.stream().map(JsonNode::toString).toList();
    }

    /**
     * Each column of {@code columns} over {@code base} ({@code key}'s list): {@code count} rows, none twice; a page of three
     * at a time the same as all at once, either way; reversed, the other way round; its first way by its values.
     */
    void sorts(String base, String key, String cookie, Map<String, Col> columns, int count) throws Exception {
        List<String[]> named = new ArrayList<>();
        for (Map.Entry<String, Col> e : columns.entrySet()) {
            String sort = base + "&sort=" + e.getKey();
            Col c = e.getValue();
            List<JsonNode> rows = all(sort, key, cookie, 500);
            List<String> whole = text(rows);
            assertEquals(count, whole.size(), sort + ": " + whole);
            assertEquals(count, new HashSet<>(whole).size(), sort + ": no row twice");
            assertEquals(whole, text(all(sort, key, cookie, 3)), sort + ": a page at a time, ties included");
            List<String> reversed = new ArrayList<>(whole).reversed();
            String back = sort + "&desc=" + !c.firstDesc();
            assertEquals(reversed, text(all(back, key, cookie, 500)), back + ": the whole order the other way round");
            assertEquals(reversed, text(all(back, key, cookie, 3)), back + ": a page at a time");
            assertEquals(whole, text(all(sort + "&desc=" + c.firstDesc(), key, cookie, 500)), sort + ": its first way named");
            int ties = 0;
            for (int i = 1; i < rows.size(); i++) {
                List<Object> a = c.key().apply(rows.get(i - 1));
                List<Object> b = c.key().apply(rows.get(i));
                int order = inOrder(a, b, c.firstDesc(), named, sort);
                assertTrue(order <= 0, sort + ": " + a + " before " + b);
                ties += order == 0 ? 1 : 0;
            }
            if (c.ties() != null) {
                assertEquals(c.ties(), ties > 0, sort + ": ties " + ties);
            }
        }
        assertNamesInOrder(named);
    }

    /**
     * Whether {@code a} may come before {@code b} the first way: below 0 in order, 0 a tie, above 0 not; two names that
     * differ are in order as the database collates them, which {@link #assertNamesInOrder} checks, {@code named} given them.
     */
    private static int inOrder(List<Object> a, List<Object> b, boolean firstDesc, List<String[]> named, String what) {
        for (int i = 0; i < a.size(); i++) {
            Object x = a.get(i);
            Object y = b.get(i);
            if (x == null || y == null) {
                if (x == y) {
                    continue;
                }
                return x == null ? 1 : -1;
            }
            if (x instanceof String s && y instanceof String t) {
                if (s.equals(t)) {
                    continue;
                }
                named.add(firstDesc ? new String[] {t, s, what} : new String[] {s, t, what});
                return -1;
            }
            @SuppressWarnings("unchecked")
            int d = ((Comparable<Object>) x).compareTo(y);
            if (d != 0) {
                return firstDesc ? -Integer.signum(d) : Integer.signum(d);
            }
        }
        return 0;
    }

    void assertNamesInOrder(List<String[]> named) throws Exception {
        if (named.isEmpty()) {
            return;
        }
        List<String> values = new ArrayList<>();
        for (int i = 0; i < named.size(); i++) {
            values.add("(" + i + ", '" + named.get(i)[0].replace("'", "''") + "', '" + named.get(i)[1].replace("'", "''") + "')");
        }
        List<String> wrong = f.query("SELECT n FROM (VALUES " + String.join(", ", values) + ") v(n, a, b) WHERE NOT (a < b)");
        assertEquals(List.of(), wrong.stream().map(n -> String.join(" < ", named.get(Integer.parseInt(n)))).toList(), "names out of order");
    }

    String cookie(String name) throws Exception {
        return WebFixture.cookie(WebFixture.token(f.login(name)));
    }

    private static final String[] NAMES = {"sa", "sb", "sc", "sd", "se", "sf", "sg", "sh", "si", "sj", "sk", "sl"};

    /** Twelve characters of the realm with ties in every column but the name, four online, and logins with ties. */
    void characters() throws Exception {
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        long now = System.currentTimeMillis();
        try (Connection c = f.operator.deployment().db().connection()) {
            int realm = (int) HomeDemoHost.one(c, "SELECT id FROM realms WHERE name = 'radium'");
            for (int i = 0; i < NAMES.length; i++) {
                f.operator.accounts().create(NAMES[i], WebFixture.PASSWORD, "10.1.1." + i);
                long user = HomeDemoHost.one(c, "SELECT user_id FROM accounts WHERE username = '" + NAMES[i] + "'");
                boolean online = i % 4 == 0;
                HomeDemoHost.character(c, NAMES[i], "radium", realm, 18, 20 + (i % 3) * 20, new Random(i), online ? 1 : 2 + i % 3, online,
                        now - (i % 2) * 3_600_000L, user, 1000 + i);
            }
            c.commit();
        }
        String in = "(SELECT id FROM accounts WHERE username IN ";
        f.query("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 1, id, 'Radium 1', 1, true,"
                + " now() + interval '1 day', now() FROM realms WHERE name = 'radium' ON CONFLICT (number) DO UPDATE SET up = true,"
                + " instance = 1, heartbeat = now() + interval '1 day' RETURNING number");
        f.query("UPDATE characters SET skill_max = array_fill(40, ARRAY[18]) WHERE account_id IN " + in + "('sa', 'sd', 'sg', 'sj')) RETURNING id");
        f.query("UPDATE accounts SET created_ws = 1700000000 + id % 4 WHERE username LIKE 's_' RETURNING id");
        f.query("UPDATE users SET label = 'twin' WHERE id IN (SELECT user_id FROM accounts WHERE username IN ('sa', 'sb')) RETURNING id");
        f.query("UPDATE characters SET last_ip = (ARRAY['10.0.0.9', '10.0.0.10', '2001:db8::1', 'not-an-ip'])[1 + account_id % 4]"
                + " WHERE account_id IN " + in + "(SELECT username FROM accounts WHERE username LIKE 's_')) RETURNING id");
        f.query("UPDATE game_session_log SET net = ip::inet WHERE net IS NULL AND pg_input_is_valid(ip, 'inet') RETURNING seq");
        f.operator.accounts().setGroup("sc", "Moderator", false);
        f.query("INSERT INTO user_logins (user_id, provider, subject, username, display_name, linked_ms, last_used_ms)"
                + " SELECT a.user_id, CASE WHEN a.id % 2 = 0 THEN 'discord' ELSE 'google' END, a.username, a.username || '_l',"
                + " CASE WHEN a.id % 3 = 0 THEN '' ELSE 'shown ' || (a.id % 2) END, 1700000000000 + a.id % 3,"
                + " CASE WHEN a.id % 5 = 0 THEN 0 ELSE 1700000001000 + a.id % 2 END FROM accounts a WHERE a.username LIKE 's_' RETURNING id");
    }

    private static Map<String, Col> characterColumns(boolean ips) {
        Map<String, Col> m = new LinkedHashMap<>();
        m.put("account", col(false, false, r -> parts(lower(r.path("account")))));
        m.put("user", col(false, true, r -> parts(lower(r.path("label")))));
        m.put("rank", col(false, true, r -> parts(number(r.path("rank")))));
        m.put("combat", col(true, true, r -> parts(number(r.path("combatLevel")))));
        m.put("created", col(true, true, r -> parts(number(r.path("createdMs")))));
        m.put("login", col(true, true, r -> parts(number(r.path("lastLoginMs")))));
        m.put("world", col(false, false, r -> {
            JsonNode online = r.path("online");
            long state = !online.isNull() ? 0 : r.path("lastWorld").isNull() ? 2 : 1;
            long world = !online.isNull() ? online.path("world").asLong() : r.path("lastWorld").isNull() ? 0 : r.path("lastWorld").asLong();
            return parts(state, world, lower(r.path("account")));
        }));
        if (ips) {
            m.put("ip", col(false, true, r -> parts(inet(r.path("lastIp")))));
        }
        return m;
    }

    static class Lists extends StaffSortTest {
        @Test
        void aRealmsCharactersAndTheLoginsSortByEveryColumn() throws Exception {
            f = new WebFixture(dir);
            characters();
            f.start();
            String mod = cookie("Kestrel");
            String admin = cookie("Heron");
            sorts("/api/staff/characters?realm=radium", "characters", mod, characterColumns(false), NAMES.length);
            sorts("/api/staff/characters?realm=radium", "characters", admin, characterColumns(true), NAMES.length);
            sorts("/api/staff/characters?realm=radium&q=s", "characters", admin, characterColumns(true), NAMES.length);
            List<JsonNode> first = all("/api/staff/characters?realm=radium", "characters", mod, 500);
            assertEquals(text(all("/api/staff/characters?realm=radium&sort=created&desc=true", "characters", mod, 500)), text(first),
                    "newest made first until another order is asked for");
            assertTrue(first.stream().filter(r -> r.path("online").isNull()).allMatch(r -> r.path("lastWorld").isNumber()),
                    "an offline character's last world");

            Map<String, Col> logins = new LinkedHashMap<>();
            logins.put("provider", col(false, true, r -> parts(r.path("provider").asString())));
            logins.put("login", col(false, true, r -> {
                String shown = r.path("displayName").asString();
                return parts(lower(shown.isEmpty() ? r.path("username") : r.path("displayName")));
            }));
            logins.put("user", col(false, true, r -> parts(lower(r.path("label")))));
            logins.put("created", col(true, true, r -> parts(number(r.path("linkedMs")))));
            logins.put("used", col(true, true, r -> parts(number(r.path("lastUsedMs")))));
            sorts("/api/staff/logins?q=s", "logins", mod, logins, NAMES.length);
            assertEquals(text(all("/api/staff/logins?q=s&sort=created&desc=true", "logins", mod, 500)),
                    text(all("/api/staff/logins?q=s", "logins", mod, 500)), "newest linked first until another order is asked for");

            assertEquals("rules", read("/api/staff/characters?realm=radium&sort=nope", mod, 400).path("error").asString());
            assertEquals("rules", read("/api/staff/characters?realm=radium&sort=account&desc=maybe", mod, 400).path("error").asString());
            assertEquals("rules", read("/api/staff/characters?realm=radium&sort=ip", mod, 400).path("error").asString(),
                    "no order by address below Admin");
            assertEquals("rules", read("/api/staff/logins?sort=label", mod, 400).path("error").asString());
            String byName = read("/api/staff/characters?realm=radium&sort=account&limit=2", mod, 200).path("cursor").asString();
            assertEquals("rules", read("/api/staff/characters?realm=radium&sort=user&limit=2&cursor=" + byName, mod, 400).path("error").asString(),
                    "a cursor of another order");
            assertEquals("rules", read("/api/staff/characters?realm=radium&sort=account&desc=true&limit=2&cursor=" + byName, mod, 400)
                    .path("error").asString(), "a cursor of the other way");

            read("/api/staff/characters?realm=radium&sort=combat&desc=false&limit=3", mod, 200);
            assertEquals("{\"desc\": false, \"sort\": \"combat\"}", f.query("SELECT jsonb_build_object('sort', detail->'args'->'sort', 'desc',"
                    + " detail->'args'->'desc') FROM staff_actions WHERE action = 'staff_read' AND detail->>'op' = 'characters'"
                    + " ORDER BY at DESC, id DESC LIMIT 1").getFirst(), "the read's row names its order");
            read("/api/staff/logins?sort=nope", mod, 400);
            assertEquals("nope", f.query("SELECT detail->'args'->>'sort' FROM staff_actions WHERE action = 'staff_read'"
                    + " AND detail->>'op' = 'user_logins' ORDER BY at DESC, id DESC LIMIT 1").getFirst(), "a refused order's row too");
        }
    }

    /** The rows of 2020 the audit reads by those days, its own reads' rows left out; some about sb's user and account. */
    void staffRows() throws Exception {
        f.query("INSERT INTO staff_actions (at, world, account_id, issuer, action, detail, user_id)"
                + " SELECT timestamptz '2020-03-01 12:00:00+00' + (g % 5) * interval '1 hour', CASE WHEN g % 3 = 0 THEN 0 ELSE 1 + g % 2 END,"
                + " CASE WHEN g % 4 = 0 THEN NULL ELSE (SELECT id FROM accounts WHERE username = (ARRAY['sa', 'sb', 'sc'])[1 + g % 3]) END,"
                + " CASE WHEN g % 5 = 0 THEN NULL ELSE (ARRAY['Kestrel', 'heron', 'Wren'])[1 + g % 3] END,"
                + " (ARRAY['ban', 'mute', 'set_rank'])[1 + g % 3], jsonb_build_object('n', g),"
                + " CASE WHEN g % 2 = 0 THEN (SELECT user_id FROM accounts WHERE username = 'sb') END FROM generate_series(1, 23) g RETURNING id");
    }

    private static Map<String, Col> actionColumns() {
        Map<String, Col> actions = new LinkedHashMap<>();
        actions.put("when", col(true, true, r -> parts(number(r.path("atMs")))));
        actions.put("action", col(false, true, r -> parts(r.path("action").asString())));
        actions.put("by", col(false, true, r -> parts(lower(r.path("issuer")))));
        actions.put("account", col(false, true, r -> parts(lower(r.path("account")))));
        actions.put("world", col(false, true, r -> parts(r.path("world").asLong() == 0 ? null : r.path("world").asLong())));
        return actions;
    }

    /** 17 sessions of sb's character with ties in every column, each told apart by its total level at the login. */
    void sessionRows() throws Exception {
        long base = 1_700_000_000_000L;
        f.query("INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id, character_id, user_id, username, ip, net,"
                + " port, websocket, client_family, client_version, android, reconnect, response, logout_ms, logout_reason, login_total)"
                + " SELECT " + base + " + (g % 4) * 60000, 7, g, 1 + g % 3, ch.realm, a.id, ch.id, a.user_id, a.username,"
                + " (ARRAY['10.0.0.9', '10.0.0.10', '2001:db8::1', 'unknown'])[1 + g % 4], CASE WHEN g % 4 = 3 THEN NULL ELSE"
                + " ((ARRAY['10.0.0.9', '10.0.0.10', '2001:db8::1'])[1 + g % 4])::inet END, 43594, false,"
                + " CASE WHEN g % 5 = 0 THEN NULL ELSE (ARRAY['custom', 'r235'])[1 + g % 2] END, 235 + g % 2, false, false, 0,"
                + " CASE WHEN g % 6 = 0 THEN NULL ELSE " + base + " + (g % 4) * 60000 + (g % 3) * 1000 END,"
                + " CASE WHEN g % 6 = 0 THEN NULL ELSE (ARRAY['logout', 'idle', 'kicked'])[1 + g % 3]::session_end END, g"
                + " FROM generate_series(1, 17) g JOIN accounts a ON a.username = 'sb' JOIN characters ch ON ch.account_id = a.id RETURNING seq");
    }

    private static Map<String, Col> sessionColumns(boolean ips) {
        Map<String, Col> columns = new LinkedHashMap<>();
        columns.put("login", col(true, true, r -> parts(number(r.path("loginAt")))));
        columns.put("account", col(false, true, r -> parts(lower(r.path("account").isNull() ? r.path("username") : r.path("account")))));
        columns.put("world", col(false, true, r -> parts(number(r.path("world")))));
        columns.put("lasted", col(true, true, r -> r.path("logoutAt").isNull()
                ? parts(1L, -r.path("loginAt").asLong())
                : parts(0L, r.path("logoutAt").asLong() - r.path("loginAt").asLong())));
        columns.put("end", col(false, true, r -> parts(r.path("logoutAt").isNull() ? "online" : lower(r.path("end")))));
        columns.put("client", col(false, true, r -> parts(lower(r.path("client").path("family")), number(r.path("client").path("version")))));
        if (ips) {
            columns.put("ip", col(false, true, r -> parts(inet(r.path("ip")))));
        }
        return columns;
    }

    int count(String sql) throws Exception {
        return Integer.parseInt(f.query(sql).getFirst());
    }

    static class Audit extends StaffSortTest {
        @Test
        void theAuditAndTheActivitySortByEveryColumn() throws Exception {
            f = new WebFixture(dir);
            characters();
            f.start();
            String admin = cookie("Heron");
            String mod = cookie("Kestrel");
            String target = f.query("SELECT u.handle FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'sb'").getFirst();
            staffRows();
            int activity = count("SELECT count(*) FROM staff_actions s WHERE (s.user_id = (SELECT user_id FROM accounts"
                    + " WHERE username = 'sb') OR s.account_id IN (SELECT id FROM accounts WHERE user_id = (SELECT user_id FROM accounts"
                    + " WHERE username = 'sb'))) AND s.action NOT IN ('staff_read', 'user_lookup')");
            long from = java.time.Instant.parse("2020-03-01T00:00:00Z").toEpochMilli();
            String audit = "/api/staff/actions?from=" + from + "&to=" + (from + 86_400_000L);
            sorts(audit, "actions", admin, actionColumns(), 23);
            sorts("/api/staff/players/activity?user=" + target, "actions", mod, actionColumns(), activity);
            assertEquals("rules", read(audit + "&sort=detail", admin, 400).path("error").asString(), "the detail does not sort");
        }
    }

    static class Sessions extends StaffSortTest {
        @Test
        void aPlayersSessionsSortByEveryColumn() throws Exception {
            f = new WebFixture(dir);
            characters();
            f.start();
            String admin = cookie("Heron");
            String mod = cookie("Kestrel");
            String target = f.query("SELECT u.handle FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'sb'").getFirst();
            sessionRows();
            int sessions = count("SELECT count(*) FROM game_session_log WHERE user_id = (SELECT user_id FROM accounts WHERE username = 'sb')");
            sorts("/api/staff/players/sessions?user=" + target, "sessions", mod, sessionColumns(false), sessions);
            sorts("/api/staff/players/sessions?user=" + target, "sessions", admin, sessionColumns(true), sessions);
            assertEquals("rules", read("/api/staff/players/sessions?user=" + target + "&sort=ip", mod, 400).path("error").asString(),
                    "no order by address below Admin");
            assertEquals(text(all("/api/staff/players/sessions?user=" + target + "&sort=login&desc=true", "sessions", mod, 500)),
                    text(all("/api/staff/players/sessions?user=" + target, "sessions", mod, 500)), "newest first until another is asked for");
        }
    }

    static class Character extends StaffSortTest {
        @Test
        void aCharactersStaffRowsAndSessionsSortByEveryColumn() throws Exception {
            f = new WebFixture(dir);
            characters();
            f.start();
            String admin = cookie("Heron");
            String mod = cookie("Kestrel");
            String base = "/api/staff/characters/radium/sb/";
            staffRows();
            sorts(base + "staff?x=", "actions", mod, anyTies(actionColumns()), count("SELECT count(*) FROM staff_actions WHERE account_id ="
                    + " (SELECT id FROM accounts WHERE username = 'sb') AND action <> 'staff_read'"));

            sessionRows();
            int sessions = count("SELECT count(*) FROM game_session_log WHERE character_id = (SELECT ch.id FROM characters ch JOIN accounts a"
                    + " ON a.id = ch.account_id WHERE a.username = 'sb')");
            sorts(base + "sessions?x=", "sessions", mod, sessionColumns(false), sessions);
            sorts(base + "sessions?x=", "sessions", admin, sessionColumns(true), sessions);
            assertEquals("rules", read(base + "sessions?sort=ip", mod, 400).path("error").asString(), "no order by address below Admin");
        }
    }

    /** A character's hand-overs: 15, with ties in every column, some with no other character. */
    static class Handovers extends StaffSortTest {
        @Test
        void aCharactersHandOversSortByEveryColumn() throws Exception {
            f = new WebFixture(dir);
            characters();
            f.start();
            String mod = cookie("Kestrel");
            String base = "/api/staff/characters/radium/sb/";
            f.query("INSERT INTO handovers (at, realm, world, save_pass, pairing, giver, taker, item_id, noted, amount, cause)"
                    + " SELECT timestamptz '2026-01-02 03:04:05+00' + (g % 3) * interval '1 second', me.realm, 1 + g % 2, 1, g,"
                    + " CASE WHEN g % 2 = 0 THEN me.id ELSE coalesce(o.id, 0) END, CASE WHEN g % 2 = 0 THEN coalesce(o.id, 0) ELSE me.id END,"
                    + " 10 + g % 3, false, 100 + g % 4, (ARRAY['trade', 'duel'])[1 + (g / 3) % 2]"
                    + " FROM generate_series(1, 15) g JOIN accounts ma ON ma.username = 'sb' JOIN characters me ON me.account_id = ma.id"
                    + " LEFT JOIN accounts oa ON oa.username = (ARRAY['sa', 'sc', 'sd', 'se'])[g % 5] LEFT JOIN characters o ON o.account_id = oa.id"
                    + " RETURNING pairing");
            Map<String, Col> handovers = new LinkedHashMap<>();
            handovers.put("when", col(true, true, r -> parts(number(r.path("atMs")))));
            handovers.put("gave", col(true, true, r -> parts(r.path("gave").asBoolean() ? 1L : 0L)));
            handovers.put("with", col(false, true, r -> parts(lower(r.path("other")))));
            handovers.put("item", col(false, true, r -> parts(number(r.path("item")))));
            handovers.put("amount", col(true, true, r -> parts(number(r.path("amount")))));
            handovers.put("cause", col(false, true, r -> parts(r.path("cause").asString())));
            handovers.put("world", col(false, true, r -> parts(number(r.path("world")))));
            sorts(base + "handovers?x=", "handovers", mod, handovers, 15);
            assertEquals(text(all(base + "handovers?sort=when&desc=true", "handovers", mod, 500)),
                    text(all(base + "handovers?x=", "handovers", mod, 500)), "newest first until another order is asked for");
            assertEquals("rules", read(base + "handovers?sort=other", mod, 400).path("error").asString());
            assertEquals("{\"desc\": null, \"sort\": \"other\"}", f.query("SELECT jsonb_build_object('sort', detail->'args'->'sort', 'desc',"
                    + " detail->'args'->'desc') FROM staff_actions WHERE action = 'staff_read' AND detail->>'op' = 'handovers'"
                    + " ORDER BY at DESC, id DESC LIMIT 1").getFirst(), "a refused read's row names its order");
        }
    }
}
