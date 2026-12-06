package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.staff.StaffRules;
import java.net.http.HttpResponse;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The staff character page's reads over a real database ({@link WebFixture}): who it is for any staff member, what it
 * holds from Moderator up, its addresses for Admins alone, its hand-overs and game log lines by the kinds the caller
 * reads, a player refused everything, one staff row a read naming the account, and no row's id anywhere.
 */
class StaffCharacterTest {

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    private static final Set<String> GAME_IDS = Set.of("state.quests[].id");

    private String cookie(String name) throws Exception {
        return WebFixture.cookie(WebFixture.token(f.login(name)));
    }

    private JsonNode read(String path, String cookie, int status) throws Exception {
        HttpResponse<String> r = f.get(path, "Cookie", cookie);
        assertEquals(status, r.statusCode(), path + ": " + r.body());
        assertEquals("no-store", r.headers().firstValue("Cache-Control").orElse(""), path);
        JsonNode body = WebFixture.MAPPER.readTree(r.body());
        HomeEndpointsTest.assertNoId(body, path, GAME_IDS);
        return body;
    }

    /** The last staff read's operation and the account it names, a space between. */
    private List<String> lastRead() throws Exception {
        return f.query("SELECT s.detail ->> 'op', coalesce(a.username, '') FROM staff_actions s LEFT JOIN accounts a ON a.id = s.account_id"
                + " WHERE s.action = 'staff_read' ORDER BY s.at DESC, s.id DESC LIMIT 1");
    }

    private static List<String> texts(JsonNode lines, String field) {
        List<String> out = new ArrayList<>();
        lines.forEach(l -> out.add(l.path(field).asString()));
        return out;
    }

    @Test
    void eachRankReadsWhatItsCapabilitiesGive() throws Exception {
        f = new WebFixture(dir);
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.operator.accounts().create("Owl", WebFixture.PASSWORD, "10.5.5.5");
        f.operator.accounts().setGroup("Owl", Integer.toString(StaffRules.PLAYER_MOD), false);
        f.operator.accounts().create("Sparrow", WebFixture.PASSWORD, "10.4.4.4");
        f.start();
        StaffEndpointsTest.character(f, "Wren");
        StaffEndpointsTest.character(f, "Sparrow");
        String wren = "(SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren')";
        String sparrow = "(SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Sparrow')";
        f.query("INSERT INTO cache_keys (name) VALUES ('famcrest_gauntlets') ON CONFLICT DO NOTHING RETURNING id");
        f.query("UPDATE accounts SET creation_ip = '10.9.9.9' WHERE username = 'Wren' RETURNING id");
        f.query("UPDATE characters SET last_ip = '10.8.8.8', cache_key = ARRAY[(SELECT id FROM cache_keys"
                + " WHERE name = 'famcrest_gauntlets')], cache_type = '{0}', cache_value = '{2}' WHERE id = " + wren + " RETURNING id");
        // World 1's row, as its first boot writes it: a character's log reads its realm's worlds.
        f.query("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 1, id, '1', 0, false, now(), now()"
                + " FROM realms WHERE name = 'radium' RETURNING number");
        long now = System.currentTimeMillis() / 1000;
        f.query("INSERT INTO handovers (at, realm, world, save_pass, pairing, giver, taker, item_id, noted, amount, cause)"
                + " SELECT now() - interval '1 minute', ch.realm, 1, 1, 77, " + wren + ", " + sparrow + ", 10, false, 500, 'trade'"
                + " FROM characters ch WHERE ch.id = " + wren + " RETURNING pairing");
        f.query("INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, target, message, detail) VALUES (" + now + ", "
                + now + ", 1, 'trade', ARRAY[" + now + "]::bigint[], ARRAY[" + wren + "]::bigint[], ARRAY[" + sparrow + "]::bigint[],"
                + " ARRAY[NULL]::text[], ARRAY['{\"player1_items\": \"10:500,\", \"player2_items\": \"\", \"player1_ip\": \"10.8.8.8\"}'::jsonb])"
                + " RETURNING to_ws");
        f.query("INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) VALUES (" + (now - 5) + ", " + (now - 5)
                + ", 1, 'chat', ARRAY[" + (now - 5) + "]::bigint[], ARRAY[" + wren + "]::bigint[], ARRAY['hello']) RETURNING to_ws");
        String player = cookie("Wren");
        String playerMod = cookie("Owl");
        String mod = cookie("Kestrel");
        String admin = cookie("Heron");
        String base = "/api/staff/characters/radium/";

        // A player: refused everything, whether or not the name is a character's.
        for (String path : List.of("wren", "nobody", "wren/staff", "wren/sessions", "wren/handovers", "wren/log", "wren/live")) {
            assertEquals("forbidden", read(base + path, player, 403).path("error").asString(), path);
        }

        // A Player Moderator: who it is, nothing it holds; the chat lines and the staff rows, not its sessions or trades.
        JsonNode pm = read(base + "WREN", playerMod, 200);
        assertEquals("Wren", pm.path("identity").path("account").asString());
        assertEquals("radium", pm.path("identity").path("realm").asString());
        assertTrue(pm.path("state").isNull(), "no stored state below character: " + pm);
        assertTrue(pm.path("identity").path("creationIp").isNull() && pm.path("identity").path("lastIp").isNull());
        assertEquals(List.of("character_page Wren"), lastRead(), "the lookup's staff row names the account");
        assertEquals(List.of("chat"), texts(read(base + "wren/log", playerMod, 200).path("lines"), "kind"));
        read(base + "wren/staff", playerMod, 200);
        for (String path : List.of("wren/sessions", "wren/handovers", "wren/live")) {
            assertEquals("forbidden", read(base + path, playerMod, 403).path("error").asString(), path);
        }
        assertEquals("forbidden", read(base + "wren/log?kinds=trade", playerMod, 403).path("error").asString(), "trades need logs_play");

        // A Moderator: the stored character, its hand-overs and trades; no address.
        JsonNode m = read(base + "wren", mod, 200);
        JsonNode state = m.path("state");
        assertTrue(state.path("inventory").size() > 0 && state.path("bank").size() > 0 && state.path("skills").size() == 18, m.toString());
        assertEquals("famcrest_gauntlets int 2", state.path("cache").path(0).path("key").asString() + " "
                + state.path("cache").path(0).path("type").asString() + " " + state.path("cache").path(0).path("value").asString());
        assertFalse(m.toString().contains("10.9.9.9") || m.toString().contains("10.8.8.8"), "no address below see_private: " + m);
        JsonNode handovers = read(base + "wren/handovers", mod, 200).path("handovers");
        assertEquals(1, handovers.size(), handovers.toString());
        assertEquals("true Sparrow 10 500 trade", handovers.path(0).path("gave").asBoolean() + " " + handovers.path(0).path("other").asString()
                + " " + handovers.path(0).path("item").asInt() + " " + handovers.path(0).path("amount").asLong() + " "
                + handovers.path(0).path("cause").asString());
        assertEquals(1, read("/api/staff/characters/radium/sparrow/handovers", mod, 200).path("handovers").size(), "the taker's too");
        JsonNode lines = read(base + "wren/log", mod, 200).path("lines");
        assertEquals(List.of("trade", "chat"), texts(lines, "kind"), "newest first");
        JsonNode trade = lines.path(0);
        assertEquals("Wren Sparrow", trade.path("actor").asString() + " " + trade.path("target").asString());
        assertEquals(500, trade.path("actorItems").path(0).path("amount").asLong());
        assertFalse(trade.toString().contains("10.8.8.8"), "a trade's addresses below see_private: " + trade);
        assertEquals(List.of("chat"), texts(read(base + "wren/log?kinds=chat", mod, 200).path("lines"), "kind"));
        assertEquals("not_found", read(base + "nobody", mod, 404).path("error").asString());
        assertEquals("not_found", read("/api/staff/characters/kimchi/wren", mod, 404).path("error").asString(), "no character in that realm");

        // An Admin: the addresses.
        JsonNode a = read(base + "wren", admin, 200).path("identity");
        assertEquals("10.9.9.9 10.8.8.8", a.path("creationIp").asString() + " " + a.path("lastIp").asString());
    }
}
