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
 * another's ({@code /api/me/characters/{realm}/{name}}), and the site's facts ({@code /api/site}).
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
        return Long.parseLong(f.query("INSERT INTO characters (account_id, realm, last_login_ws, last_ip,"
                + " hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id,"
                + " quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted,"
                + " inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style,"
                + " fatigue, x, y) SELECT a.id, r.id, 1700000000, '0.0.0.0', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{10,401}', '{5,1}', '{f,f}', '{f,t}', array_fill(" + level + ", ARRAY[18]), array_fill(" + level
                + ", ARRAY[18]), array_fill(" + (level * 1000L) + "::bigint, ARRAY[18]), 0, 0, 0, 0, 0, 0, 122, 648"
                + " FROM accounts a, realms r WHERE a.username = '" + account + "' AND r.name = 'radium' RETURNING id")
                .getFirst());
    }

    @Test
    void aUsersCharacterInFullAndNoneOfAnothers() throws Exception {
        f = new WebFixture(dir);
        f.start();
        character("Wren", 40);
        character("Kestrel", 60);
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));

        HttpResponse<String> mine = f.get("/api/me/characters/radium/wREN", "Cookie", cookie);
        assertEquals(200, mine.statusCode(), mine.body());
        assertEquals("no-store", mine.headers().firstValue("Cache-Control").orElse(""));
        JsonNode c = WebFixture.MAPPER.readTree(mine.body());
        assertEquals("Wren", c.path("account").asString(), "the name in any case, as the account spells it");
        assertEquals("radium", c.path("realm").asString());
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
        assertNoId(me, "/api/me");
        assertTrue(c.path("id").isMissingNode(), "the character's detail names it, by its account and realm: " + c);
        assertEquals(122, c.path("x").asInt());
        assertEquals(648, c.path("y").asInt());

        HttpResponse<String> theirs = f.get("/api/me/characters/radium/Kestrel", "Cookie", cookie);
        assertEquals(404, theirs.statusCode(), theirs.body());
        assertEquals("not_found", WebFixture.MAPPER.readTree(theirs.body()).path("error").asString());
        assertEquals(404, f.get("/api/me/characters/elsewhere/Wren", "Cookie", cookie).statusCode(), "none in that realm");
        assertEquals(401, f.get("/api/me/characters/radium/Wren").statusCode(), "nobody's without a session");
    }

    /** A user's handle: 8 characters of the base32 alphabet without i, l, o and u. */
    static final java.util.regex.Pattern HANDLE = java.util.regex.Pattern.compile("[0-9a-hjkmnp-tv-z]{8}");

    /** The fields that name a user, which name one by its handle alone: one, or a list of them. */
    private static final java.util.Set<String> USERS = java.util.Set.of("handle", "user", "issuerUser", "users", "gone", "found");

    /** {@link #assertNoId(JsonNode, String, java.util.Set)} with no id allowed. */
    static void assertNoId(JsonNode node, String what) {
        assertNoId(node, what, java.util.Set.of());
    }

    /**
     * No field of {@code node} is a database id: nothing called {@code id} or {@code *Id} but at the paths {@code allowed}
     * (fields joined by {@code .}, an array's items {@code []}: {@code characters[].id}), whose numbers are no row's (a
     * game item's, a random handle, a released launcher's number); and every field that names a user ({@link #USERS})
     * names it by its handle, never a number.
     */
    static void assertNoId(JsonNode node, String what, java.util.Set<String> allowed) {
        walk(node, "", what, allowed);
    }

    private static void walk(JsonNode node, String path, String what, java.util.Set<String> allowed) {
        if (node.isObject()) {
            for (String field : node.propertyNames()) {
                String at = path.isEmpty() ? field : path + "." + field;
                JsonNode value = node.get(field);
                assertTrue(allowed.contains(at) || !field.equals("id") && !field.endsWith("Id"), what + " carries " + at + ": " + node);
                if (USERS.contains(field)) {
                    handles(value, what + " " + at);
                }
                walk(value, at, what, allowed);
            }
        } else if (node.isArray()) {
            for (JsonNode n : node) {
                walk(n, path + "[]", what, allowed);
            }
        }
    }

    /** {@code value} a user's handle, a list of them, null, or an object (the user itself, walked apart). */
    private static void handles(JsonNode value, String what) {
        if (value.isArray()) {
            value.forEach(v -> handles(v, what));
        } else if (!value.isNull() && !value.isObject()) {
            assertTrue(value.isString() && HANDLE.matcher(value.asString()).matches(), what + " is no handle: " + value);
        }
    }

    @Test
    void aNewCharacterIsCombatLevelThree() throws Exception {
        f = new WebFixture(dir);
        f.start();
        f.query("INSERT INTO characters (account_id, realm, last_login_ws, last_ip,"
                + " hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id,"
                + " quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted,"
                + " inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style,"
                + " fatigue, x, y) SELECT a.id, r.id, 1700000000, '0.0.0.0', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{}', '{}', '{1,1,1,10,1,1,1,1,1,1,1,1,1,1,1,1,1,1}', '{1,1,1,10,1,1,1,1,1,1,1,1,1,1,1,1,1,1}',"
                + " array_fill(0::bigint, ARRAY[18]), 0, 0, 0, 0, 0, 0, 122, 648"
                + " FROM accounts a, realms r WHERE a.username = 'Wren' AND r.name = 'radium' RETURNING id");
        String cookie = WebFixture.cookie(WebFixture.token(f.login("Wren")));
        JsonNode me = WebFixture.MAPPER.readTree(f.get("/api/me", "Cookie", cookie).body());
        assertEquals(3, me.path("user").path("accounts").get(0).path("characters").get(0).path("combatLevel").asInt(), me.toString());
    }

    @Test
    void theSiteNamesEachRealmsLabelAndItsConfsFacts() throws Exception {
        f = new WebFixture(dir, "site.realm.radium.label = Authentic", "site.realm.radium.label_href = /faq#authentic");
        f.start();
        HttpResponse<String> r = f.get("/api/site");
        assertEquals("public, max-age=60", r.headers().firstValue("CDN-Cache-Control").orElse(""));
        JsonNode site = WebFixture.MAPPER.readTree(r.body());
        JsonNode realm = site.path("realms").get(0);
        assertEquals("radium", realm.path("realm").asString(), site.toString());
        assertEquals("Authentic", realm.path("label").asString());
        assertEquals("/faq#authentic", realm.path("labelHref").asString());
        assertEquals(640, realm.path("tickMs").asInt(), "the conf's game_tick");
        assertEquals(18, realm.path("skills").asInt());
        assertEquals("[]", realm.path("modes").toString(), "a conf that makes no iron men");
        assertEquals(1.0, realm.path("combatXpRate").asDouble());
        assertEquals(300, site.path("onlineLimit").asInt(), "the sign-up policy's default online limit");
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
