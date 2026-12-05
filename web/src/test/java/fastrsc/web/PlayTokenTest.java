package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.SessionTokens;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HexFormat;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The browser client's login tokens as the website mints them ({@code POST /api/play/token}): only for a signed-in
 * session's own character, by a write the site's own pages make (JSON, the site's origin), for a world the browser
 * client plays in the character's realm, never stored or cached by the browser, at most so many a minute of a user, none
 * for a banned user, and every one of the user's revoked by a logout. The browser client signs its link in with one
 * in HELLO: a deliberate deviation (design §2, D-browser-link).
 */
class PlayTokenTest {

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
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "");
        Files.writeString(dir.resolve("web.txt"), "1 ws://127.0.0.1:9/\n");
        List<String> all = new java.util.ArrayList<>(List.of("map.play_client = client", "map.play_addresses = web.txt"));
        all.addAll(List.of(settings));
        f = new WebFixture(dir, all.toArray(String[]::new));
        f.start();
        f.query("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 1, id, 'Authentic 1', 0,"
                + " false, now(), now() FROM realms WHERE name = 'radium' RETURNING number");
    }

    /** A character of {@code account} in {@code realm}, made for the test as the realm's registration makes one. */
    private long character(String account, String realm) throws Exception {
        return character(f, account, realm);
    }

    /** As above, on fixture {@code f}. */
    static long character(WebFixture f, String account, String realm) throws Exception {
        f.query("INSERT INTO realms (name) VALUES ('" + realm + "') ON CONFLICT (name) DO NOTHING RETURNING id");
        return Long.parseLong(f.query("INSERT INTO characters (account_id, realm, last_login_ws, last_ip,"
                + " hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id,"
                + " quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted,"
                + " inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style,"
                + " fatigue, x, y) SELECT a.id, r.id, 0, '0.0.0.0', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{}', '{}', array_fill(1, ARRAY[18]), array_fill(1, ARRAY[18]), array_fill(0::bigint, ARRAY[18]),"
                + " 0, 0, 0, 0, 0, 0, 122, 648 FROM accounts a, realms r WHERE a.username = '" + account + "' AND r.name = '"
                + realm + "' RETURNING id").getFirst());
    }

    private HttpResponse<String> mint(String cookie, int world, String character, String... headers) throws Exception {
        String[] all = new String[headers.length + 2];
        all[0] = "Cookie";
        all[1] = cookie;
        System.arraycopy(headers, 0, all, 2, headers.length);
        return f.send("POST", "/api/play/token", "{\"world\":" + world + ",\"character\":\"" + character + "\"}", all);
    }

    private long tokens() throws Exception {
        return Long.parseLong(f.query("SELECT count(*) FROM session_tokens").getFirst());
    }

    @Test
    void a_token_is_minted_for_a_signed_in_users_own_character_alone() throws Exception {
        start();
        character("Wren", "radium");
        character("Kestrel", "radium");
        String wren = "Wren";
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));

        assertEquals(401, f.send("POST", "/api/play/token", "{\"world\":1,\"character\":\"Wren\"}").statusCode(),
                "no session, no token");
        assertEquals(403, f.send("POST", "/api/play/token", null, "Cookie", cookie).statusCode(), "a write carries JSON");
        assertEquals(403, mint(cookie, 1, wren, "Origin", "https://elsewhere.example").statusCode(), "another site's page");

        HttpResponse<String> r = mint(cookie, 1, wren);
        assertEquals(200, r.statusCode(), r.body());
        assertEquals("no-store", r.headers().firstValue("Cache-Control").orElse(""));
        JsonNode body = WebFixture.MAPPER.readTree(r.body());
        assertEquals("Wren", body.path("account").asString());
        String token = body.path("token").asString();
        assertTrue(SessionTokens.shaped(token), token.length() + " characters");
        assertEquals(List.of("browser radium " + HexFormat.of().formatHex(SessionTokens.digest(token)) + " true"),
                f.query("SELECT t.kind, r.name, encode(t.token_hash, 'hex'), t.website_session = s.id FROM session_tokens t"
                        + " JOIN realms r ON r.id = t.realm JOIN website_sessions s ON s.user_id = t.user_id"),
                "kept as its SHA-256 alone, of the realm, bound to the session that minted it");
        assertEquals(1, Long.parseLong(f.query("SELECT expires_ms - created_ms FROM session_tokens").getFirst()) / 120_000,
                "open for two minutes unused");

        assertEquals(404, mint(cookie, 1, "Kestrel").statusCode(), "another user's character");
        assertEquals(404, mint(cookie, 1, "Nobody").statusCode(), "no account of that name");
        assertEquals(404, mint(cookie, 2, wren).statusCode(), "a world the browser client does not play");
        assertEquals(1, tokens());
        assertEquals(200, mint(cookie, 1, "wREN").statusCode(), "the account's name in any case");
        assertEquals(2, tokens());

        String again = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        assertEquals(200, mint(again, 1, wren).statusCode());
        assertEquals(200, f.send("POST", "/api/auth/logout", "{}", "Cookie", cookie).statusCode());
        assertEquals(1, tokens(), "a logout revokes its own session's tokens, not another session's of the user");
        f.operator.accounts().ban("Wren", 60, "operator");
        assertEquals(0, tokens(), "a ban revokes them");
        assertEquals(403, mint(again, 1, wren).statusCode(), "and a banned user is minted none");
    }

    @Test
    void a_user_is_minted_so_many_tokens_a_minute() throws Exception {
        start("site.play_tokens_per_minute = 2");
        character("Wren", "radium");
        String wren = "Wren";
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        int refused = 0;
        HttpResponse<String> last = null;
        // Five within at most two of the limit's minutes: at least one is past two a minute.
        for (int i = 0; i < 5; i++) {
            HttpResponse<String> r = mint(cookie, 1, wren);
            if (r.statusCode() == 429) {
                refused++;
                last = r;
            } else {
                assertEquals(200, r.statusCode(), r.body());
            }
        }
        assertTrue(refused >= 1, "refused past the limit");
        assertTrue(last.headers().firstValue("Retry-After").isPresent());
        assertEquals("rate_limited", WebFixture.MAPPER.readTree(last.body()).path("error").asString());
    }
}
