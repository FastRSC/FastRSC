package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.WebSocket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Objects;
import java.util.Properties;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.TimeUnit;
import java.util.function.BooleanSupplier;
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
 * Logging in to the map over HTTP, end to end through the service, over a stand-in for the admin API's session store:
 * the cookie's flags, the session outliving a restart of the map, the logout, revocation, a token offered anywhere
 * but the cookie, and the login each socket names first, which is the scope it is served.
 */
class MapLoginsTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final Pattern TOKEN = Pattern.compile(StaffAuth.COOKIE + "=([A-Za-z0-9_-]{43});");

    @TempDir
    Path dir;

    private final HttpClient http = HttpClient.newHttpClient();
    private final FakeSessions api =
            new FakeSessions().staff("Kestrel", "hunter22", 3, "Moderator").player("Wren", "hunter22", List.of("Wren"));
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
            Files.writeString(dir.resolve("token"), "t".repeat(40) + "\n");
            MapRealmsTest.bake(dir.resolve("bake"), "authentic", false);
        }
        Properties p = new Properties();
        p.setProperty("listen", "127.0.0.1:0");
        p.setProperty("feed_token_file", "token");
        p.setProperty("bake_dir", "bake");
        p.setProperty("worlds", "1=127.0.0.1:9");
        p.putAll(extra);
        MapSettings settings = MapSettings.of(p, dir);
        MapSettings.Realm r = settings.realms().getFirst();
        service = MapService.start(
                settings, List.of(new MapService.RealmData(r, BakedTree.open(r.bakeDir()))), api, ViewScope.PUBLIC);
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

    private HttpResponse<String> login(String name, String... headers) throws Exception {
        return send("POST", "/api/auth/login", "{\"username\":\"" + name + "\",\"password\":\"hunter22\"}", headers);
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

    private static void eventually(BooleanSupplier ok, String what) throws InterruptedException {
        for (int i = 0; i < 100 && !ok.getAsBoolean(); i++) {
            Thread.sleep(50);
        }
        assertTrue(ok.getAsBoolean(), what);
    }

    /** The number of sockets open under a session: staff's and owners' sockets count, the public's do not. */
    private int sessionSockets() {
        int n = 0;
        for (StaffAuth.Session s : Objects.requireNonNull(service).auth().sessions()) {
            synchronized (s) {
                n += s.sockets;
            }
        }
        return n;
    }

    private WebSocket socket(String path, String... headers) throws Exception {
        WebSocket.Builder b = http.newWebSocketBuilder();
        for (int i = 0; i + 1 < headers.length; i += 2) {
            b.header(headers[i], headers[i + 1]);
        }
        return b.buildAsync(
                        URI.create("ws://127.0.0.1:"
                                + Objects.requireNonNull(service).port() + path),
                        new WebSocket.Listener() {})
                .get(5, TimeUnit.SECONDS);
    }

    /** A socket's first text frame, and how it closed: its code, or -1 while open. */
    private static final class Hello implements WebSocket.Listener {
        final CompletableFuture<JsonNode> first = new CompletableFuture<>();
        final CompletableFuture<Integer> closed = new CompletableFuture<>();
        private final StringBuilder text = new StringBuilder();

        @Override
        public CompletionStage<?> onText(WebSocket ws, CharSequence data, boolean last) {
            text.append(data);
            if (last) {
                if (!first.isDone()) {
                    first.complete(MAPPER.readTree(text.toString()));
                }
                text.setLength(0);
            }
            ws.request(1);
            return null;
        }

        @Override
        public CompletionStage<?> onClose(WebSocket ws, int statusCode, String reason) {
            closed.complete(statusCode);
            first.completeExceptionally(new IllegalStateException("closed first: " + statusCode + " " + reason));
            return null;
        }
    }

    /** The {@code session} event a socket opened with {@code cookie} (none for null) is sent first. */
    private JsonNode hello(@Nullable String cookie) throws Exception {
        Hello h = new Hello();
        WebSocket.Builder b = http.newWebSocketBuilder();
        if (cookie != null) {
            b.header("Cookie", cookie);
        }
        WebSocket ws = b.buildAsync(
                        URI.create("ws://127.0.0.1:"
                                + Objects.requireNonNull(service).port() + "/api/ws"),
                        h)
                .get(5, TimeUnit.SECONDS);
        try {
            JsonNode first = h.first.get(5, TimeUnit.SECONDS);
            assertEquals("session", first.path("e").asString(), first.toString());
            return first.path("d");
        } finally {
            ws.abort();
        }
    }

    @Test
    void aSocketNamesTheLoginItIsServedAsFirst() throws Exception {
        start();
        JsonNode anonymous = hello(null);
        assertFalse(anonymous.path("authed").asBoolean(), anonymous.toString());
        assertFalse(anonymous.path("staff").asBoolean());

        JsonNode staff = hello(cookie(token(login("Kestrel"))));
        assertTrue(staff.path("authed").asBoolean(), staff.toString());
        assertTrue(staff.path("staff").asBoolean());
        assertEquals("Kestrel", staff.path("username").asString());

        JsonNode owner = hello(cookie(token(login("Wren"))));
        assertTrue(owner.path("authed").asBoolean(), owner.toString());
        assertFalse(owner.path("staff").asBoolean(), "an owner of characters is not staff");
        assertEquals("Wren", owner.path("username").asString());
        assertEquals("[\"Wren\"]", owner.path("characters").toString());
    }

    @Test
    void aSocketWithoutALiveSessionsCookieIsThePublicsWhateverThePageThinks() throws Exception {
        start();
        String token = token(login("Kestrel"));
        assertTrue(hello(cookie(token)).path("staff").asBoolean());

        api.revoke("Kestrel");
        JsonNode revoked = hello(cookie(token));
        assertFalse(revoked.path("authed").asBoolean(), "a revoked session reconnects as the public: " + revoked);
        assertFalse(revoked.path("staff").asBoolean());

        for (String c : List.of("garbage", "A".repeat(43), "other=" + token)) {
            JsonNode h = hello(c.startsWith("other=") ? c : cookie(c));
            assertFalse(h.path("authed").asBoolean(), c + ": " + h);
        }
        assertFalse(hello(null).path("authed").asBoolean(), "no cookie at all");
        eventually(() -> sessionSockets() == 0, "no socket open under a session");
    }

    @Test
    void whileTheApiCannotBeAskedASessionNotHeldIsShownThePublicsMapAsUncheckedUntilItCanBe() throws Exception {
        start();
        String token = token(login("Kestrel"));
        Objects.requireNonNull(service).close();
        service = null;
        api.down = true;
        start();

        HttpResponse<String> status = send("GET", "/api/auth/status", null, "Cookie", cookie(token));
        assertEquals(503, status.statusCode(), "no answer is not a logged-out one: " + status.body());
        assertEquals("(none)", setCookie(status), "the cookie is left as it is");

        Hello h = new Hello();
        WebSocket ws = http.newWebSocketBuilder()
                .header("Cookie", cookie(token))
                .buildAsync(
                        URI.create("ws://127.0.0.1:"
                                + Objects.requireNonNull(service).port() + "/api/ws"),
                        h)
                .get(5, TimeUnit.SECONDS);
        try {
            JsonNode first = h.first.get(5, TimeUnit.SECONDS);
            JsonNode d = first.path("d");
            assertEquals("session", first.path("e").asString(), first.toString());
            assertFalse(d.path("authed").asBoolean(), "served the public's view: " + d);
            assertTrue(d.path("unchecked").asBoolean(), "and told the login could not be checked: " + d);
            Objects.requireNonNull(service).stream().recheck();
            assertFalse(h.closed.isDone(), "left open while the API still cannot be asked");

            api.down = false;
            Objects.requireNonNull(service).stream().recheck();
            assertEquals(1012, h.closed.get(5, TimeUnit.SECONDS), "closed, to open again as the answer says");
        } finally {
            ws.abort();
        }
        JsonNode none = hello(null);
        assertFalse(none.path("authed").asBoolean(), "a viewer without a cookie is served as ever");
        assertFalse(none.path("unchecked").asBoolean(), "and is not unchecked");
        JsonNode back = hello(cookie(token));
        assertTrue(back.path("staff").asBoolean(), "the API back, the session is served again: " + back);
        assertFalse(back.path("unchecked").asBoolean());
    }

    @Test
    void loginsThatHoldASessionToItsEndServeItThroughAnOutageOfAnyLength() throws Exception {
        api.held = StaffLogins.UNTIL_ITS_END;
        start();
        String token = token(login("Kestrel"));
        assertTrue(hello(cookie(token)).path("staff").asBoolean());
        api.down = true;
        Objects.requireNonNull(service).auth().sweep();
        JsonNode held = hello(cookie(token));
        assertTrue(held.path("staff").asBoolean(), "resolved before the outage, still staff: " + held);
        assertFalse(held.path("unchecked").asBoolean());
        JsonNode status = MAPPER.readTree(
                send("GET", "/api/auth/status", null, "Cookie", cookie(token)).body());
        assertTrue(status.path("staff").asBoolean(), status.toString());
        JsonNode stranger = hello(cookie("C".repeat(43)));
        assertFalse(stranger.path("authed").asBoolean(), "a cookie never seen: the public's view");
        assertTrue(stranger.path("unchecked").asBoolean(), "said to be unchecked: " + stranger);
    }

    @Test
    void aRenamedCookiesSessionIsReadUnderItsFormerNameAndMovedToItsNew() throws Exception {
        start();
        String token = token(login("Kestrel"));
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
        assertTrue(hello(cookie(token)).path("staff").asBoolean(), "a socket of the former cookie is the session's");
        assertTrue(hello("site_session=" + token).path("staff").asBoolean(), "and of the new");
        HttpResponse<String> plain = send("GET", "/api/auth/status", null, "Cookie", "site_session=" + token);
        assertEquals(1, plain.headers().allValues("Set-Cookie").size(), "no former cookie, none dropped");
    }

    @Test
    void theCookieIsHttpOnlyLaxForThirtyDaysAndSecureOverHttps() throws Exception {
        start();
        HttpResponse<String> in = login("Kestrel");
        assertEquals(200, in.statusCode(), in.body());
        String set = setCookie(in);
        assertTrue(
                set.matches(StaffAuth.COOKIE
                        + "=[A-Za-z0-9_-]{43}; Path=/; Max-Age=259(19|20)\\d\\d; Expires=[^;]+; HttpOnly;"
                        + " SameSite=Lax"),
                set);
        assertFalse(in.body().contains(token(in)), "the page never sees the token");
        assertEquals("Kestrel", MAPPER.readTree(in.body()).path("username").asString());

        HttpResponse<String> https = login("Kestrel", "X-Forwarded-Proto", "https");
        assertTrue(setCookie(https).endsWith("; Secure; HttpOnly; SameSite=Lax"), setCookie(https));

        HttpResponse<String> renewed = send("GET", "/api/auth/status", null, "Cookie", cookie(token(in)));
        assertTrue(MAPPER.readTree(renewed.body()).path("authed").asBoolean());
        assertTrue(
                setCookie(renewed).startsWith(cookie(token(in)) + "; Path=/; Max-Age=259"),
                "set again: " + setCookie(renewed));
    }

    @Test
    void aSessionOutlivesARestartOfTheMap() throws Exception {
        start();
        String token = token(login("Kestrel"));
        Objects.requireNonNull(service).close();
        service = null;
        assertEquals(List.of(), api.ends, "the stop ended no session");

        start();
        JsonNode s = status("Cookie", cookie(token));
        assertTrue(s.path("authed").asBoolean(), s.toString());
        assertEquals("Kestrel", s.path("username").asString());
        assertTrue(s.path("staff").asBoolean());
        WebSocket ws = socket("/api/ws", "Cookie", cookie(token));
        try {
            eventually(() -> sessionSockets() == 1, "the socket opens as the session's");
        } finally {
            ws.abort();
        }
    }

    @Test
    void aLogoutEndsTheSessionAndDropsTheCookie() throws Exception {
        start();
        String token = token(login("Wren"));
        HttpResponse<String> out = send("POST", "/api/auth/logout", "{}", "Cookie", cookie(token));
        assertEquals(200, out.statusCode());
        assertTrue(setCookie(out).startsWith(StaffAuth.COOKIE + "=; Path=/; Max-Age=0;"), setCookie(out));
        assertEquals(List.of("s1 logout"), api.ends);
        assertFalse(status("Cookie", cookie(token)).path("authed").asBoolean());
    }

    @Test
    void aLoginEndsTheSessionTheBrowserHadBefore() throws Exception {
        start();
        String first = token(login("Wren"));
        String second = token(login("Kestrel", "Cookie", cookie(first)));
        assertFalse(first.equals(second), "a new token");
        assertEquals(List.of("s1 logout"), api.ends);
        assertFalse(status("Cookie", cookie(first)).path("authed").asBoolean());
        assertTrue(status("Cookie", cookie(second)).path("authed").asBoolean());
    }

    @Test
    void aSessionTheApiRevokedIsLoggedOutAtOnce() throws Exception {
        start();
        String token = token(login("Kestrel"));
        assertTrue(status("Cookie", cookie(token)).path("authed").asBoolean());
        api.revoke("Kestrel");
        HttpResponse<String> after = send("GET", "/api/auth/status", null, "Cookie", cookie(token));
        assertFalse(MAPPER.readTree(after.body()).path("authed").asBoolean(), "a status asks the API");
        assertTrue(setCookie(after).contains("Max-Age=0"), "and drops the cookie: " + setCookie(after));
        WebSocket ws = socket("/api/ws", "Cookie", cookie(token));
        try {
            Thread.sleep(300);
            assertEquals(0, sessionSockets(), "a socket opens as the public's");
        } finally {
            ws.abort();
        }
    }

    @Test
    void aTokenAnywhereButTheCookieIsNoSession() throws Exception {
        start();
        String token = token(login("Kestrel"));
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
        WebSocket ws = socket("/api/ws?" + StaffAuth.COOKIE + "=" + token, "Authorization", "Bearer " + token);
        try {
            Thread.sleep(300);
            assertEquals(0, sessionSockets(), "a socket with the token in its URL is the public's");
        } finally {
            ws.abort();
        }

        HttpResponse<String> garbage = send("GET", "/api/auth/status", null, "Cookie", cookie("garbage"));
        assertFalse(MAPPER.readTree(garbage.body()).path("authed").asBoolean());
        assertTrue(
                setCookie(garbage).contains("Max-Age=0"), "a cookie no session has is dropped: " + setCookie(garbage));
        assertFalse(
                status("Cookie", cookie("A".repeat(43))).path("authed").asBoolean(),
                "a token the API never handed out");
        assertEquals(
                401,
                send("GET", "/api/auth/player?world=1&public=1", null, "Cookie", cookie("A".repeat(43)))
                        .statusCode());
    }
}
