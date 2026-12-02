package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.http.HttpResponse;
import java.nio.file.Path;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The home page's own reads over a real database ({@link WebFixture}): a character of the user's in full and none of
 * another's ({@code /api/me/characters/{id}}), and the site's facts ({@code /api/site}).
 */
class HomeEndpointsTest {

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    /** A character of {@code account} in the fixture's realm: every skill at {@code level}, wearing item 401 of two. */
    private long character(String account, int level) throws Exception {
        return Long.parseLong(f.query("INSERT INTO characters (account_id, realm, created_ws, creation_ip, last_login_ws, last_ip,"
                + " hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id,"
                + " quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted,"
                + " inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style,"
                + " fatigue, x, y) SELECT a.id, r.id, 1700000000, '0.0.0.0', 1700000000, '0.0.0.0', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{10,401}', '{5,1}', '{f,f}', '{f,t}', array_fill(" + level + ", ARRAY[18]), array_fill(" + level
                + ", ARRAY[18]), array_fill(" + (level * 1000L) + "::bigint, ARRAY[18]), 0, 0, 0, 0, 0, 0, 122, 648"
                + " FROM accounts a, realms r WHERE a.username = '" + account + "' AND r.name = 'authentic' RETURNING id")
                .getFirst());
    }

    @Test
    void aUsersCharacterInFullAndNoneOfAnothers() throws Exception {
        f = new WebFixture(dir);
        f.start();
        long wren = character("Wren", 40);
        long kestrel = character("Kestrel", 60);
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));

        HttpResponse<String> mine = f.get("/api/me/characters/" + wren, "Cookie", cookie);
        assertEquals(200, mine.statusCode(), mine.body());
        assertEquals("no-store", mine.headers().firstValue("Cache-Control").orElse(""));
        JsonNode c = WebFixture.MAPPER.readTree(mine.body());
        assertEquals("Wren", c.path("account").asString());
        assertEquals("authentic", c.path("realm").asString());
        assertEquals(18, c.path("skillMax").size());
        assertEquals(40, c.path("skillMax").get(0).asInt());
        assertEquals(10_000, c.path("skillXp").get(17).asLong(), "whole experience, the stored quarter points over 4");
        assertEquals(1, c.path("worn").size(), "the worn item, not the one carried: " + c.path("worn"));
        assertEquals(401, c.path("worn").get(0).path("id").asInt());
        assertEquals(2, c.path("inventory").size());
        assertTrue(c.path("inventory").get(1).path("worn").asBoolean());
        assertEquals(0, c.path("bank").size());
        assertEquals(50, c.path("combatLevel").asInt(), "(80 + 80) / 4 + (40 + 40) / 8");
        JsonNode me = WebFixture.MAPPER.readTree(f.get("/api/me", "Cookie", cookie).body());
        JsonNode listed = me.path("user").path("accounts").get(0).path("characters").get(0);
        assertEquals(50, listed.path("combatLevel").asInt(), "the game's combat level of the max levels: " + listed);
        assertEquals(122, c.path("x").asInt());
        assertEquals(648, c.path("y").asInt());

        HttpResponse<String> theirs = f.get("/api/me/characters/" + kestrel, "Cookie", cookie);
        assertEquals(404, theirs.statusCode(), theirs.body());
        assertEquals("not_found", WebFixture.MAPPER.readTree(theirs.body()).path("error").asString());
        assertEquals(401, f.get("/api/me/characters/" + wren).statusCode(), "nobody's without a session");
    }

    @Test
    void aNewCharacterIsCombatLevelThree() throws Exception {
        f = new WebFixture(dir);
        f.start();
        f.query("INSERT INTO characters (account_id, realm, created_ws, creation_ip, last_login_ws, last_ip,"
                + " hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id,"
                + " quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted,"
                + " inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style,"
                + " fatigue, x, y) SELECT a.id, r.id, 1700000000, '0.0.0.0', 1700000000, '0.0.0.0', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{}', '{}', '{1,1,1,10,1,1,1,1,1,1,1,1,1,1,1,1,1,1}', '{1,1,1,10,1,1,1,1,1,1,1,1,1,1,1,1,1,1}',"
                + " array_fill(0::bigint, ARRAY[18]), 0, 0, 0, 0, 0, 0, 122, 648"
                + " FROM accounts a, realms r WHERE a.username = 'Wren' AND r.name = 'authentic' RETURNING id");
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        JsonNode me = WebFixture.MAPPER.readTree(f.get("/api/me", "Cookie", cookie).body());
        assertEquals(3, me.path("user").path("accounts").get(0).path("characters").get(0).path("combatLevel").asInt(), me.toString());
    }

    @Test
    void theSiteNamesEachRealmsLabelAndItsConfsFacts() throws Exception {
        f = new WebFixture(dir, "site.realm.authentic.label = Authentic");
        f.start();
        JsonNode site = WebFixture.MAPPER.readTree(f.get("/api/site").body());
        JsonNode realm = site.path("realms").get(0);
        assertEquals("authentic", realm.path("realm").asString(), site.toString());
        assertEquals("Authentic", realm.path("label").asString());
        assertEquals(640, realm.path("tickMs").asInt(), "the conf's game_tick");
        assertEquals(18, realm.path("skills").asInt());
        assertEquals("[]", realm.path("modes").toString(), "a conf that makes no iron men");
        assertEquals(1.0, realm.path("combatXpRate").asDouble());
        assertEquals(100, site.path("onlineLimit").asInt(), "the sign-up policy's default online limit");
        f.operator.accounts().users().setPolicy(42, null, null, null);
        assertEquals(42, WebFixture.MAPPER.readTree(f.get("/api/site").body()).path("onlineLimit").asInt(), "as it stands, not a constant");
    }

    @Test
    void aRealmWhoseConfMakesIronMenOffersEveryMode() throws Exception {
        f = WebFixture.ironMen(dir);
        f.start();
        JsonNode realm = WebFixture.MAPPER.readTree(f.get("/api/site").body()).path("realms").get(0);
        assertEquals("[1,2,3]", realm.path("modes").toString(), "Ironman, Ultimate and Hardcore, played or not");
    }
}
