package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What the pages show while their reads are still to come, in a headless Chromium against the website over a real
 * database ({@link WebFixture}), each read held back in the page until the check lets it go: the hiscores' table a
 * page of rows, its pager and its modes; the account page's sessions and history; a character's map and stats tab; a
 * realm card without a 3D frame; a staff player's page, a realm's characters, the logins and the audit's. Each is
 * a placeholder in the content's
 * place, and the content lands where it stood: the boxes around it do not move. At a desktop's width and a phone's,
 * each page's capture while it waits and once its content is in is in {@code web/build/browser/placeholders/}. Run by
 * {@code :web:browserTest}, which needs a Chromium ({@link Chromium}).
 */
@Tag("browser")
class PlaceholdersBrowserTest {

    private static final Path SHOTS =
            Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("placeholders");

    /**
     * The page's reads whose URL matches {@code sessionStorage.hold} (a regular expression), held until {@code
     * __release()}: set before a navigation, it holds the new page's first reads.
     */
    private static final String HOLD = "(() => {"
            + " const real = window.fetch.bind(window); const held = [];"
            + " window.__release = () => { sessionStorage.removeItem('hold'); held.splice(0).forEach(go => go()); };"
            + " window.fetch = (input, init) => {"
            + "  const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;"
            + "  const hold = sessionStorage.getItem('hold');"
            + "  if (hold && new RegExp(hold).test(url))"
            + "   return new Promise((ok, no) => held.push(() => real(input, init).then(ok, no)));"
            + "  return real(input, init); };"
            + "})();";

    /**
     * The staff pages' code is in: a navigation loads it again, and while it comes the site shows the staff page's own
     * placeholder ({@code StaffToCome}, {@code aria-busy}), whose rows are the list's too, until the page itself draws
     * its reads' placeholders.
     */
    private static final String STAFF_IN = "document.querySelector('.st-page') != null"
            + " && document.querySelector('.st-page[aria-busy]') == null";

    @TempDir
    Path dir;

    private WebFixture f;
    private Chromium browser;
    private String site;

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
    void eachReadStillToComeIsAPlaceholderWhereItsContentLands() throws Exception {
        f = WebFixture.ironMen(dir);
        StaffEndpointsTest.character(f, "Wren");
        StaffEndpointsTest.character(f, "Kestrel");
        // A realm that makes iron men, so its hiscores offer the modes, and an iron man in it.
        f.query("UPDATE characters SET iron_mode = 1 WHERE account_id = (SELECT id FROM accounts WHERE username = 'Kestrel')"
                + " RETURNING id");
        f.query("INSERT INTO user_logins (user_id, provider, subject, username, display_name, linked_ms) SELECT user_id, 'discord', 'w',"
                + " 'wren', 'Wren', 1000 FROM accounts WHERE username = 'Wren' RETURNING id");
        String mine = f.query("SELECT r.name || '/' || a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                + " JOIN realms r ON r.id = ch.realm WHERE a.username = 'Kestrel'").getFirst();
        f.start();
        site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.send("Page.enable", Map.of());
        browser.send("Page.addScriptToEvaluateOnNewDocument", Map.of("source", HOLD));
        browser.navigate(site + "/news");
        f.signIn(browser, site, "Kestrel", "/news");

        for (String width : new String[] {"desktop", "phone"}) {
            boolean phone = width.equals("phone");
            if (phone) {
                browser.viewport(390, 844, true);
            } else {
                browser.viewport(1440, 900, false);
            }

            held("/hiscores", "/api/hiscores/");
            browser.waitFor("document.querySelectorAll('.hs-rows[aria-busy=true] .hs-row .sk').length > 0");
            assertEquals(21, browser.eval("document.querySelectorAll('.hs-rows .hs-row').length").asInt(),
                    "a page of rows to come");
            assertTrue(browser.eval("document.querySelectorAll('.hs-head .hs-modes button').length === 4").asBoolean(),
                    "the realm's modes from the site's facts, whole before the rows");
            assertTrue(browser.eval("document.querySelectorAll('.hs-pager .sk').length > 0").asBoolean(), "the pager to come");
            String[] still = {".hs-table", ".hs-thead", ".hs-rows", ".hs-pager", ".hs-head"};
            Map<String, String> before = boxes(still);
            shot(width + "-hiscores-loading");
            release("document.querySelector('.hs-rows[aria-busy]') == null"
                    + " && [...document.querySelectorAll('.hs-row')].some(r => r.innerText.includes('Wren'))"
                    + " && document.querySelector('.hs-modes button') != null");
            assertEquals(before, boxes(still), "the hiscores' table, rows, pager and head stay where they were");
            assertEquals(34.0, browser.eval("document.querySelector('.hs-row').getBoundingClientRect().height").asDouble(),
                    0.5, "a row's height");
            shot(width + "-hiscores-loaded");

            held("/account", "/api/me/(sessions|history)");
            browser.waitFor("document.querySelectorAll('.ac-card[aria-busy=true] .ac-session .sk').length > 0"
                    + " && document.querySelectorAll('.ac-card[aria-busy=true] .ac-hist .sk').length > 0");
            double row = browser.eval("document.querySelector('.ac-session').getBoundingClientRect().height").asDouble();
            String[] cards = {".ac-card:nth-of-type(1)", ".ac-card:nth-of-type(2) .ac-session"};
            Map<String, String> account = boxes(cards);
            shot(width + "-account-loading");
            release("document.querySelector('.ac-card[aria-busy]') == null && document.querySelector('.ac-session .sk') == null"
                    + " && document.querySelector('.ac-session') != null");
            assertEquals(account, boxes(cards), "the account card, and the first session's row, where they were");
            assertEquals(row, browser.eval("document.querySelector('.ac-session').getBoundingClientRect().height").asDouble(),
                    0.5, "a session's row as tall as its placeholder");
            shot(width + "-account-loaded");

            held("/characters/" + mine, "/api/me/characters/");
            browser.waitFor("document.querySelector('.cd-map .sk-fill') != null"
                    + " && document.querySelectorAll('.cd .stats-panel .stats-line .sk').length > 0");
            Map<String, String> character = boxes(".cd-panes", ".cd-panes > .swap-under .stats-panel",
                    ".cd-panes > .swap-under .stats-overall", ".cd-map", ".cd-tabs");
            shot(width + "-character-loading");
            // The character's panes fade in over their placeholder, which stays under them.
            String shown = ".cd-panes > .swap-layer:not([inert])";
            release("(l => l != null && getComputedStyle(l).opacity === '1'"
                    + " && l.querySelectorAll('.stats-panel .stats-skill').length === 18"
                    + " && l.querySelector('.stats-panel .sk') == null)(document.querySelector('" + shown + "'))");
            assertEquals(List.copyOf(character.values()), List.copyOf(boxes(".cd-panes", shown + " .stats-panel",
                    shown + " .stats-overall", ".cd-map", ".cd-tabs").values()),
                    "the character's stats tab lands where its placeholder stood");
            shot(width + "-character-loaded");

            held("/", "/api/realms/players");
            browser.waitFor("document.querySelector('.hm-realm .rv .sk-fill') != null");
            String[] card = {".hm-realm", ".hm-figs"};
            Map<String, String> home = boxes(card);
            shot(width + "-home-loading");
            // The fixture's stand-in bake has no 3D card: the card keeps its placeholder once its shot is in.
            release("document.querySelector('.hm-realm .rv .sk-fill') != null && document.querySelector('.hm-realm .rv[data-frame]') == null");
            assertEquals(home, boxes(card), "the realm's card where it was");
            shot(width + "-home-loaded");

            held("/staff/p/Wren", "/api/staff/");
            browser.waitFor(STAFF_IN + " && document.querySelector('.st-player .sk') != null"
                    + " && document.querySelectorAll('.st-chars.st-row .sk').length > 0"
                    + " && document.querySelectorAll('.st-act.st-row .sk').length > 0");
            String[] player = {".st-head", ".st-player", ".st-card:nth-of-type(2) .card-title", ".st-card:nth-of-type(2) .realm-switch",
                ".st-chars.st-thead"};
            Map<String, String> staff = boxes(player);
            shot(width + "-staff-player-loading");
            release("document.querySelector('.st-page .sk') == null && document.querySelectorAll('.st-chars.st-row').length === 1"
                    + " && document.querySelector('.st-act.st-row, .st-card .st-empty') != null");
            assertEquals(staff, boxes(player), "the player's head, and the accounts and their realm switch under it, where they were");
            shot(width + "-staff-player-loaded");

            for (String list : new String[] {"clist", "llist"}) {
                held(list.equals("clist") ? "/staff/characters" : "/staff/logins", "/api/staff/");
                browser.waitFor(STAFF_IN + " && document.querySelectorAll('.st-" + list + ".st-row .sk').length > 0");
                assertTrue(browser.eval("document.querySelector('.st-foot') == null").asBoolean(), "no More while the first page comes");
                String[] rows = {".st-tools", ".st-" + list + ".st-thead", ".st-" + list + ".st-row"};
                Map<String, String> listed = boxes(rows);
                shot(width + "-staff-" + list + "-loading");
                release("document.querySelector('.st-page .sk') == null && document.querySelector('.st-" + list + ".st-row a.st-link') != null");
                assertEquals(listed, boxes(rows), "the list's tools, head and first row where their placeholders were");
                shot(width + "-staff-" + list + "-loaded");
            }

            held("/staff/audit?routine=1", "/api/staff/");
            browser.waitFor(STAFF_IN + " && document.querySelectorAll('.st-act.st-row .sk').length > 0");
            assertTrue(browser.eval("document.querySelector('.st-foot') == null").asBoolean(), "no More while the first page comes");
            shot(width + "-staff-audit-loading");
            release("document.querySelector('.st-page .sk') == null && document.querySelector('.st-act.st-row .st-action') != null");
            shot(width + "-staff-audit-loaded");
        }
    }

    /** Opens {@code path} with its reads matching {@code hold} held back. */
    private void held(String path, String hold) throws Exception {
        browser.eval("sessionStorage.setItem('hold', " + WebFixture.MAPPER.writeValueAsString(hold) + ")");
        browser.navigate(site + path);
        browser.waitFor("document.readyState === 'complete'");
        assertTrue(browser.eval("typeof window.__release === 'function'").asBoolean(), "the page's reads can be held");
    }

    /** Lets the held reads go, and waits until {@code landed}. */
    private void release(String landed) throws Exception {
        browser.eval("window.__release()");
        browser.waitFor(landed);
    }

    /**
     * Each selector's element's box on the page, as text: where it is and how big, whatever the window's scroll (a
     * page at a {@code #} scrolls there a frame or two after it draws). An element drawn in no box ({@code display:
     * none}) is {@code hidden}: its zero box stands at the window's corner, which moves with the scroll.
     */
    private Map<String, String> boxes(String... selectors) throws Exception {
        Map<String, String> out = new java.util.LinkedHashMap<>();
        for (String s : selectors) {
            out.put(s, browser.eval("(() => { const e = document.querySelector(" + WebFixture.MAPPER.writeValueAsString(s)
                    + "); if (e == null) return 'none'; if (e.getClientRects().length === 0) return 'hidden';"
                    + " const r = e.getBoundingClientRect(); return [r.left, r.top + scrollY, r.width, r.height]"
                    + ".map(v => Math.round(v)).join(','); })()").asString());
        }
        return out;
    }

    private void shot(String name) throws Exception {
        browser.screenshot(SHOTS.resolve(name + ".png"));
    }
}
