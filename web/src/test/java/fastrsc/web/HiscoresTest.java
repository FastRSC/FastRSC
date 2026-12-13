package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.http.HttpResponse;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * A realm's hiscores ({@code /api/hiscores/{realm}}) over a real database ({@link WebFixture}), ranked as rsc.vet's
 * are, but staff too: no ban in force, no account hidden from the map, no Transfer iron man;
 * Overall by total experience then level; a skill by who reached the limit first, then experience, level 30 up; an
 * NPC by its kills; a mode by the iron man mode; 21 a page, or as many as asked up to 100, a name narrowing the rows. A
 * character's page ({@code /api/hiscores/{realm}/{name}}): its rank in each table, the table's own, and none for a
 * character the hiscores leave out. And how many played a realm lately ({@code /api/activity}).
 */
class HiscoresTest {

    @TempDir
    Path dir;

    private WebFixture f;

    @AfterEach
    void down() {
        if (f != null) {
            f.close();
        }
    }

    /**
     * A character of {@code account}: every skill at {@code level} with {@code xp} whole experience (stored as quarter
     * points), the rest as given in SQL.
     */
    private long character(String account, int level, long xp, String ironMode, String expCapped, String killNpc,
            String killCount, int npcKills) throws Exception {
        return Long.parseLong(f.query("INSERT INTO characters (account_id, realm, last_login_ws, last_ip,"
                + " hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private,"
                + " block_trade, block_duel, camera_auto, one_mouse, sound_off, iron_mode, exp_capped, cache_key, cache_type,"
                + " cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item,"
                + " inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills,"
                + " combat_style, fatigue, x, y) SELECT a.id, r.id, 1700000000, '0.0.0.0', 2, 8, 14, 0, 1, 2,"
                + " true, 0, 0, 0, 0, false, false, false, " + ironMode + ", " + expCapped + ", '{}', '{}', '{}', '{}', '{}', '"
                + killNpc + "', '" + killCount + "', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', array_fill(" + level
                + ", ARRAY[18]), array_fill(" + level + ", ARRAY[18]), array_fill(" + (xp * 4) + "::bigint, ARRAY[18]), 0, 0, 0, "
                + npcKills + ", 0, 0, 122, 648 FROM accounts a, realms r WHERE a.username = '" + account
                + "' AND r.name = 'radium' RETURNING id").getFirst());
    }

    private long plain(String account, int level, long xp) throws Exception {
        return character(account, level, xp, "NULL", "NULL", "{}", "{}", 0);
    }

    private void account(String name) {
        f.operator.accounts().create(name, WebFixture.PASSWORD, "0.0.0.0");
    }

    private JsonNode get(String query) throws Exception {
        HttpResponse<String> r = f.get("/api/hiscores/radium" + query);
        assertEquals(200, r.statusCode(), query + ": " + r.body());
        assertEquals("no-store", r.headers().firstValue("Cache-Control").orElse(""));
        assertEquals("public, max-age=30", r.headers().firstValue("CDN-Cache-Control").orElse(""));
        return WebFixture.MAPPER.readTree(r.body());
    }

    private List<String> npcKills(String name) throws Exception {
        List<String> out = new ArrayList<>();
        standing(name).path("kills").forEach(k -> out.add(k.path("npc").asInt() + ":" + k.path("rank").asInt() + ":"
                + k.path("value").asLong()));
        return out;
    }

    private static List<String> names(JsonNode page) {
        List<String> out = new ArrayList<>();
        page.path("rows").forEach(r -> out.add(r.path("account").asString()));
        return out;
    }

    @Test
    void overallTakesEveryoneStaffTooByTotalExperienceThenLevel() throws Exception {
        f = new WebFixture(dir);
        f.start();
        for (String n : List.of("Helper", "Boss", "Banned", "Hidden", "Transfer", "Tied", "Fresh")) {
            account(n);
        }
        f.operator.accounts().setGroup("Helper", "8", false);
        f.operator.accounts().setGroup("Boss", "1", false);
        f.query("UPDATE users SET banned_until_ms = -1 FROM accounts a WHERE a.user_id = users.id AND a.username = 'Banned'"
                + " RETURNING users.id");
        f.query("UPDATE users SET map_hidden = true FROM accounts a WHERE a.user_id = users.id AND a.username = 'Hidden' RETURNING users.id");
        plain("Wren", 40, 40_000);
        plain("Tied", 40, 50_000);
        plain("Helper", 30, 60_000);
        plain("Boss", 20, 10_000);
        plain("Kestrel", 99, 13_034_431);
        plain("Banned", 99, 13_034_431);
        plain("Hidden", 99, 13_034_431);
        character("Transfer", 99, 13_034_431, "4", "NULL", "{}", "{}", 0);
        long fresh = plain("Fresh", 99, 13_034_431);
        f.query("UPDATE characters SET last_login_ws = 0 WHERE id = " + fresh + " RETURNING id");

        JsonNode overall = get("");
        assertEquals(List.of("Kestrel", "Helper", "Tied", "Wren", "Boss"), names(overall),
                "staff in (Kestrel the fixture's Moderator), Helper over higher levels by experience; the banned, the hidden,"
                        + " Transfer and the never logged in left out");
        JsonNode tied = overall.path("rows").get(2);
        assertEquals(3, tied.path("rank").asInt());
        assertEquals(18 * 40, tied.path("level").asInt());
        assertEquals(18 * 50_000L, tied.path("value").asLong(), "whole experience");
        assertEquals(5, overall.path("total").asInt());
        assertEquals(1, overall.path("pages").asInt());
        assertEquals(21, overall.path("perPage").asInt());
    }

    @Test
    void aSkillRanksWhoReachedTheLimitFirstThenExperienceFromLevelThirty() throws Exception {
        f = new WebFixture(dir);
        f.start();
        for (String n : List.of("Early", "Late", "Low")) {
            account(n);
        }
        plain("Wren", 80, 2_000_000);
        character("Late", 99, 200_000_000, "NULL", "array_fill(900::bigint, ARRAY[18])", "{}", "{}", 0);
        character("Early", 99, 200_000_000, "NULL", "array_fill(500::bigint, ARRAY[18])", "{}", "{}", 0);
        plain("Low", 29, 13_000);
        JsonNode fishing = get("?table=skill:10");
        assertEquals(List.of("Early", "Late", "Wren"), names(fishing), "level 29 not listed");
        assertEquals(99, fishing.path("rows").get(0).path("level").asInt());
        assertEquals(200_000_000L, fishing.path("rows").get(0).path("value").asLong());
    }

    @Test
    void aModeTakesThatIronManMode() throws Exception {
        f = new WebFixture(dir);
        f.start();
        for (String n : List.of("Iron", "Hardcore")) {
            account(n);
        }
        plain("Wren", 50, 100_000);
        character("Iron", 40, 50_000, "1", "NULL", "{}", "{}", 0);
        character("Hardcore", 30, 20_000, "3", "NULL", "{}", "{}", 0);
        assertEquals(List.of("Wren", "Iron", "Hardcore"), names(get("")));
        JsonNode iron = get("?mode=1");
        assertEquals(List.of("Iron"), names(iron));
        assertEquals(1, iron.path("rows").get(0).path("iron").asInt());
        assertEquals(List.of("Hardcore"), names(get("?mode=3")));
        assertEquals(List.of(), names(get("?mode=2")));
    }

    @Test
    void anNpcRanksItsKillsAndEveryNpcTheCharactersKills() throws Exception {
        f = new WebFixture(dir);
        f.start();
        account("Slayer");
        character("Wren", 50, 100_000, "NULL", "NULL", "{477,3}", "{2,900}", 902);
        character("Slayer", 50, 100_000, "NULL", "NULL", "{6,477}", "{5000,9}", 5009);
        plain("Kestrel", 50, 100_000);
        JsonNode kbd = get("?table=npc:477");
        assertEquals(List.of("Slayer", "Wren"), names(kbd));
        assertEquals(9, kbd.path("rows").get(0).path("value").asInt());
        assertEquals(0, kbd.path("rows").get(0).path("level").asInt());
        assertEquals(List.of("Wren"), names(get("?table=npc:3")));
        assertEquals(List.of("Slayer", "Wren"), names(get("?table=npcs")));
        assertEquals(List.of(), names(get("?table=npc:999")));

        // A character's page: its row of every NPC's table, its rank none while it has killed none.
        List<JsonNode> all = new ArrayList<>();
        get("?table=npcs").path("rows").forEach(all::add);
        for (JsonNode row : all) {
            JsonNode npcs = standing(row.path("account").asString()).path("npcs");
            assertEquals(row.path("rank").asInt(), npcs.path("rank").asInt(), row + ": the table's rank");
            assertEquals(row.path("value").asLong(), npcs.path("value").asLong(), row + ": its kills");
            assertEquals(0, npcs.path("level").asInt());
        }
        assertEquals(List.of(1, 5009L), List.of(standing("Slayer").path("npcs").path("rank").asInt(),
                standing("Slayer").path("npcs").path("value").asLong()));
        JsonNode none = standing("Kestrel").path("npcs");
        assertTrue(none.path("rank").isNull(), "no kills, not on the table");
        assertEquals(0, none.path("value").asLong());
        assertEquals(18, standing("Kestrel").path("skills").size(), "the skills, without every NPC's table");
        assertEquals(0, standing("Kestrel").path("kills").size(), "no NPC's table lists it");

        // Each NPC's table that lists it, by NPC id: its rank and kills there.
        for (String name : List.of("Wren", "Slayer")) {
            List<String> tables = new ArrayList<>();
            for (int npc : List.of(3, 6, 477)) {
                List<JsonNode> rows = new ArrayList<>();
                get("?table=npc:" + npc).path("rows").forEach(rows::add);
                rows.stream().filter(r -> r.path("account").asString().equals(name)).findFirst()
                        .ifPresent(r -> tables.add(npc + ":" + r.path("rank").asInt() + ":" + r.path("value").asLong()));
            }
            assertEquals(tables, npcKills(name), name + ": as the NPCs' tables rank it");
        }
        assertEquals(List.of("6:1:5000", "477:1:9"), npcKills("Slayer"));
        assertEquals(List.of("3:1:900", "477:2:2"), npcKills("Wren"));
    }

    @Test
    void twentyOneAPageAndANameFiltersTheTableEachRowItsRank() throws Exception {
        f = new WebFixture(dir);
        f.start();
        for (int i = 0; i < 24; i++) {
            String n = "Rank" + (char) ('A' + i);
            account(n);
            plain(n, 30 + i, 20_000L + i);
        }
        JsonNode first = get("");
        assertEquals(21, first.path("rows").size());
        assertEquals(2, first.path("pages").asInt());
        assertEquals(24, first.path("total").asInt());
        assertEquals("RankX", names(first).getFirst());
        JsonNode second = get("?page=2");
        assertEquals(List.of("RankC", "RankB", "RankA"), names(second));
        assertEquals(22, second.path("rows").get(0).path("rank").asInt());
        JsonNode found = get("?name=ranka");
        assertEquals(List.of("RankA"), names(found), "only the names holding it");
        assertEquals(24, found.path("rows").get(0).path("rank").asInt(), "its rank in the whole table");
        assertEquals(24, found.path("found").asInt(), "the name itself");
        assertEquals(1, found.path("total").asInt());
        JsonNode part = get("?name=NK");
        assertEquals(24, part.path("total").asInt(), "any case, anywhere in the name");
        assertEquals(2, part.path("pages").asInt());
        assertTrue(part.path("found").isNull(), "no name is it exactly");
        JsonNode none = get("?name=Nobody");
        assertTrue(none.path("found").isNull());
        assertEquals(0, none.path("rows").size());
        assertEquals(0, none.path("total").asInt());
        assertEquals(1, none.path("page").asInt());
    }

    @Test
    void aPageHoldsTheRowsAskedForFrom21To100() throws Exception {
        f = new WebFixture(dir);
        f.start();
        for (int i = 0; i < 24; i++) {
            String n = "Rank" + (char) ('A' + i);
            account(n);
            plain(n, 30 + i, 20_000L + i);
        }
        JsonNode ten = get("?per=10");
        assertEquals(21, ten.path("rows").size(), "21 at the fewest");
        assertEquals(21, ten.path("perPage").asInt());
        JsonNode five = get("?per=5&page=2");
        assertEquals(List.of("RankC", "RankB", "RankA"), names(five));
        JsonNode all = get("?per=30");
        assertEquals(24, all.path("rows").size());
        assertEquals(30, all.path("perPage").asInt());
        assertEquals(1, all.path("pages").asInt());
        JsonNode eleven = get("?per=22&page=2");
        assertEquals(List.of("RankB", "RankA"), names(eleven));
        assertEquals(23, eleven.path("rows").get(0).path("rank").asInt());
        assertEquals(100, get("?per=1000").path("perPage").asInt(), "100 at the most");
    }

    private JsonNode standing(String name) throws Exception {
        HttpResponse<String> r = f.get("/api/hiscores/radium/" + name.replace(" ", "%20"));
        assertEquals(200, r.statusCode(), name + ": " + r.body());
        assertEquals("public, max-age=30", r.headers().firstValue("CDN-Cache-Control").orElse(""));
        return WebFixture.MAPPER.readTree(r.body());
    }

    @Test
    void aCharactersPageGivesItsRankInEachTableAsTheTablesDo() throws Exception {
        f = new WebFixture(dir);
        f.start();
        for (String n : List.of("Early", "Late", "Low", "Iron", "Hidden", "Banned", "Transfer", "Fresh", "Big Wren")) {
            account(n);
        }
        f.query("UPDATE users SET map_hidden = true FROM accounts a WHERE a.user_id = users.id AND a.username = 'Hidden' RETURNING users.id");
        f.query("UPDATE users SET banned_until_ms = -1 FROM accounts a WHERE a.user_id = users.id AND a.username = 'Banned'"
                + " RETURNING users.id");
        plain("Wren", 80, 2_000_000);
        plain("Big Wren", 80, 2_000_000);
        character("Late", 99, 200_000_000, "NULL", "array_fill(900::bigint, ARRAY[18])", "{}", "{}", 0);
        character("Early", 99, 200_000_000, "NULL", "array_fill(500::bigint, ARRAY[18])", "{}", "{}", 0);
        plain("Low", 29, 13_000);
        character("Iron", 85, 3_000_000, "1", "NULL", "{}", "{}", 0);
        plain("Hidden", 99, 13_034_431);
        plain("Banned", 99, 13_034_431);
        character("Transfer", 99, 13_034_431, "4", "NULL", "{}", "{}", 0);
        long fresh = plain("Fresh", 99, 13_034_431);
        f.query("UPDATE characters SET last_login_ws = 0 WHERE id = " + fresh + " RETURNING id");

        for (String name : List.of("Early", "Late", "Wren", "Big Wren", "Low", "Iron")) {
            JsonNode c = standing(name);
            assertEquals(name, c.path("account").asString());
            for (String table : List.of("overall", "skill:3", "skill:10")) {
                JsonNode st = table.equals("overall") ? c.path("overall") : c.path("skills").get(Integer.parseInt(table.substring(6)));
                List<JsonNode> rows = new ArrayList<>();
                get("?table=" + table + "&per=100").path("rows").forEach(rows::add);
                JsonNode row = rows.stream().filter(r -> r.path("account").asString().equals(name)).findFirst().orElse(null);
                if (row == null) {
                    assertTrue(st.path("rank").isNull(), name + " " + table + ": not listed, no rank");
                } else {
                    assertEquals(row.path("rank").asInt(), st.path("rank").asInt(), name + " " + table + ": the table's rank");
                    assertEquals(row.path("level").asInt(), st.path("level").asInt(), name + " " + table);
                    assertEquals(row.path("value").asLong(), st.path("value").asLong(), name + " " + table);
                }
            }
            assertEquals(18, c.path("skills").size(), "every skill, in the world's order");
        }
        assertEquals(List.of(4, 5), List.of(standing("Wren").path("overall").path("rank").asInt(),
                standing("Big Wren").path("overall").path("rank").asInt()), "a tie by the character made first");
        assertEquals(1, standing("early").path("skills").get(10).path("rank").asInt(), "any case; the limit reached first");
        assertEquals(1, standing("Iron").path("iron").asInt());
        JsonNode low = standing("Low");
        assertTrue(low.path("skills").get(10).path("rank").isNull(), "under level 30, not on the skill's table");
        assertEquals(29, low.path("skills").get(10).path("level").asInt());
        assertEquals(13_000, low.path("skills").get(10).path("value").asLong());
        for (String none : List.of("Hidden", "Banned", "Transfer", "Fresh", "Nobody", "Kestrel")) {
            HttpResponse<String> r = f.get("/api/hiscores/radium/" + none);
            assertEquals(404, r.statusCode(), none + ": not on the hiscores, no page");
            assertEquals("not_found", WebFixture.MAPPER.readTree(r.body()).path("error").asString());
            assertTrue(r.headers().firstValue("CDN-Cache-Control").isEmpty(), none);
        }
        assertEquals(404, f.get("/api/hiscores/nowhere/Wren").statusCode());
    }

    @Test
    void aTableOrRealmItCannotReadIsRefused() throws Exception {
        f = new WebFixture(dir);
        f.start();
        HttpResponse<String> none = f.get("/api/hiscores/nowhere");
        assertEquals(404, none.statusCode());
        assertTrue(none.headers().firstValue("CDN-Cache-Control").isEmpty(), "an error is kept by no cache");
        for (String q : List.of("?table=skill:99", "?table=fishing", "?table=npc:x", "?mode=4")) {
            HttpResponse<String> r = f.get("/api/hiscores/radium" + q);
            assertEquals(400, r.statusCode(), q + ": " + r.body());
            assertTrue(r.headers().firstValue("CDN-Cache-Control").isEmpty(), q);
            assertEquals("rules", WebFixture.MAPPER.readTree(r.body()).path("error").asString());
        }
    }

    @Test
    void theActivityCountsWhoPlayedInTheLastTwoDays() throws Exception {
        f = new WebFixture(dir);
        f.start();
        account("Gone");
        account("Online");
        long wren = plain("Wren", 30, 20_000);
        long gone = plain("Gone", 30, 20_000);
        long online = plain("Online", 30, 20_000);
        long now = System.currentTimeMillis();
        session(wren, now - 3_600_000, now - 1_800_000);
        session(wren, now - 7_200_000, now - 5_400_000);
        session(gone, now - 5 * 86_400_000L, now - 4 * 86_400_000L);
        session(online, now - 10 * 86_400_000L, null);
        HttpResponse<String> r = f.get("/api/activity");
        assertEquals("public, max-age=60", r.headers().firstValue("CDN-Cache-Control").orElse(""));
        JsonNode a = WebFixture.MAPPER.readTree(r.body());
        assertEquals("radium", a.path("realms").get(0).path("realm").asString());
        JsonNode realm = a.path("realms").get(0);
        assertEquals(2, realm.path("recent").asInt(), "Wren once, and Online still on: " + a);
        assertEquals(3, realm.path("characters").asInt());
        assertTrue(realm.path("upSinceMs").isNull(), "no world up");
        assertEquals(1.0, realm.path("combatXpRate").asDouble());
        assertEquals(1.0, realm.path("skillingXpRate").asDouble());
        assertEquals(48L * 3_600_000L, a.path("windowMs").asLong());
    }

    private void session(long character, long loginMs, Long logoutMs) throws Exception {
        f.query("INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id, character_id, username, ip, port,"
                + " websocket, client_version, android, reconnect, response, logout_ms) SELECT " + loginMs + ", 1, "
                + (loginMs % 100_000) + ", 1, ch.realm, ch.account_id, ch.id, 'x', '0.0.0.0', 1, false, 235, false, false, 0, "
                + logoutMs + " FROM characters ch WHERE ch.id = " + character + " RETURNING login_ms");
    }
}
