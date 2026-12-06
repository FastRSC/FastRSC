package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.stream.IntStream;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The characters' Online filter in a headless Chromium ({@link WebFixture}, 130 characters of Radium, Live1 to Live130,
 * those of an even number held by its live world 1): a Moderator's press of Online lists those online alone, each with
 * its world's dot; the filter is the page's address, kept by a reload; it narrows with a name's start and keeps a sort,
 * and pressed again lists them all; none online among those a name matches is the list's empty state. On a phone
 * Online sits beside the name, the sort on the row below. Run by {@code :web:browserTest}; each step's capture is in
 * {@code web/build/browser/}.
 */
@Tag("browser")
class StaffOnlineBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser"));
    private static final int CHARACTERS = 130;
    private static final String ROWS = "[...document.querySelectorAll('.st-clist.st-row:not([aria-hidden])')]";
    private static final String ONLINE = "document.querySelector('.st-tools .cf-online')";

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
    void onlineListsThoseOnlineAloneAndIsTheAddress() throws Exception {
        f = new WebFixture(dir);
        f.query("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT 1, id, 'Radium 1', 1, true,"
                + " now() + interval '1 hour', now() FROM realms WHERE name = 'radium' ON CONFLICT (number) DO UPDATE SET up = true,"
                + " instance = 1, heartbeat = excluded.heartbeat RETURNING number");
        f.query("INSERT INTO users (label, created_ms) SELECT 'live' || g, 0 FROM generate_series(1, " + CHARACTERS + ") g RETURNING id");
        f.query("INSERT INTO accounts (username, username_hash, created_ws, creation_ip, user_id) SELECT 'Live' || substr(u.label, 5),"
                + " 900000000 + u.id, 1800000000 + substr(u.label, 5)::int, '0.0.0.0', u.id FROM users u WHERE u.label LIKE 'live%' RETURNING id");
        f.query("INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour, top_colour, trouser_colour, skin_colour,"
                + " head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse, sound_off,"
                + " cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted,"
                + " inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths,"
                + " npc_kills, combat_style, fatigue, x, y, holder) SELECT a.id, r.id, 1700000000 + a.id, '0.0.0.0', 2, 8, 14, 0, 1, 2, true,"
                + " 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{1,1,1,10,1,1,1}', '{1,1,1,10,1,1,1}', '{0,0,0,0,0,0,0}', 0, 0, 0, 0, 0, 0, 120, 648,"
                + " CASE WHEN substr(a.username, 5)::int % 2 = 0 THEN 1 ELSE 0 END FROM accounts a, realms r"
                + " WHERE a.username LIKE 'Live%' AND r.name = 'radium' RETURNING id");
        f.query("INSERT INTO game_sessions (account_id, realm, epoch, world, instance, claimed_at) SELECT a.id, r.id, 1, 1, 1, now()"
                + " FROM accounts a, realms r WHERE a.username LIKE 'Live%' AND substr(a.username, 5)::int % 2 = 0 AND r.name = 'radium'"
                + " RETURNING account_id");
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        f.signIn(browser, site, "Kestrel", "/news");

        browser.navigate(site + "/staff/characters");
        browser.waitFor(ROWS + ".length === 100");
        assertEquals("false", browser.eval(ONLINE + ".getAttribute('aria-pressed')").asString());
        assertEquals("Online", browser.eval(ONLINE + ".textContent").asString());
        assertTrue(browser.eval(ONLINE + ".getAttribute('title') == null").asBoolean(), "no tooltip");

        browser.eval(ONLINE + ".click()");
        browser.waitFor("location.search === '?realm=radium&online=1' && " + ROWS + ".length === 65");
        List<String> online = IntStream.iterate(CHARACTERS, n -> n >= 1, n -> n - 2).mapToObj(n -> "Live" + n).toList();
        assertEquals(online, names(), "those online alone, newest first");
        assertEquals("true", browser.eval(ONLINE + ".getAttribute('aria-pressed')").asString());
        assertTrue(browser.eval(ROWS + ".every(r => r.querySelector('.online .dot') != null && r.querySelector('.online').textContent === '1')")
                .asBoolean(), "each on world 1, its dot lit");
        assertTrue(browser.eval("document.querySelector('.st-foot') == null").asBoolean(), "one page, no More");
        browser.screenshot(SHOTS.resolve("staff-online-desktop.png"));

        browser.navigate(site + "/staff/characters?realm=radium&online=1");
        browser.waitFor(ROWS + ".length === 65 && " + ONLINE + ".getAttribute('aria-pressed') === 'true'");
        assertEquals(online, names(), "kept by a reload");

        type("live1");
        browser.eval("document.querySelector('.st-find').requestSubmit()");
        browser.waitFor("location.search === '?realm=radium&q=live1&online=1' && " + ROWS + ".length === 21");
        List<String> live1 = online.stream().filter(n -> n.startsWith("Live1")).toList();
        assertEquals(live1, names(), "a name's start and online, together");

        browser.eval("[...document.querySelectorAll('.st-thead .sort-h')].find(b => b.textContent === 'Account').click()");
        browser.waitFor("location.search === '?realm=radium&q=live1&online=1&sort=account&desc=false'"
                + " && document.querySelector('.st-thead .sort-h[data-sort=asc]')?.textContent === 'Account'");
        browser.waitFor(ROWS + ".map(r => r.querySelector('a.st-link').textContent).join() === "
                + WebFixture.MAPPER.writeValueAsString(String.join(",", live1.stream().sorted().toList())));

        browser.eval(ONLINE + ".click()");
        browser.waitFor("location.search === '?realm=radium&q=live1&sort=account&desc=false' && " + ROWS + ".length === 42");
        assertEquals("false", browser.eval(ONLINE + ".getAttribute('aria-pressed')").asString(), "pressed again, every Live1");

        browser.navigate(site + "/staff/characters?realm=radium&q=live99&online=1");
        browser.waitFor("document.querySelector('.st-card .st-empty') != null");
        assertEquals(0, browser.eval(ROWS + ".length").asInt(), "Live99 is offline: the list's empty state");

        browser.navigate(site + "/staff/characters?realm=radium&online=1");
        browser.viewport(390, 844, true);
        browser.waitFor(ROWS + ".length === 65 && getComputedStyle(document.querySelector('.st-tools .cf-sort')).display !== 'none'");
        browser.screenshot(SHOTS.resolve("staff-online-phone.png"));
    }

    private void type(String text) throws Exception {
        browser.eval("(() => { const i = document.querySelector('.st-find input');"
                + " Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, '" + text + "');"
                + " i.dispatchEvent(new Event('input', {bubbles: true})); })()");
    }

    private List<String> names() throws Exception {
        List<String> out = new ArrayList<>();
        for (JsonNode n : WebFixture.MAPPER.readTree(browser.eval("JSON.stringify(" + ROWS + ".map(r => r.querySelector('a.st-link')"
                + ".textContent))").asString())) {
            out.add(n.asString());
        }
        return out;
    }
}
