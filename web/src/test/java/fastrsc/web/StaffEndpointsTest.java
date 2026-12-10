package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.admin.Users;
import fastrsc.server.staff.StaffRules;
import java.io.InputStream;
import java.net.URLEncoder;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.yaml.snakeyaml.LoaderOptions;
import org.yaml.snakeyaml.Yaml;
import org.yaml.snakeyaml.constructor.SafeConstructor;
import tools.jackson.databind.JsonNode;

/**
 * The staff pages' routes over a real database ({@link WebFixture}: Kestrel a Moderator, Wren a player): who holds
 * which staff capability, as {@code /api/me} tells the pages; every operation of the contract that is built answered,
 * and none that is not; each refused below its capability; addresses kept from a Moderator and given to an Admin; one
 * staff row a call, the user looked at named.
 */
class StaffEndpointsTest {

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    /** Each test character's login row its own {@code seq}: two made in one millisecond share the rest of its key. */
    private static final java.util.concurrent.atomic.AtomicInteger LOGIN_SEQ = new java.util.concurrent.atomic.AtomicInteger();

    /** A stored character of {@code account} in the fixture's realm, offline, last seen an hour ago. */
    static void character(WebFixture f, String account) throws Exception {
        try (java.sql.Connection c = f.operator.deployment().db().connection()) {
            int realm = (int) HomeDemoHost.one(c, "SELECT id FROM realms WHERE name = 'radium'");
            HomeDemoHost.character(c, account, "radium", realm, 18, 30, new java.util.Random(1), 1, false,
                    System.currentTimeMillis() - 3_600_000, null, LOGIN_SEQ.getAndIncrement());
            c.commit();
        }
    }

    private String cookie(String name) throws Exception {
        return WebFixture.cookie(WebFixture.token(f.login(name)));
    }

    private JsonNode me(String name) throws Exception {
        HttpResponse<String> r = f.get("/api/me", "Cookie", cookie(name));
        assertEquals(200, r.statusCode(), r.body());
        assertTrue(r.headers().firstValue("CDN-Cache-Control").isEmpty(), "a session's own answer, kept by no cache");
        return WebFixture.MAPPER.readTree(r.body());
    }

    private static List<String> capabilities(JsonNode me) {
        List<String> out = new ArrayList<>();
        me.path("session").path("capabilities").forEach(c -> out.add(c.asString()));
        return out;
    }

    private JsonNode read(String path, String cookie, int status) throws Exception {
        HttpResponse<String> r = f.get(path, "Cookie", cookie);
        assertEquals(status, r.statusCode(), path + ": " + r.body());
        assertEquals("no-store", r.headers().firstValue("Cache-Control").orElse(""), path);
        JsonNode body = WebFixture.MAPPER.readTree(r.body());
        HomeEndpointsTest.assertNoId(body, path, GAME_IDS);
        return body;
    }

    /** The ids a staff answer may carry: a quest's, in the stored character, which is game data, not a row. */
    private static final java.util.Set<String> GAME_IDS = java.util.Set.of("quests[].id", "state.quests[].id");

    /** The handle of the user of account {@code account}. */
    private String handle(String account) throws Exception {
        return f.query("SELECT u.handle FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = '" + account + "'").getFirst();
    }

    /** {@code r}'s body read, held to {@link HomeEndpointsTest#assertNoId}. */
    private static JsonNode body(HttpResponse<String> r) throws Exception {
        JsonNode body = WebFixture.MAPPER.readTree(r.body());
        HomeEndpointsTest.assertNoId(body, r.request().uri().getPath(), GAME_IDS);
        return body;
    }

    private long readRows() throws Exception {
        return Long.parseLong(f.query("SELECT count(*) FROM staff_actions WHERE action = 'staff_read'").getFirst());
    }

    @Test
    void theSessionSaysWhichCapabilitiesItsGroupHolds() throws Exception {
        f = new WebFixture(dir);
        f.start();
        JsonNode mod = me("Kestrel");
        assertTrue(mod.path("session").path("staff").asBoolean());
        List<String> held = capabilities(mod);
        assertTrue(held.containsAll(List.of("search", "account", "history", "sessions", "character", "worlds", "audit_own")),
                held.toString());
        assertFalse(held.contains("see_private") || held.contains("audit_all"), "a Moderator's: " + held);
        assertEquals(held.stream().sorted().toList(), held, "sorted");

        JsonNode player = me("Wren");
        assertFalse(player.path("session").path("staff").asBoolean());
        assertEquals(List.of(), capabilities(player));
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Map<String, Object>> operations() throws Exception {
        Map<String, Object> spec;
        try (InputStream in = StaffEndpointsTest.class.getResourceAsStream("staff-api.yaml")) {
            assertNotNull(in);
            spec = (Map<String, Object>) new Yaml(new SafeConstructor(new LoaderOptions())).load(in);
        }
        Map<String, Map<String, Object>> out = new LinkedHashMap<>();
        for (Map.Entry<String, Object> p : ((Map<String, Object>) spec.get("paths")).entrySet()) {
            out.put(p.getKey(), (Map<String, Object>) ((Map<String, Object>) p.getValue()).get("get"));
        }
        return out;
    }

    /**
     * Every built operation of staff-api.yaml answered to a Moderator (a Super Moderator for one of theirs), refused to a
     * player, and one staff row each.
     */
    @Test
    void everyBuiltOperationIsServedAndRefusedBelowItsCapability() throws Exception {
        f = new WebFixture(dir);
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", Integer.toString(StaffRules.SUPER_MOD), false);
        f.start();
        character(f, "Wren");
        String mod = cookie("Kestrel");
        String superMod = cookie("Heron");
        String player = cookie("Wren");
        String wrenUser = handle("Wren");
        Map<String, String> asked = Map.ofEntries(
                Map.entry("/api/staff/characters", "/api/staff/characters?realm=radium"),
                Map.entry("/api/staff/logins", "/api/staff/logins"),
                Map.entry("/api/staff/players", "/api/staff/players?account=wren"),
                Map.entry("/api/staff/players/activity", "/api/staff/players/activity?user=" + wrenUser),
                Map.entry("/api/staff/players/sessions", "/api/staff/players/sessions?user=" + wrenUser),
                Map.entry("/api/staff/accounts/{name}/characters/{realm}", "/api/staff/accounts/Wren/characters/radium"),
                Map.entry("/api/staff/actions", "/api/staff/actions"),
                Map.entry("/api/staff/actions/kinds", "/api/staff/actions/kinds"),
                Map.entry("/api/staff/ips", "/api/staff/ips"),
                Map.entry("/api/staff/logs", "/api/staff/logs"),
                Map.entry("/api/staff/reports", "/api/staff/reports"),
                Map.entry("/api/staff/reports/{id}", "/api/staff/reports/1"),
                Map.entry("/api/staff/characters/{realm}/{name}", "/api/staff/characters/radium/wren"),
                Map.entry("/api/staff/characters/{realm}/{name}/staff", "/api/staff/characters/radium/wren/staff"),
                Map.entry("/api/staff/characters/{realm}/{name}/sessions", "/api/staff/characters/radium/wren/sessions"),
                Map.entry("/api/staff/characters/{realm}/{name}/handovers", "/api/staff/characters/radium/wren/handovers"),
                Map.entry("/api/staff/characters/{realm}/{name}/log", "/api/staff/characters/radium/wren/log"));
        for (Map.Entry<String, Map<String, Object>> op : operations().entrySet()) {
            String path = asked.get(op.getKey());
            assertNotNull(path, op.getKey() + " is asked by this test");
            if (Boolean.FALSE.equals(op.getValue().get("x-built"))) {
                assertEquals(404, f.get(path, "Cookie", mod).statusCode(), op.getKey() + " is not served yet");
                continue;
            }
            StaffRules.Capability needs = StaffRules.Capability.ofKey((String) op.getValue().get("x-capability"));
            assertEquals(op.getValue().get("x-rank"), switch (StaffRules.DEFAULT.minGroup(needs)) {
                case StaffRules.PLAYER_MOD -> "player_moderator";
                case StaffRules.MOD -> "moderator";
                case StaffRules.SUPER_MOD -> "super_moderator";
                case StaffRules.ADMIN -> "admin";
                default -> "?";
            }, op.getKey() + ": its rank is its capability's");
            long before = readRows();
            String caller = StaffRules.DEFAULT.minGroup(needs) < StaffRules.MOD ? superMod : mod;
            read(path, caller, 200);
            assertEquals(before + 1, readRows(), path + ": one staff row");
            JsonNode refused = read(path, player, 403);
            assertEquals("forbidden", refused.path("error").asString());
            assertEquals(before + 2, readRows(), path + ": a refusal is a staff row too");
        }
    }

    /** The player page's reads: the user and its accounts by either key, addresses for Admins alone, the row's user. */
    @Test
    void aPlayerAsAModeratorAndAsAnAdmin() throws Exception {
        f = new WebFixture(dir);
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.operator.accounts().create("Sparrow", WebFixture.PASSWORD, "10.4.4.4");
        character(f, "Sparrow");
        f.start();
        String mod = cookie("Kestrel");
        String admin = cookie("Heron");
        String userId = f.query("SELECT user_id FROM accounts WHERE username = 'Sparrow'").getFirst();
        String user = handle("Sparrow");

        JsonNode p = read("/api/staff/players?account=SPARROW", mod, 200);
        assertEquals(user, p.path("handle").asString());
        assertEquals("Sparrow", p.path("accounts").path(0).path("name").asString());
        assertFalse(p.toString().contains("10.4.4.4"), "no address for a Moderator: " + p);
        assertTrue(p.path("accounts").path(0).path("characters").path(0).path("x").isNumber(), "the tile for a Moderator");
        assertEquals(List.of(userId), f.query("SELECT user_id FROM staff_actions WHERE action = 'staff_read'"
                + " ORDER BY id DESC LIMIT 1"), "the row names the user looked at");
        assertEquals(p, read("/api/staff/players?user=" + user, mod, 200), "by the user's handle alike");
        assertEquals("not_found", read("/api/staff/players?user=" + userId, mod, 404).path("error").asString(), "never by its id");
        JsonNode reads = read("/api/staff/actions?action=staff_read&issuer=Kestrel", admin, 200);
        String kestrel = handle("Kestrel");
        assertTrue(java.util.stream.StreamSupport.stream(reads.path("actions").spliterator(), false).anyMatch(r -> user.equals(
                r.path("user").asString()) && kestrel.equals(r.path("issuerUser").asString())
                && r.path("detail").toString().contains("\"by_handle\":\"" + user + "\"")), "the read by handle, in the row and its detail: " + reads);
        assertEquals("10.4.4.4", read("/api/staff/players?user=" + user, admin, 200).path("accounts").path(0).path("creationIp").asString());

        JsonNode found = read("/api/staff/characters?realm=radium&q=" + URLEncoder.encode("10.4.4.4", StandardCharsets.UTF_8), admin, 200);
        assertEquals("Sparrow", found.path("characters").path(0).path("account").asString(), found.toString());
        assertEquals(1, found.path("characters").size(), found.toString());
        assertEquals(0, read("/api/staff/characters?realm=radium&q=10.4.4.4", mod, 200).path("characters").size(),
                "no match by address below Admin");
        f.query("INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason)"
                + " SELECT id, 0, 'Sparky', 1, 1000, 'Kestrel', '' FROM accounts WHERE username = 'Sparrow' RETURNING account_id");
        JsonNode former = read("/api/staff/characters?realm=radium&q=spark", mod, 200).path("characters");
        assertEquals("Sparrow Sparky", former.path(0).path("account").asString() + " " + former.path(0).path("formerName").asString(),
                former.toString());
        assertTrue(read("/api/staff/characters?realm=radium&q=spar", mod, 200).path("characters").path(0).path("formerName").isNull(),
                "no former name where the name itself matched");

        assertEquals("rules", read("/api/staff/players", mod, 400).path("error").asString());
        assertEquals("not_found", read("/api/staff/players?user=zzzzzzzz", mod, 404).path("error").asString());
        assertEquals(404, f.get("/api/staff/search?q=Sp", "Cookie", mod).statusCode(), "no search of its own");
    }

    /**
     * Every route that names a user by its handle tests the capability before it looks the handle up: a caller below it
     * (a player, and a Moderator on the Admin's routes) is answered alike for a handle that names a user and one that
     * names none; an Admin naming none is answered 404, a staff row of it written.
     */
    @Test
    void anUnknownHandleIsAnsweredAsAKnownOneBelowTheCapability() throws Exception {
        // Every caller's calls from one address, more writes than the sign-up routes' limit takes in a minute.
        f = new WebFixture(dir, "site.rate_limit_writes = 1000", "site.rate_limit_reads = 1000");
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.operator.accounts().create("Sparrow", WebFixture.PASSWORD, "10.4.4.4");
        f.start();
        String player = cookie("Wren");
        String mod = cookie("Kestrel");
        String admin = cookie("Heron");
        String known = handle("Sparrow");
        String unknown = known.equals("zzzzzzzz") ? "yyyyyyyy" : "zzzzzzzz";
        // method, path with {h} for the handle, body; the Admin's alone (users, manage_ranks) last.
        List<String[]> routes = List.of(
                new String[] {"GET", "/api/staff/players?user={h}", null},
                new String[] {"GET", "/api/staff/players/activity?user={h}", null},
                new String[] {"GET", "/api/staff/players/sessions?user={h}", null},
                new String[] {"PUT", "/api/staff/users/{h}/ban", "{\"minutes\":60}"},
                new String[] {"PUT", "/api/staff/users/{h}/mute", "{\"minutes\":60}"},
                new String[] {"PUT", "/api/staff/users/{h}/ban-related", "{\"minutes\":60,\"preview\":true}"},
                new String[] {"PUT", "/api/staff/users/{h}/mute-related", "{\"minutes\":60,\"preview\":true}"},
                new String[] {"POST", "/api/staff/users/{h}/kick", "{}"},
                new String[] {"GET", "/api/staff/users/{h}", null},
                new String[] {"POST", "/api/staff/users/{h}/logins", "{\"provider\":\"discord\",\"subject\":\"9001\"}"},
                new String[] {"POST", "/api/staff/users/{h}/logins/discord/unlink", "{}"},
                new String[] {"PUT", "/api/staff/users/{h}/rank", "{\"rank\":3}"},
                new String[] {"PUT", "/api/staff/users/{h}/online-limit", "{\"limit\":2}"},
                new String[] {"POST", "/api/staff/users/{h}/view-as", "{}"},
                new String[] {"DELETE", "/api/staff/users/{h}", "{}"});
        java.util.Set<String> adminOnly = java.util.Set.of("/api/staff/users/{h}", "/api/staff/users/{h}/logins",
                "/api/staff/users/{h}/logins/discord/unlink", "/api/staff/users/{h}/rank", "/api/staff/users/{h}/online-limit",
                "/api/staff/users/{h}/view-as");
        for (String[] r : routes) {
            List<String> below = adminOnly.contains(r[1]) ? List.of(player, mod) : List.of(player);
            for (String caller : below) {
                HttpResponse<String> a = call(r, known, caller);
                HttpResponse<String> b = call(r, unknown, caller);
                assertEquals(403, a.statusCode(), r[1] + ": " + a.body());
                assertEquals(a.statusCode() + " " + a.body(), b.statusCode() + " " + b.body(), r[1] + ": alike for a known and an unknown handle");
            }
            long before = Long.parseLong(f.query("SELECT count(*) FROM staff_actions WHERE issuer = 'Heron'").getFirst());
            HttpResponse<String> missing = call(r, unknown, admin);
            assertEquals(404, missing.statusCode(), r[1] + ": " + missing.body());
            assertEquals("not_found", WebFixture.MAPPER.readTree(missing.body()).path("error").asString(), r[1]);
            assertEquals(before + 1, Long.parseLong(f.query("SELECT count(*) FROM staff_actions WHERE issuer = 'Heron'").getFirst()),
                    r[1] + ": a staff row of the lookup");
        }
        assertEquals(List.of(), f.query("SELECT detail::text FROM staff_actions WHERE detail::text LIKE '%" + known + "%'"
                + " AND issuer = 'Heron'"), "the Admin never named the known handle");
        assertEquals(List.of(String.valueOf(routes.size())), f.query("SELECT count(*) FROM staff_actions WHERE issuer = 'Heron'"
                + " AND detail::text LIKE '%" + unknown + "%' AND detail::text LIKE '%not_found%'"), "each row names the handle asked");
    }

    private HttpResponse<String> call(String[] route, String handle, String cookie) throws Exception {
        String path = route[1].replace("{h}", handle);
        return route[0].equals("GET") ? f.get(path, "Cookie", cookie) : f.send(route[0], path, route[2], "Cookie", cookie);
    }

    /**
     * A rank set on the website by an Admin: the user's rank changed, posted once to the staff Discord channel the realm's
     * conf names; a Moderator refused, and a lookup posts nothing.
     */
    @Test
    void aRankSetByAnAdminIsPostedAndALookupIsNot() throws Exception {
        List<String> posts = java.util.Collections.synchronizedList(new ArrayList<>());
        com.sun.net.httpserver.HttpServer hook = com.sun.net.httpserver.HttpServer.create(
                new java.net.InetSocketAddress("127.0.0.1", 0), 0);
        hook.createContext("/", x -> {
            posts.add(x.getRequestURI().getPath() + " " + new String(x.getRequestBody().readAllBytes(), StandardCharsets.UTF_8));
            x.sendResponseHeaders(204, -1);
            x.close();
        });
        hook.start();
        try {
            // As the world's overrides: a conf line holding a URL with a port sets nothing (YMLReader.java:29-82).
            f = new WebFixture(dir, "world.1.overrides = want_discord_staff_commands=true, discord_staff_commands_webhook_url=http://127.0.0.1:"
                    + hook.getAddress().getPort() + "/staff");
            f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
            f.operator.accounts().setGroup("Heron", "Admin", false);
            f.operator.accounts().create("Sparrow", WebFixture.PASSWORD, "10.4.4.4");
            f.start();
            String mod = cookie("Kestrel");
            String admin = cookie("Heron");
            String userId = f.query("SELECT user_id FROM accounts WHERE username = 'Sparrow'").getFirst();
            String user = handle("Sparrow");
            read("/api/staff/characters?realm=radium&q=Sp", admin, 200);
            read("/api/staff/players?user=" + user, admin, 200);

            HttpResponse<String> refused = f.send("PUT", "/api/staff/users/" + user + "/rank", "{\"rank\":3}", "Cookie", mod);
            assertEquals(403, refused.statusCode(), refused.body());
            f.ageSignIns("Heron", Users.STEP_UP_MS + 1);
            HttpResponse<String> unproved = f.send("PUT", "/api/staff/users/" + user + "/rank", "{\"rank\":3}", "Cookie", admin);
            assertEquals(403, unproved.statusCode(), unproved.body());
            assertEquals("step_up", WebFixture.MAPPER.readTree(unproved.body()).path("error").asString(), "a sign-in not fresh");
            f.ageSignIns("Heron", -(Users.STEP_UP_MS + 1));
            HttpResponse<String> above = f.send("PUT", "/api/staff/users/" + user + "/rank", "{\"rank\":1}", "Cookie", admin);
            assertEquals(403, above.statusCode(), "not to the Admin's own rank: " + above.body());
            HttpResponse<String> set = f.send("PUT", "/api/staff/users/" + user + "/rank", "{\"rank\":3}", "Cookie", admin);
            assertEquals(200, set.statusCode(), set.body());
            JsonNode r = WebFixture.MAPPER.readTree(set.body());
            assertEquals(3, r.path("rank").asInt());
            assertEquals("Moderator", r.path("groupName").asString());
            assertEquals(10, r.path("before").asInt());
            assertEquals(List.of("3"), f.query("SELECT rank FROM users WHERE id = " + userId));
            assertEquals(user, body(set).path("user").asString());

            WebFixture.eventually(() -> !posts.isEmpty(), 10_000, "the change posted");
            Thread.sleep(300);
            assertEquals(1, posts.size(), "one post, the change's; none for the lookups: " + posts);
            String post = posts.getFirst();
            assertTrue(post.startsWith("/staff "), post);
            assertTrue(post.contains("[Website] Admin Heron: has changed Sparrow's group to Moderator from User"), post);
        } finally {
            hook.stop(0);
        }
    }

    /**
     * A ban and a mute set on the website by a Moderator: the user's ends, each posted once to the staff Discord channel with
     * upstream's staff log line; a player refused; a mute shorter than the one in force refused as {@code in_force} until
     * forced; a lift; a kick; a webclient-only user's related users muted, the user alone, a preview posting nothing; an IP ban by a Super
     * Moderator; no post pings anyone.
     */
    @Test
    void aBanAndAMuteByAModeratorArePosted() throws Exception {
        List<String> posts = java.util.Collections.synchronizedList(new ArrayList<>());
        com.sun.net.httpserver.HttpServer hook = com.sun.net.httpserver.HttpServer.create(
                new java.net.InetSocketAddress("127.0.0.1", 0), 0);
        hook.createContext("/", x -> {
            posts.add(new String(x.getRequestBody().readAllBytes(), StandardCharsets.UTF_8));
            x.sendResponseHeaders(204, -1);
            x.close();
        });
        hook.start();
        try {
            f = new WebFixture(dir, "world.1.overrides = want_discord_staff_commands=true, discord_staff_commands_webhook_url=http://127.0.0.1:"
                    + hook.getAddress().getPort() + "/staff");
            f.operator.accounts().create("Sparrow", WebFixture.PASSWORD, "10.4.4.4");
            f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
            f.operator.accounts().setGroup("Heron", Integer.toString(StaffRules.SUPER_MOD), false);
            f.start();
            String mod = cookie("Kestrel");
            String superMod = cookie("Heron");
            String player = cookie("Wren");
            String userId = f.query("SELECT user_id FROM accounts WHERE username = 'Sparrow'").getFirst();
            String user = handle("Sparrow");
            String ban = "/api/staff/users/" + user + "/ban";
            String mute = "/api/staff/users/" + user + "/mute";

            assertEquals(403, f.send("PUT", ban, "{\"minutes\":60}", "Cookie", player).statusCode());
            assertEquals(400, f.send("PUT", ban, "{}", "Cookie", mod).statusCode());
            HttpResponse<String> banned = f.send("PUT", ban, "{\"minutes\":60,\"reason\":\"spam\"}", "Cookie", mod);
            assertEquals(200, banned.statusCode(), banned.body());
            long until = WebFixture.MAPPER.readTree(banned.body()).path("bannedUntil").asLong();
            assertEquals(List.of(String.valueOf(until)), f.query("SELECT banned_until_ms FROM users WHERE id = " + userId));
            assertEquals(user, body(banned).path("user").asString());
            assertEquals(404, f.send("PUT", "/api/staff/users/" + userId + "/ban", "{\"minutes\":60}", "Cookie", mod).statusCode(),
                    "never by its id");
            assertEquals(200, f.send("PUT", ban, "{\"minutes\":0}", "Cookie", mod).statusCode());

            HttpResponse<String> muted = f.send("PUT", mute, "{\"minutes\":60,\"global\":true,\"reason\":\"caps\"}", "Cookie", mod);
            assertEquals(200, muted.statusCode(), muted.body());
            HttpResponse<String> shorter = f.send("PUT", mute, "{\"minutes\":10,\"global\":true}", "Cookie", mod);
            assertEquals(409, shorter.statusCode(), shorter.body());
            JsonNode inForce = WebFixture.MAPPER.readTree(shorter.body());
            assertEquals("in_force", inForce.path("error").asString());
            assertTrue(inForce.path("message").asString().startsWith("Sparrow has already been muted and has "), shorter.body());
            assertEquals(200, f.send("PUT", mute, "{\"minutes\":10,\"global\":true,\"force\":true}", "Cookie", mod).statusCode());
            assertEquals(200, f.send("PUT", mute, "{\"minutes\":0}", "Cookie", mod).statusCode());
            String kick = "/api/staff/users/" + user + "/kick";
            assertEquals(403, f.send("POST", kick, "{}", "Cookie", player).statusCode());
            HttpResponse<String> kicked = f.send("POST", kick, "{}", "Cookie", mod);
            assertEquals(200, kicked.statusCode(), kicked.body());
            assertEquals(0, WebFixture.MAPPER.readTree(kicked.body()).path("online").asInt(), "none online");
            assertEquals(403, f.send("PUT", "/api/staff/users/" + user + "/ban-related", "{\"minutes\":60}", "Cookie", mod).statusCode(),
                    "Super Moderator's");
            assertEquals(400, f.send("PUT", "/api/staff/users/" + user + "/mute-related", "{\"minutes\":30}", "Cookie", mod).statusCode(),
                    "neither a preview nor the users one named");
            HttpResponse<String> related = f.send("PUT", "/api/staff/users/" + user + "/mute-related",
                    "{\"minutes\":30,\"users\":[\"" + user + "\"]}", "Cookie", mod);
            assertEquals(200, related.statusCode(), related.body());
            assertEquals("[\"" + user + "\"]", body(related).path("users").toString());
            assertEquals("Sparrow was a webclient-only player.", WebFixture.MAPPER.readTree(related.body()).path("message").asString(),
                    "no character, so no address: muted alone");
            HttpResponse<String> preview = f.send("PUT", "/api/staff/users/" + user + "/mute-related", "{\"minutes\":30,\"preview\":true}",
                    "Cookie", mod);
            assertEquals(200, preview.statusCode(), preview.body());
            assertEquals("[\"Sparrow\"]", body(preview).path("affected").toString(), "a preview, posted nowhere");

            String ipBan = "{\"target\":\"10.7.7.7\",\"minutes\":60,\"reason\":\"spam\"}";
            assertEquals(403, f.send("PUT", "/api/staff/ips/ban", ipBan, "Cookie", mod).statusCode(), "Super Moderator's");
            HttpResponse<String> ipBanned = f.send("PUT", "/api/staff/ips/ban", ipBan, "Cookie", superMod);
            assertEquals(200, ipBanned.statusCode(), ipBanned.body());
            assertEquals("IP 10.7.7.7 has been banned for 60 minutes.", WebFixture.MAPPER.readTree(ipBanned.body()).path("message").asString());
            JsonNode held = read("/api/staff/ips", superMod, 200).path("bans").path(0);
            assertTrue(held.path("host").isNull(), "a host is an address, hidden below see_private: " + held);
            assertTrue(held.path("until").asLong() > 0, held.toString());

            WebFixture.eventually(() -> posts.size() >= 8, 10_000, "the changes posted");
            Thread.sleep(300);
            List<String> lines = List.copyOf(posts);
            assertEquals(8, lines.size(), "one post a change, none for a refusal: " + lines);
            List<String> want = List.of("[Website] Mod Kestrel: Sparrow was banned by Kestrel for 60 minutes. Reason: spam",
                    "[Website] Mod Kestrel: Sparrow was unbanned by Kestrel",
                    "[Website] Mod Kestrel: Sparrow was given a 60 minute global chat mute. Reason: caps",
                    "[Website] Mod Kestrel: Sparrow was given a 10 minute global chat mute.",
                    "[Website] Mod Kestrel: Sparrow had their mute lifted.",
                    "[Website] Mod Kestrel: Sparrow has been kicked by Kestrel",
                    "[Website] Mod Kestrel: Sparrow was given a 30 minute mute.",
                    "Heron: IP 10.7.7.7 has been banned for 60 minutes. Reason: spam");
            for (int i = 0; i < want.size(); i++) {
                assertTrue(lines.get(i).contains(want.get(i)), lines.get(i));
                assertTrue(lines.get(i).endsWith("\", \"allowed_mentions\": {\"parse\": []}}"), "pings no one: " + lines.get(i));
            }
        } finally {
            hook.stop(0);
        }
    }

    /**
     * The lists with no search: a realm's characters and every login, each newest made first, a page at a time by a sealed
     * cursor to the end, every row's user by its handle; addresses for an Admin alone, no provider's subject; narrowed by
     * the start of a name, a login's by its user's label too; an unknown realm refused; one staff row a call.
     */
    @Test
    void theCharactersAndTheLoginsAreListedNewestFirstWithNoSearch() throws Exception {
        f = new WebFixture(dir);
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        for (String name : List.of("Sparrow", "Finch", "Robin")) {
            f.operator.accounts().create(name, WebFixture.PASSWORD, "10.4.4.4");
        }
        f.start();
        for (String name : List.of("Wren", "Sparrow", "Finch", "Robin")) {
            character(f, name);
        }
        // Finch and Robin made in the same second: the later row first.
        f.query("UPDATE accounts a SET created_ws = 1800000000 + v.n FROM (VALUES ('Wren', 1), ('Sparrow', 2), ('Finch', 3), ('Robin', 3))"
                + " v(name, n) WHERE a.username = v.name RETURNING a.id");
        f.query("UPDATE characters ch SET last_ip = '10.4.4.' || v.n FROM (VALUES ('Wren', 1), ('Sparrow', 2),"
                + " ('Finch', 3), ('Robin', 3)) v(name, n), accounts a WHERE a.id = ch.account_id AND a.username = v.name RETURNING ch.id");
        String mod = cookie("Kestrel");
        String admin = cookie("Heron");

        List<String> want = f.query("SELECT a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN realms r"
                + " ON r.id = ch.realm WHERE r.name = 'radium' ORDER BY a.created_ws DESC, a.id DESC");
        assertEquals(List.of("Robin", "Finch", "Sparrow", "Wren"), want.subList(0, 4));
        long before = readRows();
        List<String> listed = new ArrayList<>();
        String cursor = null;
        int pages = 0;
        do {
            JsonNode page = read("/api/staff/characters?realm=radium&limit=2" + (cursor == null ? "" : "&cursor=" + cursor), mod, 200);
            assertTrue(page.path("characters").size() <= 2, page.toString());
            page.path("characters").forEach(c -> {
                listed.add(c.path("account").asString());
                assertTrue(c.path("lastIp").isNull(), "no address for a Moderator: " + c);
            });
            cursor = page.path("cursor").isNull() ? null : page.path("cursor").asString();
            pages++;
        } while (cursor != null);
        assertEquals(want, listed, "every character, newest first, none twice");
        assertEquals(before + pages, readRows(), "one staff row a page");

        JsonNode robin = read("/api/staff/characters?realm=radium", admin, 200).path("characters").path(0);
        assertEquals("Robin", robin.path("account").asString());
        assertEquals(handle("Robin"), robin.path("user").asString());
        assertEquals("Robin", robin.path("label").asString());
        assertEquals("User", robin.path("groupName").asString());
        assertEquals(1_800_000_003_000L, robin.path("createdMs").asLong());
        assertTrue(robin.path("combatLevel").asInt() > 0, robin.toString());
        assertTrue(robin.path("online").isNull(), robin.toString());
        assertEquals("10.4.4.3", robin.path("lastIp").asString(), "an Admin's");

        assertEquals(List.of("Sparrow"), names(read("/api/staff/characters?realm=radium&q=sP", mod, 200).path("characters"), "account"));
        assertEquals("not_found", read("/api/staff/characters?realm=nowhere", mod, 404).path("error").asString());
        assertEquals("rules", read("/api/staff/characters", mod, 400).path("error").asString());
        assertEquals("rules", read("/api/staff/characters?realm=radium&cursor=AAAA", mod, 400).path("error").asString());

        f.query("INSERT INTO user_logins (user_id, provider, subject, username, display_name, linked_ms, last_used_ms) SELECT a.user_id,"
                + " 'discord', 'subject-' || a.username, lower(a.username) || '_dc', a.username || ' D', v.at, v.at + 5 FROM (VALUES ('Wren', 1000),"
                + " ('Sparrow', 2000), ('Finch', 3000), ('Robin', 3000)) v(name, at) JOIN accounts a ON a.username = v.name RETURNING id");
        List<String> logins = new ArrayList<>();
        cursor = null;
        do {
            JsonNode page = read("/api/staff/logins?limit=3" + (cursor == null ? "" : "&cursor=" + cursor), mod, 200);
            assertFalse(page.toString().contains("subject"), "no provider's subject: " + page);
            page.path("logins").forEach(l -> logins.add(l.path("username").asString()));
            cursor = page.path("cursor").isNull() ? null : page.path("cursor").asString();
        } while (cursor != null);
        assertEquals(List.of("Heron", "Kestrel", "robin_dc", "finch_dc", "sparrow_dc", "wren_dc"), logins,
                "newest linked first, the later row first: the staff's own, linked at their sign-ins, first of all");
        JsonNode wren = read("/api/staff/logins?q=WREN", mod, 200).path("logins");
        assertEquals(1, wren.size(), wren.toString());
        assertEquals("discord", wren.path(0).path("provider").asString());
        assertEquals("Wren D", wren.path(0).path("displayName").asString());
        assertEquals(handle("Wren"), wren.path(0).path("user").asString());
        assertEquals("Wren", wren.path(0).path("label").asString());
        assertEquals(1000, wren.path(0).path("linkedMs").asLong());
        assertEquals(1005, wren.path(0).path("lastUsedMs").asLong());
        f.query("UPDATE users SET label = 'Chaffinch' WHERE id = (SELECT user_id FROM accounts WHERE username = 'Finch') RETURNING id");
        assertEquals(List.of("finch_dc"), names(read("/api/staff/logins?q=chaff", mod, 200).path("logins"), "username"), "by its user's label");
    }

    private static List<String> names(JsonNode rows, String field) {
        List<String> out = new ArrayList<>();
        rows.forEach(r -> out.add(r.path(field).asString()));
        return out;
    }

    /** The audit: a Moderator's own rows alone and no other issuer; an Admin's everyone's, by issuer and action. */
    @Test
    void theAuditIsOnesOwnBelowAdmin() throws Exception {
        f = new WebFixture(dir);
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.start();
        String mod = cookie("Kestrel");
        String admin = cookie("Heron");
        read("/api/staff/characters?realm=radium&q=Wr", mod, 200);
        read("/api/staff/characters?realm=radium&q=Wr", admin, 200);
        JsonNode own = read("/api/staff/actions?action=staff_read", mod, 200);
        assertTrue(own.path("actions").size() > 0);
        own.path("actions").forEach(a -> assertEquals("Kestrel", a.path("issuer").asString(), a.toString()));
        assertEquals("forbidden", read("/api/staff/actions?issuer=Heron", mod, 403).path("error").asString());
        JsonNode everyone = read("/api/staff/actions?action=staff_read&issuer=Kestrel", admin, 200);
        assertTrue(everyone.path("actions").size() > 0);
        everyone.path("actions").forEach(a -> assertEquals("Kestrel", a.path("issuer").asString(), a.toString()));
        long now = System.currentTimeMillis();
        assertEquals(0, read("/api/staff/actions?from=" + (now + 3_600_000), admin, 200).path("actions").size());
        assertEquals("rules", read("/api/staff/actions?from=yesterday", admin, 400).path("error").asString());

        String wrenId = f.query("SELECT user_id FROM accounts WHERE username = 'Wren'").getFirst();
        f.query("INSERT INTO staff_actions (world, issuer, issuer_user_id, action, detail) SELECT 0, 'Heron', user_id, 'user_lookup',"
                + " '{\"read\": \"users\", \"by\": \"id\", \"q\": \"" + wrenId + "\", \"found\": [" + wrenId + "]}'::jsonb FROM accounts WHERE username = 'Heron' RETURNING id");
        JsonNode lookup = read("/api/staff/actions?action=user_lookup&issuer=Heron", admin, 200).path("actions").path(0).path("detail");
        assertEquals(handle("Wren"), lookup.path("q").asString(), "a lookup by id shows the user's handle: " + lookup);
        assertEquals("handle", lookup.path("by").asString());
        assertEquals(handle("Wren"), lookup.path("found").path(0).asString(), "the found ids show as handles: " + lookup);
        assertEquals(1, lookup.path("found").size());

        JsonNode either = read("/api/staff/actions?action=user_lookup&action=" + URLEncoder.encode("staff_read", StandardCharsets.UTF_8)
                + "&issuer=Heron", admin, 200).path("actions");
        List<String> seen = new ArrayList<>();
        either.forEach(r -> seen.add(r.path("action").asString()));
        assertTrue(seen.contains("user_lookup") && seen.contains("staff_read") && seen.stream().allMatch(s -> s.equals("user_lookup")
                || s.equals("staff_read")), "a row of either action: " + seen);
        f.query("INSERT INTO staff_actions (world, issuer, issuer_user_id, action, detail) SELECT 0, 'Heron', user_id, 'a,b', '{}'::jsonb"
                + " FROM accounts WHERE username = 'Heron' RETURNING id");
        assertEquals(1, read("/api/staff/actions?action=" + URLEncoder.encode("a,b", StandardCharsets.UTF_8), admin, 200).path("actions").size(),
                "a value is never split");
        List<String> kinds = new ArrayList<>();
        read("/api/staff/actions/kinds", admin, 200).path("actions").forEach(k -> kinds.add(k.path("action").asString()));
        assertTrue(kinds.containsAll(List.of("a,b", "staff_read", "user_lookup")), "every action the audit holds: " + kinds);
        assertEquals(kinds.stream().sorted().distinct().count(), kinds.size(), "each once: " + kinds);
        List<String> modKinds = new ArrayList<>();
        read("/api/staff/actions/kinds", mod, 200).path("actions").forEach(k -> modKinds.add(k.path("action").asString()));
        assertFalse(modKinds.contains("user_lookup"), "a Moderator's own rows' actions alone: " + modKinds);

        String bad = read("/api/staff/actions?cursor=AAAA", admin, 400).toString();
        assertFalse(bad.matches(".*\\d.*"), "a refused cursor's answer echoes none of it: " + bad);
    }

    /**
     * The audit's rows as the page reads them: real actions until the routine ones (views, website sessions) are asked
     * for; an edit's before and its after, and its line from them; a group's change with the group it replaced; who did it
     * as a person or a labelled system actor; no request's or session's id; and a website sign-in's address kept from a
     * staff member who may not see addresses, their own row's too, and given to one who may.
     */
    @Test
    void theAuditWordsItsRowsAndKeepsAddressesFromThoseWhoMayNotSeeThem() throws Exception {
        f = new WebFixture(dir);
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.start();
        String mod = cookie("Kestrel");
        String admin = cookie("Heron");
        read("/api/staff/characters?realm=radium&q=Wr", mod, 200);
        f.query("INSERT INTO staff_actions (world, account_id, issuer, issuer_user_id, action, detail) SELECT 0, w.id, 'Heron', h.user_id,"
                + " 'staff_edit', jsonb_build_object('request', gen_random_uuid(), 'realm', 'radium', 'op', '{\"kind\": \"stat\", \"skill\": 2,"
                + " \"current\": 120, \"max\": 120}'::jsonb, 'before', '{\"current\": 99, \"max\": 99, \"xp\": 1}'::jsonb, 'after',"
                + " '{\"current\": 120, \"max\": 120, \"xp\": 2}'::jsonb, 'result', 'set Strength to 120/120')"
                + " FROM accounts w, accounts h WHERE w.username = 'Wren' AND h.username = 'Heron' RETURNING 1");

        JsonNode real = read("/api/staff/actions", admin, 200).path("actions");
        List<String> actions = new ArrayList<>();
        real.forEach(r -> actions.add(r.path("action").asString()));
        assertTrue(actions.contains("staff_edit") && actions.contains("setgroup"), "the real actions: " + actions);
        assertFalse(actions.contains("staff_read") || actions.contains("map_session"), "no view or sign-in until asked for: " + actions);
        List<String> all = new ArrayList<>();
        read("/api/staff/actions?routine=true", admin, 200).path("actions").forEach(r -> all.add(r.path("action").asString()));
        assertTrue(all.contains("staff_read") && all.contains("map_session") && all.contains("staff_edit"), "with the routine ones: " + all);

        JsonNode edit = read("/api/staff/actions?action=staff_edit", admin, 200).path("actions").path(0);
        assertEquals(99, edit.path("detail").path("before").path("max").asInt(), "the edit's before: " + edit);
        assertEquals(120, edit.path("detail").path("after").path("max").asInt(), edit.toString());
        assertFalse(edit.path("detail").has("request"), "no request id: " + edit);
        assertEquals("set Strength 99 → 120", edit.path("line").asString());
        assertEquals("Character edit", edit.path("label").asString());
        assertEquals("Heron", edit.path("by").asString());

        JsonNode group = read("/api/staff/actions?action=setgroup", admin, 200).path("actions").path(0);
        assertEquals(10, group.path("detail").path("from_rank").asInt(), "the group it replaced: " + group);
        assertEquals("User → Admin", group.path("line").asString());
        assertEquals("Operator (box CLI)", group.path("by").asString());
        assertEquals("Group change", group.path("label").asString());

        String peer = f.query("SELECT detail ->> 'peer' FROM staff_actions WHERE action = 'map_session' AND issuer = 'Kestrel' LIMIT 1").getFirst();
        assertNotNull(peer);
        for (String path : List.of("/api/staff/actions?action=map_session", "/api/staff/actions?routine=true")) {
            JsonNode own = read(path, mod, 200);
            assertTrue(own.path("actions").size() > 0, path);
            assertFalse(own.toString().contains(peer), "a Moderator sees no address, their own sign-in's either: " + own);
            own.path("actions").forEach(r -> {
                assertFalse(r.path("detail").has("peer") || r.path("detail").has("session"), r.toString());
                assertFalse(r.path("line").asString().isEmpty(), r.toString());
            });
        }
        JsonNode signIn = read("/api/staff/actions?action=map_session&issuer=Kestrel", admin, 200).path("actions").path(0);
        assertEquals(peer, signIn.path("detail").path("peer").asString(), "an Admin sees the address: " + signIn);
        assertEquals("signed in", signIn.path("line").asString());
        assertEquals("Website session", signIn.path("label").asString());

        JsonNode kinds = read("/api/staff/actions/kinds", admin, 200).path("actions");
        Map<String, JsonNode> byAction = new LinkedHashMap<>();
        kinds.forEach(k -> byAction.put(k.path("action").asString(), k));
        assertTrue(byAction.get("map_session").path("routine").asBoolean());
        assertFalse(byAction.get("staff_edit").path("routine").asBoolean());
        assertEquals("Character edit", byAction.get("staff_edit").path("label").asString());
    }
}
