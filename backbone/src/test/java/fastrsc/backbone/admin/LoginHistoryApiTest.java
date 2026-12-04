package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.importer.Exports;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.URLEncoder;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The admin API's login history over HTTP (/v1/logins, /v1/login-refusals): read for a staff member's live map session
 * alone through the staff reads, each read recorded as theirs, addresses for the groups the staff rules give them to, by character, account, address and prefix, who was online at a time, a
 * page at a time newest first.
 */
class LoginHistoryApiTest {

    private static final String SECRET = "0123456789abcdef0123456789abcdef-test";

    @TempDir
    Path dir;
    private String url;
    private Deployment deployment;
    private Accounts accounts;
    private AdminApi api;
    private final HttpClient http = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
    private String admin;
    private String mod;
    private long pat;
    private long zed;

    private record Got(int status, String body) {}

    @BeforeEach
    void up() throws Exception {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "login history api test", Endpoint.Mode.STEPPED);
        accounts = AccountsTest.accounts(deployment, Exports.key(), dir);
        api = AdminApi.start(accounts, new AdminApi.Settings(new InetSocketAddress("127.0.0.1", 0),
                SECRET.getBytes(StandardCharsets.UTF_8), 1 << 20, dir), line -> {});
        for (String name : List.of("Ada", "Mo", "Pat", "Zed")) {
            assertEquals(201, call("POST", "/v1/accounts", "{\"name\":\"" + name + "\",\"password\":\"hunter22\"}", null).status());
        }
        assertEquals(200, call("PUT", "/v1/accounts/Ada/group", "{\"group\":1}", null).status());
        assertEquals(200, call("PUT", "/v1/accounts/Mo/group", "{\"group\":3}", null).status());
        admin = session("Ada");
        mod = session("Mo");
        pat = ((Number) obj(call("GET", "/v1/accounts/Pat", null, null)).get("id")).longValue();
        zed = ((Number) obj(call("GET", "/v1/accounts/Zed", null, null)).get("id")).longValue();
        // Pat: 10.0.0.5 (1 to 5 s), 10.0.0.77 (from 6 s, open), 2001:db8:1:3::1 (from 7 s, open). Zed: 10.0.0.200 (2 to 9 s),
        // 2001:db8:1:2::5 (3 to 4 s).
        session(1, 1_000L, 5_000L, 1, pat, 11, "Pat", "10.0.0.5");
        session(2, 6_000L, null, 1, pat, 11, "Pat", "10.0.0.77");
        session(3, 7_000L, null, 2, pat, 11, "Pat", "2001:db8:1:3::1");
        session(4, 2_000L, 9_000L, 2, zed, 12, "Zed", "10.0.0.200");
        session(5, 3_000L, 4_000L, 1, zed, 12, "Zed", "2001:db8:1:2::5");
        Pg.exec(url, "INSERT INTO login_refusals (at_ms, world, realm, name, account_id, refusal, response, reconnect, ip, net, port,"
                + " websocket, client_version, android) VALUES (8000, 1, 1, 'PAT', " + pat + ", 'invalid_credentials', 3, false, '10.9.9.9',"
                + " '10.9.9.9', 1, false, 10010, false), (8500, 1, 1, 'nobody', null, 'attempts_exceeded', 7, false, '10.9.9.10',"
                + " '10.9.9.10', 1, false, 10010, false)");
    }

    @AfterEach
    void down() {
        api.close();
        deployment.close();
    }

    private void session(int seq, long login, Long logout, int world, long account, long character, String name, String ip) {
        Pg.exec(url, "INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id, character_id, username, ip, net, port,"
                + " websocket, client_family, client_version, android, client_uid, reconnect, response, login_x, logout_ms, logout_reason)"
                + " VALUES (" + login + ", 7, " + seq + ", " + world + ", 1, " + account + ", " + character + ", '" + name + "', '" + ip
                + "', '" + ip + "', 5000" + seq + ", false, 'custom', 10010, false, 99, false, 64, 120, " + logout + ", "
                + (logout == null ? "null" : "'logout'") + ")");
    }

    /** The id of a website session of {@code name}'s, as a provider's sign-in starts one. */
    private String session(String name) {
        return SignIns.of(accounts, name, "10.0.0.1", "", Accounts.MapPolicy.of(false)).id();
    }

    private Got call(String method, String path, String json, String acting) throws Exception {
        HttpRequest.Builder b = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + api.address().getPort() + path))
                .method(method, json == null ? HttpRequest.BodyPublishers.noBody() : HttpRequest.BodyPublishers.ofString(json))
                .header("Content-Type", "application/json").header("Authorization", "Bearer " + SECRET);
        if (acting != null) {
            b.header("X-Map-Session", acting);
        }
        HttpResponse<String> r = http.send(b.build(), HttpResponse.BodyHandlers.ofString());
        return new Got(r.statusCode(), r.body());
    }

    private Got get(String path, String acting) throws Exception {
        return call("GET", path, null, acting);
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> obj(Got g) {
        return (Map<String, Object>) Json.read(g.body());
    }

    @SuppressWarnings("unchecked")
    private static List<Map<String, Object>> items(Got g) {
        assertEquals(200, g.status(), g.body());
        return (List<Map<String, Object>>) obj(g).get("items");
    }

    private static List<String> ids(Got g) {
        List<String> out = new ArrayList<>();
        for (Map<String, Object> i : items(g)) {
            out.add((String) i.get("id"));
        }
        return out;
    }

    private static String q(String v) {
        return URLEncoder.encode(v, StandardCharsets.UTF_8);
    }

    @Test
    void only_a_staff_members_live_session_reads_and_only_the_admin_rank_reads_addresses() throws Exception {
        for (String acting : new String[] {null, "", "no-such-session"}) {
            Got g = get("/v1/logins?account=Pat", acting);
            assertEquals(403, g.status(), acting + ": " + g.body());
            assertEquals("denied", obj(g).get("error"));
        }
        assertEquals(401, http.send(HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + api.address().getPort() + "/v1/logins?account=Pat"))
                .header("X-Map-Session", admin).GET().build(), HttpResponse.BodyHandlers.ofString()).statusCode(), "the secret first");

        List<Map<String, Object>> asMod = items(get("/v1/logins?account=pat", mod));
        assertEquals(3, asMod.size());
        for (Map<String, Object> s : asMod) {
            for (String field : LoginHistoryReads.ADMIN_FIELDS) {
                assertFalse(s.containsKey(field), field + " shown below the admin rank: " + s);
                @SuppressWarnings("unchecked")
                Map<String, Object> client = (Map<String, Object>) s.get("client");
                assertFalse(client.containsKey(field), field + " shown below the admin rank: " + client);
            }
        }
        for (String path : new String[] {"/v1/logins?ip=10.0.0.5", "/v1/logins/ips?account=Pat", "/v1/logins/accounts?ip=10.0.0.0/24",
                "/v1/login-refusals?ip=10.9.9.9", "/v1/logins/online?at=3500&ip=10.0.0.5"}) {
            Got g = get(path.replace("/24", "%2F24"), mod);
            assertEquals(403, g.status(), path + ": " + g.body());
        }
        Map<String, Object> asAdmin = items(get("/v1/logins?account=Pat", admin)).getFirst();
        assertEquals("7-3", asAdmin.get("id"));
        assertEquals("2001:db8:1:3::1", asAdmin.get("ip"));
        assertEquals(50003L, ((Number) asAdmin.get("port")).longValue());
        @SuppressWarnings("unchecked")
        Map<String, Object> client = (Map<String, Object>) asAdmin.get("client");
        assertEquals(99L, ((Number) client.get("clientUid")).longValue());
        assertEquals("custom", client.get("family"));
        assertNull(asAdmin.get("logoutAt"), "open");
        assertNull(asAdmin.get("atLogout"));

        assertEquals(1, Pg.one(url, "SELECT count(*) FROM staff_actions s JOIN accounts a ON a.user_id = s.issuer_user_id WHERE s.action = 'staff_read'"
                + " AND a.username = 'Mo' AND s.account_id = " + pat + " AND s.detail ->> 'op' = 'logins' AND s.detail ->> 'rows' = '3'"),
                "the moderator's read of Pat's sessions is recorded as theirs");
        assertEquals("forbidden", obj(get("/v1/logins/ips?account=Pat", mod)).get("error"));

        // A moderator demoted: the session stops reading at once.
        assertEquals(200, call("PUT", "/v1/accounts/Mo/group", "{\"group\":10}", null).status());
        assertEquals(403, get("/v1/logins?account=Pat", mod).status());
    }

    @Test
    void sessions_by_character_account_address_and_prefix_newest_first() throws Exception {
        assertEquals(List.of("7-3", "7-2", "7-1"), ids(get("/v1/logins?account=PAT", admin)));
        assertEquals(List.of("7-5", "7-4"), ids(get("/v1/logins?character=12", admin)));
        assertEquals(List.of("7-1"), ids(get("/v1/logins?ip=10.0.0.5", admin)), "exact");
        assertEquals(List.of(), ids(get("/v1/logins?ip=10.0.0.50", admin)));
        assertEquals(List.of("7-2", "7-4", "7-1"), ids(get("/v1/logins?ip=" + q("10.0.0.0/24"), admin)), "a /24");
        assertEquals(List.of("7-2", "7-4", "7-1"), ids(get("/v1/logins?ip=" + q("10.0.0.99/24"), admin)), "host bits ignored");
        assertEquals(List.of("7-5"), ids(get("/v1/logins?ip=" + q("2001:db8:1:2::/64"), admin)), "a /64");
        assertEquals(List.of("7-3", "7-5"), ids(get("/v1/logins?ip=" + q("2001:db8:1::/48"), admin)));
        assertEquals(List.of("7-3"), ids(get("/v1/logins?account=Pat&world=2", admin)));
        assertEquals(List.of("7-2"), ids(get("/v1/logins?account=Pat&from=2000&to=7000", admin)), "from included, to not");

        Got first = get("/v1/logins?account=Pat&limit=2", admin);
        assertEquals(List.of("7-3", "7-2"), ids(first));
        String next = (String) obj(first).get("next");
        assertEquals("6000:7:2", next);
        Got second = get("/v1/logins?account=Pat&limit=2&before=" + q(next), admin);
        assertEquals(List.of("7-1"), ids(second));
        assertNull(obj(second).get("next"), "the last page");

        Map<String, Object> closed = items(get("/v1/logins?ip=10.0.0.5", admin)).getFirst();
        assertEquals(4_000L, ((Number) closed.get("durationMs")).longValue());
        assertEquals("logout", closed.get("end"));
        assertEquals("Pat", closed.get("account"));

        for (String bad : new String[] {"/v1/logins", "/v1/logins?ip=nonsense", "/v1/logins?ip=" + q("10.0.0.0/4"),
                "/v1/logins?ip=" + q("2001:db8::/8"), "/v1/logins?account=Pat&before=x", "/v1/logins?character=x", "/v1/logins/online",
                "/v1/logins?account=Pat&limit=0", "/v1/logins/ips", "/v1/logins/accounts", "/v1/logins/online?at=3500&ip=10.0.0.5"}) {
            Got g = get(bad, admin);
            assertEquals(400, g.status(), bad + ": " + g.body());
        }
        assertEquals(404, get("/v1/logins/nope", admin).status());
        assertEquals(405, call("POST", "/v1/logins", "{}", admin).status());
    }

    @Test
    void who_was_online_at_a_time_and_an_addresses_accounts() throws Exception {
        assertEquals(List.of("7-5", "7-4", "7-1"), ids(get("/v1/logins/online?at=3500", mod)));
        assertEquals(List.of("7-5", "7-1"), ids(get("/v1/logins/online?at=3500&world=1", mod)));
        assertEquals(List.of("7-3", "7-2", "7-4"), ids(get("/v1/logins/online?at=7000", mod)), "open sessions, the login's ms included");
        assertEquals(List.of("7-3", "7-2"), ids(get("/v1/logins/online?at=9000", mod)), "a logout's ms is past the session");

        List<Map<String, Object>> ips = items(get("/v1/logins/ips?account=Pat", admin));
        assertEquals(List.of("2001:db8:1:3::1", "10.0.0.77", "10.0.0.5"), ips.stream().map(m -> m.get("ip")).toList());
        List<Map<String, Object>> accounts = items(get("/v1/logins/accounts?ip=" + q("10.0.0.0/24"), admin));
        assertEquals(List.of("Pat", "Zed"), accounts.stream().map(m -> m.get("account")).toList());
        assertEquals(List.of("10.0.0.5", "10.0.0.77"), accounts.getFirst().get("ips"));
        assertEquals(List.of(pat, zed), accounts.stream().map(m -> ((Number) m.get("accountId")).longValue()).toList());
    }

    @Test
    void refused_logins_by_name_address_or_neither() throws Exception {
        List<Map<String, Object>> all = items(get("/v1/login-refusals", mod));
        assertEquals(List.of("nobody", "PAT"), all.stream().map(m -> m.get("name")).toList());
        assertFalse(all.getFirst().containsKey("ip"));
        List<Map<String, Object>> byName = items(get("/v1/login-refusals?name=pat", admin));
        assertEquals(1, byName.size());
        assertEquals("invalid_credentials", byName.getFirst().get("refusal"));
        assertEquals("10.9.9.9", byName.getFirst().get("ip"));
        assertEquals(pat, ((Number) byName.getFirst().get("accountId")).longValue());
        assertEquals(List.of("nobody"), items(get("/v1/login-refusals?ip=" + q("10.9.9.10"), admin)).stream().map(m -> m.get("name")).toList());
        Got paged = get("/v1/login-refusals?limit=1", mod);
        assertTrue(obj(paged).get("next") instanceof String, paged.body());
        assertEquals(List.of("PAT"), items(get("/v1/login-refusals?limit=1&before=" + q((String) obj(paged).get("next")), mod)).stream()
                .map(m -> m.get("name")).toList());
    }
}
