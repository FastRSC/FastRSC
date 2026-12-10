package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Objects;
import java.util.Properties;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The map's sessions over HTTP, end to end through the service, over a stand-in for the admin API's session store, each
 * started as a provider's sign-in starts one: the cookie's flags, the session outliving a restart of the map, the
 * logout, revocation, a token offered anywhere but the cookie, and an outage of the API.
 */
class MapLoginsTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final Pattern TOKEN = Pattern.compile(StaffAuth.COOKIE + "=([A-Za-z0-9_-]{43});");

    @TempDir
    Path dir;

    private final HttpClient http = HttpClient.newHttpClient();
    private final FakeSessions api =
            new FakeSessions().staff("Kestrel", 3, "Moderator").player("Wren", List.of("Wren"));
    private @Nullable MapService service;

    @AfterEach
    void stop() {
        if (service != null) {
            service.close();
        }
    }

    private MapService start() throws Exception {
        return start(new Properties());
    }

    private MapService start(Properties extra) throws Exception {
        if (!Files.exists(dir.resolve("bake"))) {
            MapRealmsTest.bake(dir.resolve("bake"), "radium", false);
        }
        Properties p = new Properties();
        p.setProperty("listen", "127.0.0.1:0");
        p.setProperty("link_origin", "ws://127.0.0.1:9");
        p.setProperty("bake_dir", "bake");
        p.setProperty("worlds", "1");
        p.putAll(extra);
        MapSettings settings = MapSettings.of(p, dir);
        MapSettings.Realm r = settings.realms().getFirst();
        service = MapService.start(
                settings, List.of(new MapService.RealmData(r, BakedTree.open(r.bakeDir()))), api, TestLinks.none());
        return service;
    }

    private HttpResponse<String> send(String method, String path, @Nullable String json, String... headers)
            throws Exception {
        HttpRequest.Builder b = HttpRequest.newBuilder(URI.create(
                        "http://127.0.0.1:" + Objects.requireNonNull(service).port() + path))
                .method(
                        method,
                        json == null ? HttpRequest.BodyPublishers.noBody() : HttpRequest.BodyPublishers.ofString(json));
        if (json != null) {
            b.header("Content-Type", "application/json");
        }
        if (headers.length > 0) {
            b.headers(headers);
        }
        return http.send(b.build(), HttpResponse.BodyHandlers.ofString());
    }

    /** The token of a new session of {@code name}'s, as a sign-in hands it out. */
    private String signIn(String name) {
        return api.start(name, "").token();
    }

    private static String setCookie(HttpResponse<?> r) {
        return r.headers().firstValue("Set-Cookie").orElse("(none)");
    }

    private static String token(HttpResponse<?> r) {
        Matcher m = TOKEN.matcher(setCookie(r));
        assertTrue(m.find(), setCookie(r));
        return m.group(1);
    }

    private JsonNode status(String... headers) throws Exception {
        return MAPPER.readTree(send("GET", "/api/auth/status", null, headers).body());
    }

    private static String cookie(String token) {
        return StaffAuth.COOKIE + "=" + token;
    }

    @Test
    void whileTheApiCannotBeAskedASessionNotHeldIsNoAnswerUntilItCanBe() throws Exception {
        start();
        String token = signIn("Kestrel");
        Objects.requireNonNull(service).close();
        service = null;
        api.down = true;
        start();

        HttpResponse<String> status = send("GET", "/api/auth/status", null, "Cookie", cookie(token));
        assertEquals(503, status.statusCode(), "no answer is not a logged-out one: " + status.body());
        assertEquals("(none)", setCookie(status), "the cookie is left as it is");

        api.down = false;
        assertTrue(status("Cookie", cookie(token)).path("staff").asBoolean(), "the API back, the session is served again");
        assertFalse(status().path("authed").asBoolean(), "a viewer without a cookie is served as ever");
    }

    @Test
    void loginsThatHoldASessionToItsEndServeItThroughAnOutageOfAnyLength() throws Exception {
        api.held = StaffLogins.UNTIL_ITS_END;
        start();
        String token = signIn("Kestrel");
        assertTrue(status("Cookie", cookie(token)).path("staff").asBoolean());
        api.down = true;
        Objects.requireNonNull(service).auth().sweep();
        JsonNode held = status("Cookie", cookie(token));
        assertTrue(held.path("staff").asBoolean(), "resolved before the outage, still staff: " + held);
        assertFalse(held.path("unchecked").asBoolean());
        assertEquals(
                503,
                send("GET", "/api/auth/status", null, "Cookie", cookie("C".repeat(43))).statusCode(),
                "a cookie never seen: no answer");
    }

    @Test
    void aRenamedCookiesSessionIsReadUnderItsFormerNameAndMovedToItsNew() throws Exception {
        start();
        String token = signIn("Kestrel");
        Objects.requireNonNull(service).close();
        service = null;
        Properties renamed = new Properties();
        renamed.setProperty("session_cookie", "site_session");
        renamed.setProperty("session_cookie_former", StaffAuth.COOKIE + ", older_session");
        start(renamed);

        List<String> mixed = send(
                        "GET", "/api/auth/status", null, "Cookie", cookie(token) + "; older_session=someone-elses")
                .headers()
                .allValues("Set-Cookie");
        assertTrue(mixed.stream().anyMatch(c -> c.startsWith(StaffAuth.COOKIE + "=;")), "ours dropped: " + mixed);
        assertFalse(mixed.stream().anyMatch(c -> c.startsWith("older_session=")), "another's kept: " + mixed);
        List<String> beside = send(
                        "GET",
                        "/api/auth/status",
                        null,
                        "Cookie",
                        "site_session=" + token + "; " + StaffAuth.COOKIE + "=someone-elses")
                .headers()
                .allValues("Set-Cookie");
        assertEquals(1, beside.size(), "a former name holding another token beside the cookie is kept: " + beside);

        HttpResponse<String> status = send("GET", "/api/auth/status", null, "Cookie", cookie(token));
        assertTrue(
                MAPPER.readTree(status.body()).path("staff").asBoolean(),
                "the former cookie's session: " + status.body());
        List<String> set = status.headers().allValues("Set-Cookie");
        assertTrue(set.get(0).startsWith("site_session=" + token + ";"), "moved to the new name: " + set);
        assertTrue(
                set.stream().anyMatch(c -> c.startsWith(StaffAuth.COOKIE + "=; Path=/; Max-Age=0;")),
                "the former dropped: " + set);
        assertTrue(status("Cookie", "site_session=" + token).path("staff").asBoolean(), "and of the new");
        HttpResponse<String> plain = send("GET", "/api/auth/status", null, "Cookie", "site_session=" + token);
        assertEquals(1, plain.headers().allValues("Set-Cookie").size(), "no former cookie, none dropped");
    }

    @Test
    void theCookieIsHttpOnlyLaxForThirtyDaysAndSecureOverHttps() throws Exception {
        start();
        String token = signIn("Kestrel");
        HttpResponse<String> in = send("GET", "/api/auth/status", null, "Cookie", cookie(token));
        assertEquals(200, in.statusCode(), in.body());
        String set = setCookie(in);
        assertTrue(
                set.matches(StaffAuth.COOKIE
                        + "=[A-Za-z0-9_-]{43}; Path=/; Max-Age=259(19|20)\\d\\d; Expires=[^;]+; HttpOnly;"
                        + " SameSite=Lax"),
                set);
        assertEquals(token, token(in), "set again, with the session's renewed end");
        assertFalse(in.body().contains(token), "the page never sees the token");
        assertEquals("Kestrel", MAPPER.readTree(in.body()).path("username").asString());

        HttpResponse<String> https = send("GET", "/api/auth/status", null, "Cookie", cookie(token), "X-Forwarded-Proto", "https");
        assertTrue(setCookie(https).endsWith("; Secure; HttpOnly; SameSite=Lax"), setCookie(https));
    }

    @Test
    void aSessionOutlivesARestartOfTheMap() throws Exception {
        start();
        String token = signIn("Kestrel");
        Objects.requireNonNull(service).close();
        service = null;
        assertEquals(List.of(), api.ends, "the stop ended no session");

        start();
        JsonNode s = status("Cookie", cookie(token));
        assertTrue(s.path("authed").asBoolean(), s.toString());
        assertEquals("Kestrel", s.path("username").asString());
        assertTrue(s.path("staff").asBoolean());
    }

    @Test
    void aLogoutEndsTheSessionAndDropsTheCookie() throws Exception {
        start();
        String token = signIn("Wren");
        HttpResponse<String> out = send("POST", "/api/auth/logout", "{}", "Cookie", cookie(token));
        assertEquals(200, out.statusCode());
        assertTrue(setCookie(out).startsWith(StaffAuth.COOKIE + "=; Path=/; Max-Age=0;"), setCookie(out));
        assertEquals(List.of("s1 logout"), api.ends);
        assertFalse(status("Cookie", cookie(token)).path("authed").asBoolean());
    }

    @Test
    void aSessionTheApiRevokedIsLoggedOutAtOnce() throws Exception {
        start();
        String token = signIn("Kestrel");
        assertTrue(status("Cookie", cookie(token)).path("authed").asBoolean());
        api.revoke("Kestrel");
        HttpResponse<String> after = send("GET", "/api/auth/status", null, "Cookie", cookie(token));
        assertFalse(MAPPER.readTree(after.body()).path("authed").asBoolean(), "a status asks the API");
        assertTrue(setCookie(after).contains("Max-Age=0"), "and drops the cookie: " + setCookie(after));
    }

    @Test
    void aTokenAnywhereButTheCookieIsNoSession() throws Exception {
        start();
        String token = signIn("Kestrel");
        for (String query : List.of("?" + StaffAuth.COOKIE + "=" + token, "?token=" + token, "?session=" + token)) {
            assertFalse(
                    MAPPER.readTree(send("GET", "/api/auth/status" + query, null)
                                    .body())
                            .path("authed")
                            .asBoolean(),
                    query);
        }
        assertFalse(status("Authorization", "Bearer " + token).path("authed").asBoolean());
        assertFalse(status("X-Session", token).path("authed").asBoolean());

        HttpResponse<String> garbage = send("GET", "/api/auth/status", null, "Cookie", cookie("garbage"));
        assertFalse(MAPPER.readTree(garbage.body()).path("authed").asBoolean());
        assertTrue(
                setCookie(garbage).contains("Max-Age=0"), "a cookie no session has is dropped: " + setCookie(garbage));
        assertFalse(
                status("Cookie", cookie("A".repeat(43))).path("authed").asBoolean(),
                "a token the API never handed out");
    }
}
