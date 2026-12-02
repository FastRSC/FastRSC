package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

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

    /** A stored character of {@code account} in the fixture's realm, offline, last seen an hour ago. */
    static void character(WebFixture f, String account) throws Exception {
        try (java.sql.Connection c = f.operator.deployment().db().connection()) {
            int realm = (int) HomeDemoHost.one(c, "SELECT id FROM realms WHERE name = 'authentic'");
            HomeDemoHost.character(c, account, "authentic", realm, 18, 30, new java.util.Random(1), 1, false,
                    System.currentTimeMillis() - 3_600_000, null, 0);
            c.commit();
        }
    }

    private String cookie(String name) throws Exception {
        return WebFixture.cookie(WebFixture.token(f.login(name)));
    }

    private JsonNode me(String name) throws Exception {
        HttpResponse<String> r = f.get("/api/me", "Cookie", cookie(name));
        assertEquals(200, r.statusCode(), r.body());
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
        return WebFixture.MAPPER.readTree(r.body());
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
        String wrenUser = f.query("SELECT user_id FROM accounts WHERE username = 'Wren'").getFirst();
        Map<String, String> asked = Map.of(
                "/api/staff/search", "/api/staff/search?q=Wr",
                "/api/staff/players", "/api/staff/players?account=wren",
                "/api/staff/players/activity", "/api/staff/players/activity?user=" + wrenUser,
                "/api/staff/players/sessions", "/api/staff/players/sessions?user=" + wrenUser,
                "/api/staff/accounts/{name}/characters/{realm}", "/api/staff/accounts/Wren/characters/authentic",
                "/api/staff/actions", "/api/staff/actions",
                "/api/staff/ips", "/api/staff/ips",
                "/api/staff/logs", "/api/staff/logs",
                "/api/staff/reports", "/api/staff/reports",
                "/api/staff/reports/{id}", "/api/staff/reports/1");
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
            read(path, StaffRules.DEFAULT.minGroup(needs) < StaffRules.MOD ? superMod : mod, 200);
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
        long user = Long.parseLong(f.query("SELECT user_id FROM accounts WHERE username = 'Sparrow'").getFirst());

        JsonNode p = read("/api/staff/players?account=SPARROW", mod, 200);
        assertEquals(user, p.path("id").asLong());
        assertEquals("Sparrow", p.path("accounts").path(0).path("name").asString());
        assertFalse(p.toString().contains("10.4.4.4"), "no address for a Moderator: " + p);
        assertTrue(p.path("accounts").path(0).path("characters").path(0).path("x").isNumber(), "the tile for a Moderator");
        assertEquals(List.of(String.valueOf(user)), f.query("SELECT user_id FROM staff_actions WHERE action = 'staff_read'"
                + " ORDER BY id DESC LIMIT 1"), "the row names the user looked at");
        assertEquals(p, read("/api/staff/players?user=" + user, mod, 200), "by the user's id alike");
        assertEquals("10.4.4.4", read("/api/staff/players?user=" + user, admin, 200).path("accounts").path(0).path("creationIp").asString());

        JsonNode found = read("/api/staff/search?q=" + URLEncoder.encode("10.4.4.4", StandardCharsets.UTF_8), admin, 200);
        assertEquals("Sparrow", found.path("accounts").path(0).path("name").asString(), found.toString());
        assertEquals(0, read("/api/staff/search?q=10.4.4.4", mod, 200).path("accounts").size(), "no search by address below Admin");

        assertEquals("rules", read("/api/staff/players", mod, 400).path("error").asString());
        assertEquals("rules", read("/api/staff/players?user=x", mod, 400).path("error").asString());
        assertEquals("not_found", read("/api/staff/players?user=999999", mod, 404).path("error").asString());
        assertEquals("rules", read("/api/staff/search", mod, 400).path("error").asString());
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
            long user = Long.parseLong(f.query("SELECT user_id FROM accounts WHERE username = 'Sparrow'").getFirst());
            read("/api/staff/search?q=Sp", admin, 200);
            read("/api/staff/players?user=" + user, admin, 200);

            HttpResponse<String> refused = f.send("PUT", "/api/staff/users/" + user + "/rank", "{\"rank\":3}", "Cookie", mod);
            assertEquals(403, refused.statusCode(), refused.body());
            HttpResponse<String> unproved = f.send("PUT", "/api/staff/users/" + user + "/rank", "{\"rank\":3}", "Cookie", admin);
            assertEquals(403, unproved.statusCode(), unproved.body());
            assertEquals("step_up", WebFixture.MAPPER.readTree(unproved.body()).path("error").asString(), "a password login's session");
            f.stepUp("Heron");
            HttpResponse<String> above = f.send("PUT", "/api/staff/users/" + user + "/rank", "{\"rank\":1}", "Cookie", admin);
            assertEquals(403, above.statusCode(), "not to the Admin's own rank: " + above.body());
            HttpResponse<String> set = f.send("PUT", "/api/staff/users/" + user + "/rank", "{\"rank\":3}", "Cookie", admin);
            assertEquals(200, set.statusCode(), set.body());
            JsonNode r = WebFixture.MAPPER.readTree(set.body());
            assertEquals(3, r.path("rank").asInt());
            assertEquals("Moderator", r.path("groupName").asString());
            assertEquals(10, r.path("before").asInt());
            assertEquals(List.of("3"), f.query("SELECT rank FROM users WHERE id = " + user));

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
            long user = Long.parseLong(f.query("SELECT user_id FROM accounts WHERE username = 'Sparrow'").getFirst());
            String ban = "/api/staff/users/" + user + "/ban";
            String mute = "/api/staff/users/" + user + "/mute";

            assertEquals(403, f.send("PUT", ban, "{\"minutes\":60}", "Cookie", player).statusCode());
            assertEquals(400, f.send("PUT", ban, "{}", "Cookie", mod).statusCode());
            HttpResponse<String> banned = f.send("PUT", ban, "{\"minutes\":60,\"reason\":\"spam\"}", "Cookie", mod);
            assertEquals(200, banned.statusCode(), banned.body());
            long until = WebFixture.MAPPER.readTree(banned.body()).path("bannedUntil").asLong();
            assertEquals(List.of(String.valueOf(until)), f.query("SELECT banned_until_ms FROM users WHERE id = " + user));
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
            HttpResponse<String> related = f.send("PUT", "/api/staff/users/" + user + "/mute-related", "{\"minutes\":30,\"users\":[" + user + "]}",
                    "Cookie", mod);
            assertEquals(200, related.statusCode(), related.body());
            assertEquals("Sparrow was a webclient-only player.", WebFixture.MAPPER.readTree(related.body()).path("message").asString(),
                    "no character, so no address: muted alone");
            HttpResponse<String> preview = f.send("PUT", "/api/staff/users/" + user + "/mute-related", "{\"minutes\":30,\"preview\":true}",
                    "Cookie", mod);
            assertEquals(200, preview.statusCode(), preview.body());
            assertEquals("[\"Sparrow\"]", WebFixture.MAPPER.readTree(preview.body()).path("affected").toString(), "a preview, posted nowhere");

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

    /** The audit: a Moderator's own rows alone and no other issuer; an Admin's everyone's, by issuer and action. */
    @Test
    void theAuditIsOnesOwnBelowAdmin() throws Exception {
        f = new WebFixture(dir);
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.start();
        String mod = cookie("Kestrel");
        String admin = cookie("Heron");
        read("/api/staff/search?q=Wr", mod, 200);
        read("/api/staff/search?q=Wr", admin, 200);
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
    }
}
