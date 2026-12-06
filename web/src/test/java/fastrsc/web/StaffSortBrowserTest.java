package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * A server-paged staff table sorted in a headless Chromium ({@link WebFixture}, 130 characters, a page 100): a
 * Moderator's click on the characters' Combat heading lights it and sorts them, the most first, More reading the rest in
 * the same order, ties across the pages' edge and no row twice; another click turns the whole order round; the order is
 * the page's address, kept by a reload. At a phone's width the headings give way to the column picked and the way round,
 * which sort the table too. Run by {@code :web:browserTest}; each step's capture is in {@code web/build/browser/}.
 */
@Tag("browser")
class StaffSortBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser"));
    private static final int CHARACTERS = 130;
    private static final String ROWS = "[...document.querySelectorAll('.st-clist.st-row:not([aria-hidden])')]";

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
    void aServerPagedTableSortsAcrossItsPages() throws Exception {
        f = new WebFixture(dir);
        f.query("INSERT INTO users (label, created_ms) SELECT 'sorted' || g, 0 FROM generate_series(1, " + CHARACTERS + ") g RETURNING id");
        f.query("INSERT INTO accounts (username, username_hash, created_ws, creation_ip, user_id) SELECT 'Sorted' || substr(u.label, 7),"
                + " 900000000 + u.id, 1800000000 + u.id, '0.0.0.0', u.id FROM users u WHERE u.label LIKE 'sorted%' RETURNING id");
        // Three combat levels, over 40 characters to each, so that a tie crosses the first page's edge.
        f.query("INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour, top_colour, trouser_colour, skin_colour,"
                + " head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse, sound_off,"
                + " cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted,"
                + " inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths,"
                + " npc_kills, combat_style, fatigue, x, y) SELECT a.id, r.id, 1700000000 + a.id, '0.0.0.0', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', array_fill(1 + (a.id % 3) * 30, ARRAY[7]), array_fill(1 + (a.id % 3) * 30, ARRAY[7]), array_fill(0::bigint, ARRAY[7]),"
                + " 0, 0, 0, 0, 0, 0, 120, 648 FROM accounts a, realms r WHERE a.username LIKE 'Sorted%' AND r.name = 'radium' RETURNING id");
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1280, 900, false);
        f.signIn(browser, site, "Kestrel", "/news");

        browser.navigate(site + "/staff/characters");
        browser.waitFor(ROWS + ".length === 100");
        assertEquals("Created", heading("[data-sort=desc]"), "newest made first, its heading lit");
        click("Combat");
        browser.waitFor("location.search === '?realm=radium&sort=combat&desc=true' && " + ROWS + ".length === 100"
                + " && document.querySelector('.st-thead .sort-h[data-sort=desc]')?.textContent === 'Combat'");
        more();
        List<String> down = names();
        List<Integer> levels = combat();
        assertEquals(CHARACTERS, new HashSet<>(down).size(), "every character once: " + down);
        for (int i = 1; i < levels.size(); i++) {
            assertTrue(levels.get(i - 1) >= levels.get(i), "the most first: " + levels);
        }
        assertEquals(levels.get(99), levels.get(100), "a tie across the pages' edge: " + levels);
        assertEquals(api("combat", true), down, "the route's order");
        browser.screenshot(SHOTS.resolve("staff-sort-combat.png"));

        click("Combat");
        browser.waitFor("location.search === '?realm=radium&sort=combat&desc=false' && " + ROWS + ".length === 100"
                + " && document.querySelector('.st-thead .sort-h[data-sort=asc]')?.textContent === 'Combat'");
        more();
        assertEquals(new ArrayList<>(down).reversed(), names(), "the whole order the other way round");

        browser.navigate(site + "/staff/characters?realm=radium&sort=combat&desc=false");
        browser.waitFor(ROWS + ".length === 100 && document.querySelector('.st-thead .sort-h[data-sort=asc]')?.textContent === 'Combat'");
        assertEquals(new ArrayList<>(down).reversed().subList(0, 100), names(), "the order kept by the address");

        browser.viewport(390, 844, true);
        browser.waitFor("getComputedStyle(document.querySelector('.st-thead')).display === 'none'"
                + " && getComputedStyle(document.querySelector('.st-tools .cf-sort')).display !== 'none'");
        assertEquals("combat", browser.eval("document.querySelector('.st-tools .cf-sort select').value").asString());
        browser.eval("(() => { const s = document.querySelector('.st-tools .cf-sort select');"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, 'login');"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
        browser.waitFor("location.search === '?realm=radium&sort=login&desc=true' && " + ROWS + ".length === 100");
        assertEquals(api("login", true).subList(0, 100), names(), "picked on a phone, its first way");
        browser.eval("document.querySelector('.st-tools .cf-way').click()");
        browser.waitFor("location.search === '?realm=radium&sort=login&desc=false' && " + ROWS + ".length === 100");
        assertEquals(api("login", false).subList(0, 100), names(), "the way round");
        browser.screenshot(SHOTS.resolve("staff-sort-phone.png"));
    }

    /** The text of the characters' heading {@code selector} picks among the head's. */
    private String heading(String selector) throws Exception {
        return browser.eval("document.querySelector('.st-thead .sort-h" + selector + "')?.textContent ?? ''").asString();
    }

    private void click(String heading) throws Exception {
        browser.eval("[...document.querySelectorAll('.st-thead .sort-h')].find(b => b.textContent === '" + heading + "').click()");
    }

    /** The rest of the rows, by More. */
    private void more() throws Exception {
        browser.eval("document.querySelector('.st-foot button').click()");
        browser.waitFor(ROWS + ".length === " + CHARACTERS + " && document.querySelector('.st-foot') == null");
    }

    private List<String> names() throws Exception {
        List<String> out = new ArrayList<>();
        for (JsonNode n : WebFixture.MAPPER.readTree(browser.eval("JSON.stringify(" + ROWS + ".map(r => r.querySelector('a.st-link')"
                + ".textContent))").asString())) {
            out.add(n.asString());
        }
        return out;
    }

    private List<Integer> combat() throws Exception {
        List<Integer> out = new ArrayList<>();
        for (JsonNode n : WebFixture.MAPPER.readTree(browser.eval("JSON.stringify(" + ROWS + ".map(r => Number(r.children[3].textContent)))")
                .asString())) {
            out.add(n.asInt());
        }
        return out;
    }

    /** The characters' names in an order as the route gives them, read in the page. */
    private List<String> api(String sort, boolean desc) throws Exception {
        String body = browser.eval("fetch('/api/staff/characters?realm=radium&limit=500&sort=" + sort + "&desc=" + desc
                + "').then(r => r.text())").asString();
        List<String> out = new ArrayList<>();
        WebFixture.MAPPER.readTree(body).path("characters").forEach(c -> out.add(c.path("account").asString()));
        return out;
    }
}
