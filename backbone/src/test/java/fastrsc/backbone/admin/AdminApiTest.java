package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.importer.Exports;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Passwords;
import fastrsc.server.persist.CharacterRow;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.bouncycastle.openpgp.PGPKeyPair;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The admin API end to end over HTTP, on an embedded Postgres: every endpoint, its refusals and its secret. */
class AdminApiTest {

    private static final String SECRET = "0123456789abcdef0123456789abcdef-test";

    @TempDir
    Path dir;
    private Deployment deployment;
    private PGPKeyPair key;
    private AdminApi api;
    private final List<String> log = new ArrayList<>();
    private final HttpClient http = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();

    @BeforeEach
    void up() throws Exception {
        deployment = Fixtures.pg(Pg.fresh(), "admin api test", Endpoint.Mode.STEPPED);
        key = Exports.key();
        Accounts accounts = AccountsTest.accounts(deployment, key, dir);
        api = AdminApi.start(accounts, new AdminApi.Settings(new InetSocketAddress("127.0.0.1", 0), SECRET.getBytes(StandardCharsets.UTF_8),
                1 << 20, dir), line -> {
                    synchronized (log) {
                        log.add(line);
                    }
                });
    }

    @AfterEach
    void down() {
        api.close();
        deployment.close();
    }

    private record Got(int status, String body) {}

    private Got call(String method, String path, String json) throws Exception {
        return call(method, path, json == null ? HttpRequest.BodyPublishers.noBody() : HttpRequest.BodyPublishers.ofString(json), SECRET,
                "application/json");
    }

    private Got call(String method, String path, HttpRequest.BodyPublisher body, String secret, String type) throws Exception {
        HttpRequest.Builder b = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + api.address().getPort() + path))
                .method(method, body).header("Content-Type", type);
        if (secret != null) {
            b.header("Authorization", "Bearer " + secret);
        }
        HttpResponse<String> r = http.send(b.build(), HttpResponse.BodyHandlers.ofString());
        return new Got(r.statusCode(), r.body());
    }

    /**
     * With {@code admin.map_player_logins} on, every account's name and password log in to the world map, a player's
     * as no staff member's; a banned account's, a wrong password and a name no account has are still refused alike, and
     * a session is valid while its account is not banned, staff or not. Off, a player's login is refused as before.
     */
    @Test
    void with_player_logins_on_every_account_logs_in_to_the_map() throws Exception {
        assertEquals(201, call("POST", "/v1/accounts", "{\"name\":\"Kestrel\",\"password\":\"hunter22\"}").status());
        assertEquals(201, call("POST", "/v1/accounts", "{\"name\":\"Plain Joe\",\"password\":\"hunter22\"}").status());
        assertEquals(201, call("POST", "/v1/accounts", "{\"name\":\"Banned Bob\",\"password\":\"hunter22\"}").status());
        assertEquals(200, call("PUT", "/v1/accounts/" + enc("Kestrel") + "/group", "{\"group\":\"Moderator\"}").status());
        assertEquals(201, call("POST", "/v1/accounts/" + enc("Banned Bob") + "/bans", "{\"minutes\":5}").status());
        String joe = "{\"name\":\"plain joe\",\"password\":\"hunter22\",\"peer\":\"10.0.0.8\"}";
        Got off = call("POST", "/v1/map-sessions", joe);
        assertEquals(403, off.status(), "off by default: a player is refused");
        assertEquals(Map.of("error", "denied", "message", "not a staff member's name and password"), obj(off));

        api.close();
        api = AdminApi.start(AccountsTest.accounts(deployment, key, dir), new AdminApi.Settings(new InetSocketAddress("127.0.0.1", 0),
                SECRET.getBytes(StandardCharsets.UTF_8), 1 << 20, dir, true), line -> {});
        Got in = call("POST", "/v1/map-sessions", joe);
        assertEquals(201, in.status(), in.body());
        assertEquals("Plain Joe", obj(in).get("username"));
        assertEquals(false, obj(in).get("staff"));
        assertEquals(List.of("Plain Joe"), obj(in).get("characters"));
        String session = (String) obj(in).get("session");
        Got state = call("GET", "/v1/map-sessions/" + session, null);
        assertEquals(true, obj(state).get("valid"));
        assertEquals(false, obj(state).get("staff"));
        Got mod = call("POST", "/v1/map-sessions", "{\"name\":\"Kestrel\",\"password\":\"hunter22\",\"peer\":\"p\"}");
        assertEquals(true, obj(mod).get("staff"), "a moderator is staff still");
        String modSession = (String) obj(mod).get("session");
        assertEquals(200, call("PUT", "/v1/accounts/" + enc("Kestrel") + "/group", "{\"group\":10}").status());
        Got demoted = call("GET", "/v1/map-sessions/" + modSession, null);
        assertEquals(List.of(false, false), List.of(obj(demoted).get("valid"), obj(demoted).get("staff")),
                "a demoted moderator's session ends, so the next login is a player's");
        String player = (String) obj(call("POST", "/v1/map-sessions", "{\"name\":\"Kestrel\",\"password\":\"hunter22\",\"peer\":\"p\"}"))
                .get("session");
        assertEquals(true, obj(call("GET", "/v1/map-sessions/" + player, null)).get("valid"), "and the player's login holds");

        Got bob = call("POST", "/v1/map-sessions", "{\"name\":\"Banned Bob\",\"password\":\"hunter22\",\"peer\":\"p\"}");
        assertEquals(201, bob.status(), "a banned player logs in to the website, to see why: " + bob.body());
        for (String body : new String[] {"{\"name\":\"Plain Joe\",\"password\":\"wrong1\",\"peer\":\"p\"}",
                "{\"name\":\"Nobody Here\",\"password\":\"hunter22\",\"peer\":\"p\"}"}) {
            Got refused = call("POST", "/v1/map-sessions", body);
            assertEquals(403, refused.status(), body);
            assertEquals(Map.of("error", "denied", "message", "not a staff member's name and password"), obj(refused), body);
        }
        assertEquals(201, call("POST", "/v1/accounts/" + enc("Plain Joe") + "/bans", "{\"minutes\":5}").status());
        assertEquals(true, obj(call("GET", "/v1/map-sessions/" + session, null)).get("valid"), "a banned player's session holds");

        api.close();
        api = AdminApi.start(AccountsTest.accounts(deployment, key, dir), new AdminApi.Settings(new InetSocketAddress("127.0.0.1", 0),
                SECRET.getBytes(StandardCharsets.UTF_8), 1 << 20, dir), line -> {});
        assertEquals(false, obj(call("GET", "/v1/map-sessions/" + player, null)).get("valid"),
                "with the switch off again, a player's session is not valid");
    }

    /** The switch reads true or false, and is on unless set: the website's login is every account's. */
    @Test
    void the_player_logins_switch_is_on_unless_set(@TempDir Path conf) throws Exception {
        java.nio.file.Files.writeString(conf.resolve("secret"), SECRET + "\n");
        Properties p = new Properties();
        p.setProperty("admin.secret_file", "secret");
        assertEquals(true, AdminApi.Settings.of(p, conf).mapPlayerLogins());
        p.setProperty("admin.map_player_logins", "false");
        assertEquals(false, AdminApi.Settings.of(p, conf).mapPlayerLogins());
        p.setProperty("admin.map_player_logins", "yes");
        assertThrows(IllegalArgumentException.class, () -> AdminApi.Settings.of(p, conf));
    }

    private static String enc(String name) {
        return URLEncoder.encode(name, StandardCharsets.UTF_8).replace("+", "%20");
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> obj(Got g) {
        return (Map<String, Object>) Json.read(g.body());
    }

    /** No request is answered without the shared secret, compared whole. */
    @Test
    void every_request_needs_the_secret() throws Exception {
        for (String secret : new String[] {null, "", SECRET + "x", SECRET.substring(1)}) {
            Got g = call("GET", "/v1/health", HttpRequest.BodyPublishers.noBody(), secret, "application/json");
            assertEquals(401, g.status(), String.valueOf(secret));
            assertEquals("unauthorized", obj(g).get("error"));
        }
        Got g = call("POST", "/v1/accounts", HttpRequest.BodyPublishers.ofString("{\"name\":\"Bob\",\"password\":\"hunter22\"}"), null,
                "application/json");
        assertEquals(401, g.status());
        assertEquals(404, call("GET", "/v1/accounts/Bob", null).status(), "nothing was made");
        assertEquals(200, call("GET", "/v1/health", null).status());
    }

    /** The server refuses to start without a secret, and binds to the loopback address unless told otherwise. */
    @Test
    void it_will_not_start_without_a_secret() throws Exception {
        Properties p = new Properties();
        assertTrue(assertThrows(IllegalArgumentException.class, () -> AdminApi.Settings.of(p, dir)).getMessage()
                .contains("does not start without a shared secret"));
        p.setProperty("admin.secret_file", "missing");
        assertThrows(IllegalArgumentException.class, () -> AdminApi.Settings.of(p, dir));
        Files.writeString(dir.resolve("short"), "tooshort\n");
        p.setProperty("admin.secret_file", "short");
        assertTrue(assertThrows(IllegalArgumentException.class, () -> AdminApi.Settings.of(p, dir)).getMessage().contains("under 32"));
        Files.writeString(dir.resolve("secret"), SECRET + "\nsecond line ignored\n");
        p.setProperty("admin.secret_file", "secret");
        AdminApi.Settings s = AdminApi.Settings.of(p, dir);
        assertTrue(s.bind().getAddress().isLoopbackAddress(), s.bind().toString());
        assertEquals(43480, s.bind().getPort());
        assertEquals(SECRET, new String(s.secret(), StandardCharsets.UTF_8));
        assertThrows(IllegalArgumentException.class, () -> AdminApi.start(AccountsTest.accounts(deployment, key, dir),
                new AdminApi.Settings(new InetSocketAddress("127.0.0.1", 0), new byte[0], 1, dir), line -> {}));
    }

    /**
     * A name only an Admin gives is refused 422 to the name check, a create and a rename unless the body says the operator
     * or an Admin gives it ("adminOnly"), whatever its case.
     * A deliberate deviation (design §2, D-admin-only-names).
     */
    @Test
    void a_name_only_an_admin_gives_takes_admin_only() throws Exception {
        assertEquals(false, obj(call("GET", "/v1/names/Shar", null)).get("available"));
        for (String name : List.of("shar", "Shar", "SHAR")) {
            Got refused = call("POST", "/v1/accounts", "{\"name\":\"" + name + "\",\"password\":\"hunter22\"}");
            assertEquals(422, refused.status(), refused.body());
            assertEquals("rules", obj(refused).get("error"));
        }
        assertEquals(422, call("POST", "/v1/accounts", "{\"name\":\"Shar\",\"password\":\"hunter22\",\"adminOnly\":false}").status());
        assertEquals(400, call("POST", "/v1/accounts", "{\"name\":\"Shar\",\"password\":\"hunter22\",\"adminOnly\":\"yes\"}").status());
        assertEquals(201, call("POST", "/v1/accounts", "{\"name\":\"Bob\",\"password\":\"hunter22\"}").status());
        Got rename = call("POST", "/v1/accounts/Bob/rename", "{\"newName\":\"sHaR\",\"by\":\"Mod Jane\"}");
        assertEquals(422, rename.status(), rename.body());
        Got renamed = call("POST", "/v1/accounts/Bob/rename", "{\"newName\":\"Shar\",\"adminOnly\":true}");
        assertEquals(200, renamed.status(), renamed.body());
        assertEquals("Shar", obj(renamed).get("to"));
        Got made = call("POST", "/v1/accounts", "{\"name\":\"SHAR\",\"password\":\"hunter22\",\"adminOnly\":true}");
        assertEquals(409, made.status(), "the name is the renamed account's: " + made.body());
    }

    /** Each account endpoint over HTTP, as the website would call it, and what the deployment holds after. */
    @Test
    void the_account_endpoints() throws Exception {
        assertEquals(true, obj(call("GET", "/v1/names/Bob", null)).get("available"));
        Got made = call("POST", "/v1/accounts", "{\"name\":\"Bob\",\"password\":\"hunter22\",\"creationIp\":\"10.0.0.9\"}");
        assertEquals(201, made.status(), made.body());
        assertEquals("Bob", obj(made).get("username"));
        assertEquals("10.0.0.9", obj(made).get("creationIp"));
        Got taken = call("GET", "/v1/names/BOB", null);
        assertEquals(false, obj(taken).get("available"));
        assertEquals("BOB is taken", obj(taken).get("reason"));
        assertEquals("Mod Bob is not allowed", obj(call("GET", "/v1/names/" + enc("Mod Bob"), null)).get("reason"));
        Got again = call("POST", "/v1/accounts", "{\"name\":\"bob\",\"password\":\"hunter22\"}");
        assertEquals(409, again.status());
        assertEquals("taken", obj(again).get("error"));
        Got reserved = call("POST", "/v1/accounts", "{\"name\":\"Mod Bob\",\"password\":\"hunter22\"}");
        assertEquals(422, reserved.status());
        assertEquals("rules", obj(reserved).get("error"));
        assertEquals(400, call("POST", "/v1/accounts", "{\"name\":\"Bob\"}").status());
        assertEquals(400, call("POST", "/v1/accounts", "{not json").status());
        assertEquals(400, call("POST", "/v1/accounts", "[]").status());

        assertEquals(204, call("PUT", "/v1/accounts/bob/password", "{\"password\":\"newpass1\"}").status());
        WorldNode node = deployment.register(1, "One", Fixtures.AUTHENTIC, false);
        try (PgCharacterStore store = new PgCharacterStore(node, Fixtures.defaults(), 1)) {
            var login = store.loginData("Bob").join().orElseThrow();
            assertTrue(Passwords.check("newpass1", login.salt(), login.password()));
            CharacterRow row = store.claim(store.load("Bob").join().orElseThrow()).join().orElseThrow();
            assertEquals(204, call("PUT", "/v1/accounts/Bob/password", "{\"password\":\"newpass2\"}").status(),
                    "a password is made whoever is online");
            Got parked = call("POST", "/v1/accounts/Bob/rename", "{\"newName\":\"Bobby\"}");
            assertEquals(200, parked.status(), parked.body());
            assertEquals(true, obj(parked).get("atLogout"), "a rename of a player online waits for its logout: " + parked.body());
            Got held = call("PUT", "/v1/accounts/Bob/group", "{\"group\":8}");
            assertEquals(200, held.status(), "the group is the account's, made whoever is online: " + held.body());
            assertEquals(8L, obj(held).get("group"));
            assertEquals(10L, obj(held).get("before"));
            @SuppressWarnings("unchecked")
            Map<String, Object> session = (Map<String, Object>) obj(call("GET", "/v1/accounts/Bob", null)).get("session");
            assertEquals(1L, session.get("world"));
            store.release(row.id()).join();
        } finally {
            node.close();
        }
        Got group = call("PUT", "/v1/accounts/Bob/group", "{\"group\":\"Moderator\"}");
        assertEquals(200, group.status(), group.body());
        assertEquals(3L, obj(group).get("group"));
        assertEquals(8L, obj(group).get("before"));
        assertEquals(422, call("PUT", "/v1/accounts/Bob/group", "{\"group\":0}").status());
        assertEquals(200, call("PUT", "/v1/accounts/Bob/group", "{\"group\":0,\"owner\":true}").status());
        Got realm = call("PUT", "/v1/accounts/Bob/group", "{\"realm\":\"authentic\",\"group\":3}");
        assertEquals(422, realm.status(), "a realm named is refused, not widened to every realm");
        assertEquals("rules", obj(realm).get("error"));

        Got ban = call("POST", "/v1/accounts/Bob/bans", "{\"minutes\":-1,\"by\":\"website\"}");
        assertEquals(201, ban.status(), ban.body());
        assertEquals(Map.of("until", -1L), obj(ban));
        assertEquals(201, call("POST", "/v1/accounts/Bob/bans", "{\"minutes\":5}").status());
        assertEquals(422, call("POST", "/v1/accounts/Bob/bans", "{\"minutes\":0}").status());
        assertEquals(400, call("POST", "/v1/accounts/Bob/bans", "{\"minutes\":\"5\"}").status());
        assertEquals(422, call("POST", "/v1/accounts/Bob/bans", "{\"minutes\":5,\"realm\":\"cabbage\"}").status());
        assertEquals(422, call("DELETE", "/v1/accounts/Bob/bans?realm=cabbage", null).status());
        assertEquals(Map.of("lifted", 1L), obj(call("DELETE", "/v1/accounts/Bob/bans", null)));
        assertEquals(Map.of("lifted", 0L), obj(call("DELETE", "/v1/accounts/Bob/bans", null)));

        Got mute = call("PUT", "/v1/accounts/Bob/mute", "{\"minutes\":-1,\"globalChatOnly\":true}");
        assertEquals(200, mute.status(), mute.body());
        assertEquals("{\"until\":-1,\"globalChatOnly\":true}", mute.body());
        assertEquals(422, call("PUT", "/v1/accounts/Bob/mute", "{\"minutes\":5,\"realm\":\"authentic\"}").status());

        Got renamed = call("POST", "/v1/accounts/Bob/rename", "{\"newName\":\"Robert\",\"reason\":\"asked\"}");
        assertEquals(200, renamed.status(), renamed.body());
        assertEquals("Bob", obj(renamed).get("formerName"));
        assertEquals(422, call("POST", "/v1/accounts/Robert/rename", "{\"newName\":\"Mod Robert\"}").status());
        Got lookup = call("GET", "/v1/accounts/robert", null);
        assertEquals(200, lookup.status());
        assertEquals("Robert", obj(lookup).get("username"));
        assertTrue(lookup.body().contains("\"group\":0,\"groupName\":\"Owner\",\"bannedUntil\":0,\"muteExpires\":0,\"globalMute\":-1"),
                lookup.body());
        assertTrue(lookup.body().contains("\"changedBy\":\"admin-api\""), lookup.body());
        assertEquals(404, call("GET", "/v1/accounts/Bob", null).status());
        assertEquals(405, call("DELETE", "/v1/accounts/Robert", null).status());
        assertEquals(404, call("GET", "/v1/nothing", null).status());
        synchronized (log) {
            assertTrue(log.contains("admin API: PUT /v1/accounts/Bob/password 204"), log.toString());
            assertTrue(log.stream().noneMatch(l -> l.contains("newpass1") || l.contains("newpass2") || l.contains("hunter22")), log.toString());
        }
    }

    /**
     * A world map login: a moderator's name and password start a session, written as a staff row with its end; a
     * player's, a wrong password, a banned moderator's and a name no account has are all refused alike.
     */
    @Test
    void a_staff_member_logs_in_to_the_map() throws Exception {
        assertEquals(201, call("POST", "/v1/accounts", "{\"name\":\"Kestrel\",\"password\":\"hunter22\"}").status());
        assertEquals(201, call("POST", "/v1/accounts", "{\"name\":\"Plain Joe\",\"password\":\"hunter22\"}").status());
        assertEquals(200, call("PUT", "/v1/accounts/" + enc("Kestrel") + "/group", "{\"group\":\"Moderator\"}").status());
        assertEquals(200, call("PUT", "/v1/accounts/" + enc("Plain Joe") + "/group", "{\"group\":\"Player Moderator\"}").status());

        Got in = call("POST", "/v1/map-sessions", "{\"name\":\"kestrel\",\"password\":\" hunter22 \",\"peer\":\"10.0.0.7\"}");
        assertEquals(201, in.status(), in.body());
        assertEquals("Kestrel", obj(in).get("username"));
        assertEquals(3L, obj(in).get("group"));
        assertEquals("Moderator", obj(in).get("groupName"));
        assertEquals(true, obj(in).get("staff"));
        assertEquals(
                List.of("account", "audit_own", "ban", "character", "history", "kick", "logs_chat", "logs_play", "manage_filter", "mute",
                        "reports", "search", "sessions", "worlds"),
                obj(in).get("capabilities"),
                "a Moderator's, by the rules: no private messages, no addresses");
        assertEquals(List.of("Kestrel"), obj(in).get("characters"), "the account's own character, in every realm");
        String session = (String) obj(in).get("session");
        assertEquals(32, session.length(), session);

        Got pmod = call("POST", "/v1/map-sessions", "{\"name\":\"Plain Joe\",\"password\":\"hunter22\",\"peer\":\"p\"}");
        assertEquals(201, pmod.status(), "a Player Moderator holds staff capabilities, and logs in as staff: " + pmod.body());
        assertEquals(true, obj(pmod).get("staff"));
        for (String body : new String[] {"{\"name\":\"Kestrel\",\"password\":\"wrong1\",\"peer\":\"p\"}",
                "{\"name\":\"Nobody Here\",\"password\":\"hunter22\",\"peer\":\"p\"}"}) {
            Got refused = call("POST", "/v1/map-sessions", body);
            assertEquals(403, refused.status(), body);
            assertEquals(Map.of("error", "denied", "message", "not a staff member's name and password"), obj(refused), body);
        }
        assertEquals(400, call("POST", "/v1/map-sessions", "{\"name\":\"Kestrel\",\"password\":\"hunter22\"}").status());
        assertEquals(422, call("POST", "/v1/map-sessions", "{\"name\":\"Kestrel\",\"password\":\"hunter22\",\"peer\":\"\"}").status());

        Got state = call("GET", "/v1/map-sessions/" + session, null);
        assertEquals(200, state.status(), state.body());
        assertEquals(true, obj(state).get("valid"));
        assertEquals(true, obj(state).get("staff"));
        assertEquals(404, call("GET", "/v1/map-sessions/0123", null).status());
        assertEquals(200, call("PUT", "/v1/accounts/" + enc("Kestrel") + "/group", "{\"group\":10}").status());
        assertEquals(false, obj(call("GET", "/v1/map-sessions/" + session, null)).get("valid"), "a moderator no more holds no session");
        assertEquals(200, call("PUT", "/v1/accounts/" + enc("Kestrel") + "/group", "{\"group\":3}").status());
        assertEquals(201, call("POST", "/v1/accounts/" + enc("Kestrel") + "/bans", "{\"minutes\":5}").status());
        Got banned = call("GET", "/v1/map-sessions/" + session, null);
        assertEquals(List.of(true, false), List.of(obj(banned).get("valid"), obj(banned).get("staff")),
                "a ban leaves the session, and takes its staff view");
        Got bannedIn = call("POST", "/v1/map-sessions", "{\"name\":\"Kestrel\",\"password\":\"hunter22\",\"peer\":\"p\"}");
        assertEquals(201, bannedIn.status(), "a banned moderator logs in to the website: " + bannedIn.body());
        assertEquals(false, obj(bannedIn).get("staff"), "as a player");
        assertEquals(200, call("DELETE", "/v1/accounts/" + enc("Kestrel") + "/bans", null).status());
        assertEquals(true, obj(call("GET", "/v1/map-sessions/" + session, null)).get("valid"));

        assertEquals(204, call("POST", "/v1/map-sessions/" + session + "/end", "{\"reason\":\"logout\"}").status());
        assertEquals(404, call("POST", "/v1/map-sessions/" + session + "/end", "{\"reason\":\"expired\"}").status(), "an end twice is one end");
        assertEquals(404, call("GET", "/v1/map-sessions/" + session, null).status());
        assertEquals(404, call("POST", "/v1/map-sessions/0123/end", "{\"reason\":\"logout\"}").status());

        List<String> rows = deployment.db().snapshot(c -> {
            List<String> out = new ArrayList<>();
            try (var p = c.prepareStatement("SELECT world, issuer, detail::text, account_id = (SELECT id FROM accounts WHERE username = 'Kestrel')"
                    + " FROM staff_actions WHERE action = 'map_session' ORDER BY id")) {
                try (var rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(rs.getInt(1) + " " + rs.getString(2) + " " + rs.getString(3) + " " + rs.getBoolean(4));
                    }
                }
            }
            return out;
        });
        // The session's own rows: the other logins above have theirs.
        rows.removeIf(r -> !r.contains("\"" + session + "\""));
        assertEquals(List.of("0 Kestrel {\"peer\": \"10.0.0.7\", \"event\": \"login\", \"session\": \"" + session + "\"} true",
                "0 Kestrel {\"event\": \"end\", \"reason\": \"logout\", \"session\": \"" + session + "\"} true"), rows);
        synchronized (log) {
            assertTrue(log.stream().noneMatch(l -> l.contains("hunter22") || l.contains("wrong1")), log.toString());
        }
    }

    /** {@code call} for the staff member whose map session's token is {@code token}, as the website forwards it. */
    private Got acting(String method, String path, String json, String token) throws Exception {
        HttpRequest.Builder b = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + api.address().getPort() + path))
                .method(method, json == null ? HttpRequest.BodyPublishers.noBody() : HttpRequest.BodyPublishers.ofString(json))
                .header("Content-Type", "application/json").header("Authorization", "Bearer " + SECRET);
        if (token != null) {
            b.header("X-Map-Token", token);
        }
        HttpResponse<String> r = http.send(b.build(), HttpResponse.BodyHandlers.ofString());
        return new Got(r.statusCode(), r.body());
    }

    private long count(String sql) {
        return deployment.db().snapshot(c -> {
            try (var p = c.prepareStatement(sql); var rs = p.executeQuery()) {
                rs.next();
                return rs.getLong(1);
            }
        });
    }

    /**
     * The chat filter's lists for a moderator (D-filter-words-shared), named by their map session's token: read, a word
     * put on and taken off, each a staff row by the moderator; the session's id, no token, a token no login handed out and
     * an ended session's are refused alike.
     */
    @Test
    void a_moderator_manages_the_chat_filters_lists() throws Exception {
        assertEquals(201, call("POST", "/v1/accounts", "{\"name\":\"Kestrel\",\"password\":\"hunter22\"}").status());
        assertEquals(200, call("PUT", "/v1/accounts/Kestrel/group", "{\"group\":\"Moderator\"}").status());
        Map<String, Object> in = obj(call("POST", "/v1/map-sessions", "{\"name\":\"Kestrel\",\"password\":\"hunter22\",\"peer\":\"p\"}"));
        String session = (String) in.get("session");
        String token = (String) in.get("token");

        assertEquals(Map.of("bad", List.of(), "good", List.of(), "alert", List.of()), obj(acting("GET", "/v1/filter-words", null, token)));
        assertEquals(1, count("SELECT count(*) FROM staff_actions WHERE action = 'staff_read' AND detail ->> 'op' = 'filter_words'"
                + " AND issuer_id = (SELECT id FROM accounts WHERE username = 'Kestrel')"), "a read writes its staff row");
        Got put = acting("POST", "/v1/filter-words/bad", "{\"word\":\"Foo Bar\"}", token);
        assertEquals(200, put.status(), put.body());
        assertEquals(Map.of("list", "bad", "words", List.of("foo bar")), obj(put));
        assertEquals(422, acting("POST", "/v1/filter-words/good", "{\"word\":\"foo bar\"}", token).status());
        assertEquals(404, acting("POST", "/v1/filter-words/ugly", "{\"word\":\"zap\"}", token).status());
        Got off = acting("DELETE", "/v1/filter-words/bad/" + enc("foo bar"), null, token);
        assertEquals(200, off.status(), off.body());
        assertEquals(Map.of("list", "bad", "words", List.of()), obj(off));
        assertEquals(404, acting("DELETE", "/v1/filter-words/bad/zap", null, token).status());
        assertEquals(2, count("SELECT count(*) FROM staff_actions WHERE action = 'filter_words' AND issuer = 'Kestrel'"
                + " AND issuer_id = (SELECT id FROM accounts WHERE username = 'Kestrel') AND detail ->> 'session' = '" + session + "'"));

        for (String who : new String[] {session, null, "0123", "x".repeat(43)}) {
            Got refused = acting("GET", "/v1/filter-words", null, who);
            assertEquals(403, refused.status(), who + ": " + refused.body());
            assertEquals("denied", obj(refused).get("error"), "a session's id is no credential: " + who);
            assertEquals(403, acting("POST", "/v1/filter-words/bad", "{\"word\":\"zap\"}", who).status());
        }
        assertEquals(204, call("POST", "/v1/map-sessions/" + session + "/end", "{\"reason\":\"logout\"}").status());
        assertEquals("denied", obj(acting("GET", "/v1/filter-words", null, token)).get("error"), "an ended session's token");
        assertEquals(0, count("SELECT count(*) FROM filter_words"));
    }

    /**
     * A map login's answer carries its token, which resolves to the session, renewed, until its logout; the session is the
     * database's, so it outlives the admin API's restart. No log line holds a token, and a token no login handed out, or
     * no token at all, answers as no session does.
     */
    @Test
    void a_map_session_is_resolved_by_its_token_across_a_restart() throws Exception {
        assertEquals(201, call("POST", "/v1/accounts", "{\"name\":\"Kestrel\",\"password\":\"hunter22\"}").status());
        assertEquals(200, call("PUT", "/v1/accounts/Kestrel/group", "{\"group\":\"Moderator\"}").status());
        Got in = call("POST", "/v1/map-sessions", "{\"name\":\"Kestrel\",\"password\":\"hunter22\",\"peer\":\"10.0.0.7\","
                + "\"userAgent\":\"Mozilla/5.0\"}");
        assertEquals(201, in.status(), in.body());
        String token = (String) obj(in).get("token");
        String session = (String) obj(in).get("session");
        assertTrue(token.matches("[A-Za-z0-9_-]{43}"), token);
        assertTrue(obj(in).get("expiresAt") instanceof Long, in.body());

        api.close();
        api = AdminApi.start(AccountsTest.accounts(deployment, key, dir), new AdminApi.Settings(new InetSocketAddress("127.0.0.1", 0),
                SECRET.getBytes(StandardCharsets.UTF_8), 1 << 20, dir), line -> {
                    synchronized (log) {
                        log.add(line);
                    }
                });
        Got found = call("POST", "/v1/map-sessions/resolve", "{\"token\":\"" + token + "\"}");
        assertEquals(200, found.status(), found.body());
        assertEquals(session, obj(found).get("session"));
        assertEquals("Kestrel", obj(found).get("username"));
        assertEquals(true, obj(found).get("staff"));
        assertEquals(List.of("Kestrel"), obj(found).get("characters"));
        assertFalse(obj(found).containsKey("token"), "a token is handed out at its login alone");

        for (String body : new String[] {"{\"token\":\"" + "A".repeat(43) + "\"}", "{\"token\":\"garbage\"}", "{\"token\":\"\"}"}) {
            Got none = call("POST", "/v1/map-sessions/resolve", body);
            assertEquals(404, none.status(), body);
            assertEquals("not_found", obj(none).get("error"));
        }
        assertEquals(400, call("POST", "/v1/map-sessions/resolve", "{}").status());
        assertEquals(405, call("GET", "/v1/map-sessions/resolve", null).status(), "the token goes in the body, never in a URL");

        assertEquals(204, call("POST", "/v1/map-sessions/logout", "{\"token\":\"" + token + "\"}").status());
        assertEquals(404, call("POST", "/v1/map-sessions/resolve", "{\"token\":\"" + token + "\"}").status());
        assertEquals(404, call("POST", "/v1/map-sessions/logout", "{\"token\":\"" + token + "\"}").status(), "once");
        assertEquals(404, call("POST", "/v1/map-sessions/" + session + "/end", "{\"reason\":\"logout\"}").status());
        synchronized (log) {
            assertTrue(log.stream().noneMatch(l -> l.contains(token) || l.contains("hunter22")), log.toString());
            assertTrue(log.contains("admin API: POST /v1/map-sessions/resolve 200"), log.toString());
        }
    }

    /** The lengths of a map session are days, the one after the last use no longer than the one after the login. */
    @Test
    void the_map_session_lengths_are_read_in_days(@TempDir Path conf) throws Exception {
        java.nio.file.Files.writeString(conf.resolve("secret"), SECRET + "\n");
        Properties p = new Properties();
        p.setProperty("admin.secret_file", "secret");
        assertEquals(Accounts.MapPolicy.of(true), AdminApi.Settings.of(p, conf).map());
        p.setProperty("admin.map_session_days", "7");
        p.setProperty("admin.map_session_max_days", "14");
        assertEquals(new Accounts.MapPolicy(true, java.time.Duration.ofDays(7), java.time.Duration.ofDays(14)),
                AdminApi.Settings.of(p, conf).map());
        p.setProperty("admin.map_session_days", "15");
        assertThrows(IllegalArgumentException.class, () -> AdminApi.Settings.of(p, conf));
        p.setProperty("admin.map_session_days", "0");
        assertThrows(IllegalArgumentException.class, () -> AdminApi.Settings.of(p, conf));
    }

    /** A website export submitted as the website would: imported once, a reserved name refused until another is chosen. */
    @Test
    void an_export_is_submitted() throws Exception {
        byte[] zip = Exports.export(dir, key, "Uranium", Exports.account(3, "Old Admin", ", group_id", ", 1"));
        Got reserved = call("POST", "/v1/imports", HttpRequest.BodyPublishers.ofByteArray(zip), SECRET, "application/zip");
        assertEquals(422, reserved.status(), reserved.body());
        assertEquals("refused at name: Old Admin is not allowed, and no other name was chosen", obj(reserved).get("message"));
        Got in = call("POST", "/v1/imports?name=" + enc("Old Boss"), HttpRequest.BodyPublishers.ofByteArray(zip), SECRET, "application/zip");
        assertEquals(201, in.status(), in.body());
        assertEquals("Old Boss", obj(in).get("username"));
        assertEquals("authentic", obj(in).get("realm"));
        assertTrue(in.body().contains("source group 1 (Admin) imported as 10"), in.body());
        Got repeat = call("POST", "/v1/imports?name=Another", HttpRequest.BodyPublishers.ofByteArray(zip), SECRET, "application/zip");
        assertEquals(409, repeat.status());
        assertEquals("imported_before", obj(repeat).get("error"));
        Got bad = call("POST", "/v1/imports", HttpRequest.BodyPublishers.ofByteArray(new byte[] {1, 2, 3}), SECRET, "application/zip");
        assertEquals(400, bad.status());
        assertEquals("bad_export", obj(bad).get("error"));
        Got big = call("POST", "/v1/imports", HttpRequest.BodyPublishers.ofByteArray(new byte[(1 << 20) + 1]), SECRET, "application/zip");
        assertEquals(413, big.status());
    }

    /** The spec is served, and names every route the server answers; every path it names is served. */
    @Test
    void the_spec_matches_the_routes() throws Exception {
        Got spec = call("GET", "/openapi.yaml", null);
        assertEquals(200, spec.status());
        assertTrue(spec.body().startsWith("openapi: 3.0.3"), spec.body());
        Matcher m = Pattern.compile("(?m)^  (/[^:]+):$").matcher(spec.body());
        List<String> paths = new ArrayList<>();
        while (m.find()) {
            paths.add(m.group(1));
        }
        assertEquals(List.of("/v1/health", "/v1/names/{name}", "/v1/accounts", "/v1/accounts/{name}", "/v1/accounts/{name}/password",
                "/v1/accounts/{name}/group", "/v1/accounts/{name}/bans", "/v1/accounts/{name}/mute", "/v1/accounts/{name}/rename",
                "/v1/imports", "/v1/map-sessions", "/v1/map-sessions/resolve", "/v1/map-sessions/logout", "/v1/map-sessions/{session}", "/v1/map-sessions/{session}/end",
                "/v1/logins", "/v1/logins/online", "/v1/logins/ips", "/v1/logins/accounts", "/v1/login-refusals",
                "/v1/filter-words", "/v1/filter-words/{list}", "/v1/filter-words/{list}/{word}", "/openapi.yaml"), paths);
        for (String p : paths) {
            Got g = call("OPTIONS", p.replace("{name}", "Nobody").replace("{session}", "none").replace("{list}", "bad").replace("{word}", "none"),
                    null);
            assertEquals(405, g.status(), p + " is served: " + g.body());
        }
    }
}
