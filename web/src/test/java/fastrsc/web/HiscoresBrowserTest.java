package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Objects;
import java.util.stream.IntStream;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The hiscores in a headless Chromium against the website over a real database ({@link WebFixture}), 90 characters on
 * them and one whose user hid their account from the map: off a phone a page holds the rows the table's height fills, 21
 * at the fewest, the card scrolling them in a short window; a resize moves the address to the page holding the first row
 * shown, and the pages at either height hold every rank once, in order. Each name is a link to its character's page,
 * which gives its rank, level and experience in Overall and each skill's table, then its rank and kills in every NPC's and each NPC's it has killed,
 * each table's name a link to it narrowed to the name, the figures right-aligned, the table centred and no wider than
 * 520 px in a wide window; a character the hiscores leave out has no page, as a name of none. Run by {@code :web:browserTest}, which
 * needs a Chromium ({@link Chromium}); each step's capture is in {@code web/build/browser/hiscores/}.
 */
@Tag("browser")
class HiscoresBrowserTest {

    private static final Path SHOTS =
            Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("hiscores");
    private static final int CHARACTERS = 90;
    private static final String ROWS = "document.querySelectorAll('.hs-rows .hs-row:not([aria-hidden])')";
    /** The rows a page holds at the rows' height now (Hiscores.tsx), 21 at the fewest. */
    private static final String FIT = "Math.max(21, Math.floor(document.querySelector('.hs-rows').clientHeight / 34))";
    private static final String RANKS = "[..." + ROWS + "].map(r => Number(r.firstElementChild.innerText.replace(/,/g, '')))";

    @TempDir
    Path dir;

    private WebFixture f;
    private Chromium browser;

    @AfterEach
    void down() {
        if (browser != null) {
            browser.close();
        }
        if (f != null) {
            f.close();
        }
    }

    @Test
    void aPageFillsTheTablesHeightAndEachNameHasItsPage() throws Exception {
        f = new WebFixture(dir);
        f.start();
        // Ranker<g>: level 20 + g % 70 in every skill, 1000 g experience in each, 5 g NPC kills, g of them the King Black
        // Dragon and no cow; Hidden on no hiscores.
        f.query("WITH u AS (INSERT INTO users (label, created_ms, map_hidden) SELECT 'Ranker ' || g, 0, g > " + CHARACTERS
                + " FROM generate_series(1, " + (CHARACTERS + 1) + ") g RETURNING id, label, map_hidden),"
                + " a AS (INSERT INTO accounts (username, username_hash, created_ws, creation_ip, user_id) SELECT"
                + " CASE WHEN map_hidden THEN 'Hidden' ELSE 'Ranker' || substr(label, 8) END, 900000000 + id,"
                + " 1800000000 + substr(label, 8)::int, '0.0.0.0', id FROM u"
                + " RETURNING id, CASE WHEN username = 'Hidden' THEN 99 ELSE substr(username, 7)::int END g)"
                + " INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour, top_colour,"
                + " trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel,"
                + " camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count,"
                + " eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp,"
                + " quest_points, pk_kills, pk_deaths, npc_kills, combat_style, fatigue, x, y) SELECT a.id, r.id, 1700000000,"
                + " '0.0.0.0', 2, 8, 14, 0, 1, 2, true, 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}',"
                + " ARRAY[477, 6], ARRAY[g, 0],"
                + " '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', array_fill(20 + g % 70, ARRAY[18]),"
                + " array_fill(20 + g % 70, ARRAY[18]), array_fill(4000::bigint * g, ARRAY[18]), 0, 0, 0, 5 * g, 0, 0, 122, 648"
                + " FROM a, realms r WHERE r.name = 'radium' RETURNING id");
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));

        // A short window: 21 rows, the card scrolling them.
        browser.viewport(1440, 900, false);
        browser.navigate(site + "/hiscores");
        browser.waitFor(ROWS + ".length === 21");
        assertEquals(21, browser.eval(FIT).asInt(), "fewer than 21 rows' height");
        assertTrue(browser.eval("(r => r.scrollHeight > r.clientHeight)(document.querySelector('.hs-rows'))").asBoolean(),
                "the rows scroll in the card");
        assertEquals(List.of(1, 21), firstAndLast(), "ranks 1 to 21");
        browser.screenshot(SHOTS.resolve("900.png"));

        // A tall one: the rows its height fills, no scroll.
        browser.viewport(1440, 1500, false);
        browser.waitFor(FIT + " > 21 && " + ROWS + ".length === " + FIT);
        int tall = browser.eval(FIT).asInt();
        assertTrue(browser.eval("(r => r.scrollHeight <= r.clientHeight && r.clientHeight - " + ROWS + ".length * 34 < 34)"
                + "(document.querySelector('.hs-rows'))").asBoolean(), "the rows fill the card, no scroll");
        assertEquals(List.of(1, tall), firstAndLast());
        browser.screenshot(SHOTS.resolve("1500.png"));
        assertEquals(ranks(), walk(tall), "every rank once, in order, " + tall + " a page");

        // Page 2 at the tall height, then the short one: the page holding its first row, and back.
        browser.navigate(site + "/hiscores/radium?page=2");
        browser.waitFor(RANKS + "[0] === " + (tall + 1));
        browser.viewport(1440, 900, false);
        int shortPage = tall / 21 + 1;
        browser.waitFor("location.search === '?page=" + shortPage + "' && " + RANKS + "[0] === " + ((shortPage - 1) * 21 + 1));
        assertTrue(browser.eval(RANKS + ".includes(" + (tall + 1) + ")").asBoolean(), "the first row shown still shown");
        browser.viewport(1440, 1500, false);
        int tallPage = (shortPage - 1) * 21 / tall + 1;
        browser.waitFor("location.search === '" + (tallPage == 1 ? "" : "?page=" + tallPage) + "' && " + RANKS + "[0] === "
                + ((tallPage - 1) * tall + 1));
        browser.viewport(1440, 900, false);
        browser.waitFor(FIT + " === 21 && " + ROWS + ".length === 21");
        browser.navigate(site + "/hiscores");
        browser.waitFor(ROWS + ".length === 21");
        assertEquals(ranks(), walk(21), "every rank once, in order, 21 a page");

        // Each name a link to its page.
        browser.navigate(site + "/hiscores");
        browser.waitFor(ROWS + ".length === 21");
        assertTrue(browser.eval("[..." + ROWS + "].every(r => (a => a?.tagName === 'A' && a.getAttribute('href') ==="
                + " '/hiscores/radium/' + encodeURIComponent(a.innerText.trim()))(r.querySelector('.hs-name')))").asBoolean(),
                "each name its character's page");
        String third = browser.eval(ROWS + "[2].querySelector('.hs-name').innerText.trim()").asString();
        browser.eval(ROWS + "[2].querySelector('.hs-name').click()");
        browser.waitFor("location.pathname === '/hiscores/radium/" + third + "'"
                + " && document.querySelectorAll('.hp-table .hp-row .num').length > 0");
        assertEquals(third, browser.eval("document.querySelector('.hp-page h1').innerText.trim()").asString());
        assertEquals("Skill|Rank|Level|XP", head(0));
        assertEquals("NPCs|Rank||Kills", head(1), "every NPC's table under a head of its own");
        List<String> tables = new ArrayList<>();
        browser.eval("[...document.querySelectorAll('.hp-table .hs-row .hp-skill')].map(a => a.innerText.trim())")
                .forEach(t -> tables.add(t.asString()));
        assertEquals(List.of("Overall", "Fighting", "Ranged", "Prayer", "Magic", "Cooking", "Woodcutting", "Fletching",
                "Fishing", "Firemaking", "Crafting", "Smithing", "Mining", "Herblaw", "Agility", "Thieving", "All NPCs",
                "King Black Dragon"), tables, "rsc.vet's tables, the realm's, then every NPC's and each NPC's killed");
        int g = Integer.parseInt(third.substring("Ranker".length()));
        assertEquals("3|" + grouped(18 * (20 + g % 70)) + "|" + grouped(18 * 1000L * g), row(0),
                "Overall: its rank on the hiscores, its total level and experience");
        assertEquals((CHARACTERS - g + 1) + "|" + (20 + g % 70) + "|" + grouped(1000L * g), row(8),
                "Fishing: by experience, the more first");
        assertEquals("/hiscores/radium?skill=fishing&name=" + third,
                browser.eval("document.querySelectorAll('.hp-table .hs-row .hp-skill')[8].getAttribute('href')").asString(),
                "a table's name: the table, narrowed to the name");
        assertEquals((CHARACTERS - g + 1) + "||" + grouped(5L * g), row(16), "All NPCs: its rank and kills, no level");
        assertEquals("/hiscores/radium?npc=all&name=" + third,
                browser.eval("document.querySelectorAll('.hp-table .hs-row .hp-skill')[16].getAttribute('href')").asString());
        assertEquals((CHARACTERS - g + 1) + "||" + g, row(17), "the King Black Dragon: its rank and kills");
        assertEquals("/hiscores/radium?npc=King_Black_Dragon&name=" + third,
                browser.eval("document.querySelectorAll('.hp-table .hs-row .hp-skill')[17].getAttribute('href')").asString());
        assertEquals("1|1|1", browser.eval("[1, 2, 3].map(k => new Set([...document.querySelectorAll('.hp-table .hs-row')]"
                + ".map(r => r.children[k]).filter(c => c.innerText.trim() !== '')"
                + ".map(c => (g => (g.selectNodeContents(c), Math.round(g.getBoundingClientRect().right)))(document.createRange())))"
                + ".size).join('|')").asString(), "each column's figures end at one edge");
        browser.screenshot(SHOTS.resolve("player.png"));

        // A wide window: the table no wider than its rows need, centred.
        browser.viewport(1920, 1080, false);
        browser.waitFor("innerWidth === 1920");
        JsonNode box = browser.eval("(b => [b.left, innerWidth - b.right, b.width])"
                + "(document.querySelector('.hp-table').getBoundingClientRect())");
        assertTrue(box.get(2).asDouble() <= 520, "the table at most 520 px wide, not " + box.get(2));
        assertEquals(box.get(0).asDouble(), box.get(1).asDouble(), 1.0, "centred");
        browser.screenshot(SHOTS.resolve("player-1920.png"));
        browser.viewport(390, 844, true);
        browser.waitFor("document.documentElement.scrollWidth <= innerWidth");
        assertTrue(browser.eval("[...document.querySelectorAll('.hp-table .hp-skill')].every(a => a.scrollWidth <= a.clientWidth)")
                .asBoolean(), "on a phone, every table's name whole");
        browser.screenshot(SHOTS.resolve("player-phone.png"));
        browser.navigate(site + "/hiscores");
        browser.waitFor(ROWS + ".length === 21");
        browser.screenshot(SHOTS.resolve("hiscores-phone.png"));
        browser.viewport(1440, 900, false);

        // No page for a character the hiscores leave out, as for a name of none; no link to it either.
        browser.navigate(site + "/hiscores/radium?name=Hidden");
        browser.waitFor("document.querySelector('.empty') != null");
        for (String name : List.of("Hidden", "Nobody")) {
            browser.navigate(site + "/hiscores/radium/" + name);
            browser.waitFor("document.querySelector('.hp-page .card .empty')?.innerText === 'No such character.'");
            assertEquals(404, browser.eval("fetch('/api/hiscores/radium/" + name + "').then(r => r.status)").asInt(), name);
        }
        browser.screenshot(SHOTS.resolve("player-none.png"));
        assertEquals(200, browser.eval("fetch('/api/hiscores/radium/ranker7').then(r => r.status)").asInt(), "any case");
    }

    private static String grouped(long n) {
        return String.format(Locale.ROOT, "%,d", n);
    }

    /** The ranks 1 to the table's last. */
    private static List<Integer> ranks() {
        return IntStream.rangeClosed(1, CHARACTERS).boxed().toList();
    }

    private List<Integer> firstAndLast() throws Exception {
        List<Integer> r = shown();
        return List.of(r.getFirst(), r.getLast());
    }

    private List<Integer> shown() throws Exception {
        List<Integer> out = new ArrayList<>();
        browser.eval(RANKS).forEach(n -> out.add(n.asInt()));
        return out;
    }

    /** Every page's ranks from the first, by the pager's next, {@code per} a page. */
    private List<Integer> walk(int per) throws Exception {
        List<Integer> out = new ArrayList<>(shown());
        for (int page = 2; page <= (CHARACTERS + per - 1) / per; page++) {
            browser.eval("document.querySelector('.hs-pager a.hs-step.next').click()");
            browser.waitFor(RANKS + "[0] === " + ((page - 1) * per + 1));
            out.addAll(shown());
        }
        assertTrue(browser.eval("document.querySelector('.hs-pager a.hs-step.next') == null").asBoolean(), "the last page");
        return out;
    }

    /** The player page's head {@code i}: its columns' names. */
    private String head(int i) throws Exception {
        return browser.eval("[...document.querySelectorAll('.hp-table .hs-thead')[" + i + "].children]"
                + ".map(c => c.textContent.trim()).join('|')").asString();
    }

    /** The player page's row {@code i}: its rank, level and experience. */
    private String row(int i) throws Exception {
        return browser.eval("[...document.querySelectorAll('.hp-table .hs-row')[" + i + "].querySelectorAll('.num')]"
                + ".map(c => c.innerText.trim()).join('|')").asString();
    }
}
