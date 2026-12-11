package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.social.Wire;
import fastrsc.map.MapToken;
import fastrsc.server.social.MapSession;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HexFormat;
import java.util.List;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * Map tokens as the website mints them ({@code POST /api/map/token}, docs/2026-11-24-world-map.md §7.2): a signed-in
 * session's name its session and when the logins last answered for it; the session's end, and a change of what its
 * tokens name, are told the worlds on the bus at once, which end its links; so many a minute of a login and of an
 * address. A deliberate deviation (design §2, D-map-link).
 *
 * <p>The right to play from the map ({@code ctl}, §7.8): a signed-in owner's characters, a staff member's own, none for
 * the public or a banned user. A deliberate deviation (design §2, D-map-control).
 */
class MapTokenTest {

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    private void start(String... settings) throws Exception {
        List<String> all = new ArrayList<>(List.of("map.link_origin = ws://127.0.0.1:9"));
        all.addAll(List.of(settings));
        f = new WebFixture(dir, all.toArray(String[]::new));
        f.start();
        f.linked(1, "radium", "radium-1");
    }

    private HttpResponse<String> mint(@Nullable String cookie, String body) throws Exception {
        return cookie == null ? f.send("POST", "/api/map/token", body) : f.send("POST", "/api/map/token", body, "Cookie", cookie);
    }

    /** A minted token's claims. */
    private static JsonNode claims(HttpResponse<String> r) {
        assertEquals(200, r.statusCode(), r.body());
        String token = WebFixture.MAPPER.readTree(r.body()).path("token").asString();
        String[] parts = token.split("\\.");
        return WebFixture.MAPPER.readTree(new String(Base64.getUrlDecoder().decode(parts[2]), StandardCharsets.UTF_8));
    }

    /** The bus's news of the session of key {@code key}, oldest first. */
    private List<MapSession> news(String key) throws Exception {
        List<MapSession> out = new ArrayList<>();
        for (String hex : f.query("SELECT encode(body, 'hex') FROM bus_messages WHERE kind = " + Wire.MAP_SESSION + " ORDER BY id")) {
            MapSession s = Wire.mapSession(HexFormat.of().parseHex(hex));
            if (s.key().equals(key)) {
                out.add(s);
            }
        }
        return out;
    }

    private String sessionOf(String account) throws Exception {
        return f.query("SELECT s.id FROM website_sessions s JOIN accounts a ON a.user_id = s.user_id WHERE a.username = '" + account
                + "' ORDER BY s.created_ms DESC LIMIT 1").getFirst();
    }

    @Test
    void aSessionsTokenNamesItAndItsLogoutIsToldTheWorlds() throws Exception {
        start();
        long now = System.currentTimeMillis() / 1000;
        JsonNode open = claims(mint(null, "{\"realm\":\"radium\"}"));
        assertFalse(open.has("s"), "the public's token names no session");
        assertTrue(open.path("e").asLong() <= now + MapToken.LIFETIME_S + 1, open.toString());

        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        JsonNode mine = claims(mint(cookie, "{\"realm\":\"radium\"}"));
        String key = MapSession.key(sessionOf("Wren"));
        assertEquals(key, mine.path("s").asString(), "a session's token names it by its key");
        assertTrue(mine.path("k").asLong() > 0, "and when the logins answered for it");
        assertEquals(List.of(), news(key));

        assertEquals(200, f.send("POST", "/api/auth/logout", "{}", "Cookie", cookie).statusCode());
        List<MapSession> told = news(key);
        assertEquals(1, told.size(), told.toString());
        assertTrue(told.getFirst().ended(), "its end told the worlds as it is written");
    }

    @Test
    void aChangeOfWhatASessionsTokensNameIsToldTheWorlds() throws Exception {
        start();
        String staff = WebFixture.cookie(WebFixture.token(f.login("Kestrel")));
        JsonNode before = claims(mint(staff, "{\"realm\":\"radium\"}"));
        String key = MapSession.key(sessionOf("Kestrel"));
        f.operator.accounts().setGroup("Kestrel", "Admin", false);
        List<MapSession> told = news(key);
        assertEquals(1, told.size(), "a rank change tells the worlds as it is written: " + told);
        assertFalse(told.getFirst().ended());
        assertTrue(told.getFirst().atMs() > before.path("k").asLong(), "the token answered for before it is refused");

        JsonNode after = claims(mint(staff, "{\"realm\":\"radium\",\"fresh\":true}"));
        assertTrue(after.path("k").asLong() >= told.getFirst().atMs(), "a fresh token is answered for after the change");
        long until = System.nanoTime() + 10_000_000_000L;
        while (news(key).size() < 2 && System.nanoTime() < until) {
            Thread.sleep(50);
        }
        told = news(key);
        assertEquals(2, told.size(), "the website tells of the change it found as it answered: " + told);
        assertTrue(after.path("k").asLong() >= told.getLast().atMs(), "which the fresh token is not refused by");

        String player = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        claims(mint(player, "{\"realm\":\"radium\"}"));
        String wren = MapSession.key(sessionOf("Wren"));
        f.operator.accounts().ban("Wren", 60, "operator");
        assertEquals(1, news(wren).size(), "a ban tells the worlds");
    }

    @Test
    void aLoginIsMintedSoManyTokensAMinute() throws Exception {
        start("site.map_tokens_per_minute = 2");
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        int refused = 0;
        HttpResponse<String> last = null;
        // Five within at most two of the limit's minutes: at least one is past two a minute.
        for (int i = 0; i < 5; i++) {
            HttpResponse<String> r = mint(cookie, "{\"realm\":\"radium\"}");
            if (r.statusCode() == 429) {
                refused++;
                last = r;
            } else {
                assertEquals(200, r.statusCode(), r.body());
            }
        }
        assertTrue(refused >= 1, "refused past the limit");
        assertTrue(last.headers().firstValue("Retry-After").isPresent());
        assertEquals("no-store", last.headers().firstValue("Cache-Control").orElse(""));
        assertEquals("rate_limited", WebFixture.MAPPER.readTree(last.body()).path("error").asString());
    }

    @Test
    void anAddressIsMintedSoManyTokensAMinute() throws Exception {
        start("site.map_tokens_per_address_minute = 3");
        int refused = 0;
        for (int i = 0; i < 7; i++) {
            HttpResponse<String> r = mint(null, "{\"realm\":\"radium\"}");
            if (r.statusCode() == 429) {
                refused++;
            } else {
                assertEquals(200, r.statusCode(), r.body());
            }
        }
        assertTrue(refused >= 1, "refused past the limit, signed in or not");
    }

    private static List<String> control(JsonNode claims) {
        List<String> out = new ArrayList<>();
        claims.path("ctl").forEach(n -> out.add(n.asString()));
        return out;
    }

    @Test
    void aSignedInTokenMayPlayItsOwnCharactersAndNoneOnceBanned() throws Exception {
        start();
        assertFalse(claims(mint(null, "{\"realm\":\"radium\"}")).has("ctl"), "the public's token plays nothing");

        String player = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        JsonNode wren = claims(mint(player, "{\"realm\":\"radium\"}"));
        assertEquals(List.of("Wren"), control(wren), "an owner plays their characters: " + wren);

        String staff = WebFixture.cookie(WebFixture.token(f.login("Kestrel")));
        JsonNode kestrel = claims(mint(staff, "{\"realm\":\"radium\"}"));
        assertEquals(List.of("Kestrel"), control(kestrel), "staff play their own characters alone: " + kestrel);

        f.operator.accounts().ban("Wren", 60, "operator");
        JsonNode banned = claims(mint(player, "{\"realm\":\"radium\",\"fresh\":true}"));
        assertEquals(List.of(), control(banned), "a banned user plays nothing: " + banned);
    }
}
