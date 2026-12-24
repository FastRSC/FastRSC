package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import fastrsc.web.map.card3d.CardAngle;
import java.net.URI;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.SequencedMap;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The home page in a headless Chromium against the website over a real database ({@link WebFixture}): signed out, the
 * realm a card, the whole of it a link, over its map; it opens the realm's play page, its busiest world picked and the
 * three ways to play it, the browser client and the launcher off without a WebSocket or a manifest; the hiscores and a
 * skill's table; signed in, the user's name links to their account, and under the play page (where /characters leads)
 * the characters' table filters by name and opens a character beside it with the game's panels (the stats tab, as its
 * realm has it, the inventory, the bank), and the account page shows the game password; at a phone's width, a
 * tab bar and no sideways scroll. The map's world button opens the play page's world list; the browser client's page has
 * the site's top bar, its world button, and the client filling the rest, its first frames not blown up. Signed out, the
 * user's pages and Play in browser are the login page, which comes back to them; a new user signing in from Play in
 * browser makes their first character, then opens the client as it, which can ask for a new login token, and is sent
 * to the sign-in for one once signed out; with invite codes set, a new user gives one after the provider. Play in
 * browser's characters and the client's character panel make a new account, which plays at once; the field first, lit
 * and focused, for a user with no character in the realm, as the first-character step's is. Signed in, Play in browser scrolls to the characters. A realm's 3D card's map link opens the map on what its frame shows. Run by {@code :web:browserTest}, which needs a Chromium ({@link Chromium}); each step's capture is in {@code
 * web/build/browser/home/}.
 */
@Tag("browser")
class HomePageBrowserTest {

    private static final Path SHOTS =
            Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("home");
    /** The play page's three cards' titles as they are seen: across, then down. */
    private static final String CARDS_AS_SEEN = "[...document.querySelectorAll('.pl-cards > .pl-big')]"
            + ".map(c => [c.getBoundingClientRect(), c.querySelector('.pl-big-head b').innerText.trim()])"
            + ".sort(([a], [b]) => Math.round(a.top - b.top) || a.left - b.left).map(([, t]) => t).join('|')";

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
    void theHomePageLeadsToPlayAndTheCharacters() throws Exception {
        f = new WebFixture(dir, "site.realm.radium.label = Authentic");
        f.start();
        wren();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);

        browser.navigate(site + "/");
        browser.waitFor("document.querySelector('.hm-realm[data-realm=radium] .btn.primary') != null");
        String home = browser.eval("document.body.innerText").asString();
        assertTrue(home.contains("botting server"), home);
        assertTrue(browser.eval("document.querySelector('.hm-realm > a.hm-realm-link').getAttribute('href') === '/worlds/radium'"
                + " && document.querySelector('.hm-realm-name .chip').localName === 'span'").asBoolean(),
                "the whole card is the realm's link, a link the keyboard reaches; a label with no link of its own is plain");
        // No bake here, so no map under the card: its figures are what is waited for.
        browser.waitFor("document.querySelector('.hm-realm .rv') != null"
                + " && document.querySelector('.hm-realm .fig') != null");
        assertEquals("Play|Map|Bots|Rules|Hiscores|FAQ",
                browser.eval("[...document.querySelectorAll('.hm-nav a')].map(a => a.innerText).join('|')").asString());
        assertTrue(browser.eval("document.querySelector('.hm-nav a.on') == null"
                + " && document.querySelector('.site-brand').getAttribute('href') === '/'").asBoolean(),
                "home is the site's name, no tab of its own");
        assertEquals("Authentic", browser.eval("document.querySelector('.hm-realm-name .chip').innerText").asString(),
                "the realm's label, the site's setting");
        // No world of the realm is up here: the card says offline, under a red dot, and no figure.
        browser.waitFor("document.querySelector('.hm-figs .hm-offline .dot.down') != null");
        assertEquals("offline", browser.eval("document.querySelector('.hm-figs .hm-offline').innerText.trim()").asString());
        assertEquals(1, browser.eval("document.querySelectorAll('.hm-figs .fig').length").asInt(), "no figure beside it");
        assertTrue(browser.eval("document.querySelector('.hm-scores, .hm-tops') == null").asBoolean(), "no names on the home page");
        assertTrue(browser.eval("getComputedStyle(document.querySelector('header.topbar')).display === 'flex'").asBoolean(),
                "the overlay's styles");
        browser.screenshot(SHOTS.resolve("signed-out.png"));

        browser.eval("document.querySelector('.hm-realm-link').click()");
        browser.waitFor("location.pathname === '/worlds/radium' && document.querySelectorAll('.pl-big').length === 3");
        assertEquals("/worlds/radium", browser.eval("document.querySelector('.pl-page .realm-switch [aria-checked=true]')"
                + ".getAttribute('href')").asString(), "the page's realm switch, its realm filled");
        assertTrue(browser.eval("document.querySelector('.wl-row.on') != null").asBoolean(), "a world picked");
        assertTrue(browser.eval("document.querySelector('.pl-big.off') != null").asBoolean(), "no browser client here");
        assertEquals("Flatpak https://fastrsc.github.io/flatpak/io.github.fastrsc.Launcher.flatpakref|"
                + "Program https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-linux-x64.tar.gz",
                browser.eval("[...document.querySelectorAll('.pl-big .pl-downloads a.btn')]"
                        + ".map(a => a.innerText.trim() + ' ' + a.getAttribute('href')).join('|')").asString(),
                "this system's launcher, Linux's as the Flatpak's .flatpakref or the program from the latest GitHub release");
        assertEquals("Windows|macOS|Headless https://github.com/FastRSC/FastRSC#headless _blank noopener",
                browser.eval("[...document.querySelectorAll('.pl-other > *')].map(e => e.localName === 'a'"
                        + " ? [e.innerText.trim(), e.getAttribute('href'), e.target, e.rel].join(' ') : e.innerText.trim()).join('|')")
                        .asString(),
                "the other systems, then Headless, a link to the README's section in a new tab");
        assertEquals("Launcher|Map|Play in browser", browser.eval(CARDS_AS_SEEN).asString(),
                "the launcher first, then the map, then Play in browser");
        assertEquals("/map?world=1", browser.eval("document.querySelector('a.pl-big').getAttribute('href')").asString());
        browser.eval("document.querySelector('.wl-row').click()");
        browser.waitFor("location.pathname === '/play/1' && document.querySelectorAll('.pl-big').length === 3");
        assertTrue(browser.eval("document.getElementById('characters') == null").asBoolean(), "no characters signed out");
        browser.screenshot(SHOTS.resolve("play.png"));
        // Play is the play page of the realm shown last, the address its own.
        browser.eval("document.querySelector('.hm-nav a').click()");
        browser.waitFor("location.pathname === '/worlds/radium' && document.querySelectorAll('.pl-big').length === 3");
        browser.eval("localStorage.removeItem('fastrsc.realm')");
        browser.navigate(site + "/worlds");
        browser.waitFor("location.pathname === '/worlds/radium'");
        // Signed out, a page of the user's is the login page, which comes back to it.
        browser.navigate(site + "/characters");
        browser.waitFor("location.pathname === '/login' && document.querySelector('.lg-card') != null");
        assertEquals("?return=%2Fcharacters", browser.eval("location.search").asString());

        f.signIn(browser, site, "Wren", "/characters");
        // The first paint knows who is signed in: the page is sent with the session's user, and never shows Log in.
        browser.send("Page.addScriptToEvaluateOnNewDocument", java.util.Map.of("source", "window.__sawLogin = false;"
                + " new MutationObserver(() => { if (document.querySelector('.hm-login')) window.__sawLogin = true; })"
                + ".observe(document, {subtree: true, childList: true});"));
        browser.navigate(site + "/");
        browser.waitFor("document.querySelector('a.hm-user') != null");
        assertEquals("/account", browser.eval("document.querySelector('a.hm-user').getAttribute('href')").asString(),
                "the user's name is a link to their account");
        assertTrue(browser.eval("document.querySelector('[role=menu]') == null").asBoolean(), "no menu");
        assertFalse(browser.eval("window.__sawLogin").asBoolean(), "Log in never drawn for a signed-in session");
        assertTrue(browser.eval("JSON.parse(document.getElementById('boot').textContent).me.user != null").asBoolean(),
                "the page's boot facts carry the user");
        assertTrue(browser.eval("(() => { const b = JSON.parse(document.getElementById('boot').textContent);"
                + " return b.worlds.length > 0 && b.activity.realms.length > 0"
                + " && 'frame' in b.realmPlayers.radium; })()").asBoolean(),
                "and the worlds, the realms' figures and their shots, the home cards' first paint");
        // The map's page has the site's top bar, the map's controls in it, and the user's link to their account.
        browser.navigate(site + "/map");
        browser.waitFor("document.querySelectorAll('.r-top .hm-nav a').length === 6"
                + " && document.querySelector('.r-top [data-control=world-button]') != null"
                + " && document.querySelector('.r-top a[data-control=account][href=\\'/account\\']') != null");
        browser.screenshot(SHOTS.resolve("map.png"));
        // The world button opens the play page's world list, the realm's worlds by number alone.
        browser.eval("document.querySelector('[data-control=world-button]').click()");
        browser.waitFor("document.querySelector('[data-control=worlds] .wl-row.on') != null");
        assertEquals("1", browser.eval("document.querySelector('[data-control=worlds] .wl-row.on .wl-n').innerText.trim()")
                .asString(), "a world by its number alone");
        assertEquals("/map?world=1", browser.eval("document.querySelector('[data-control=worlds] .wl-row')"
                + ".getAttribute('href')").asString());
        assertEquals("World|Players", browser.eval("[...document.querySelectorAll('[data-control=worlds] .wl-head .sort-h')]"
                + ".map(b => b.textContent.trim()).join('|')").asString(), "the play page's sortable headings, no load");
        assertTrue(browser.eval("document.querySelector('[data-control=worlds] input') == null").asBoolean(), "no search");
        assertTrue(browser.eval("(() => { const b = document.querySelector('[data-control=world-button]').getBoundingClientRect();"
                + " const p = document.querySelector('[data-control=worlds]').getBoundingClientRect();"
                + " return Math.abs(p.left - b.left) < 1 && p.top >= b.bottom"
                + " && document.querySelector('.r-start [data-control=worlds]') == null; })()").asBoolean(),
                "the world list under its button, no part of the map's start column");
        browser.screenshot(SHOTS.resolve("map-worlds.png"));
        // The characters are the play page's lower half: /characters is the play page, at them, its realm's characters.
        browser.navigate(site + "/characters");
        browser.waitFor("location.pathname === '/worlds/radium' && location.hash === '#characters'"
                + " && document.querySelectorAll('.pl-big').length === 3 && document.querySelectorAll('.ch-row').length === 1");
        assertEquals(1, browser.eval("document.querySelectorAll('.realm-switch').length").asInt(),
                "the page's realm switch its only realm control");
        assertTrue(browser.eval("document.querySelector('.ch-page [role=radiogroup], .ch-row .realm-tag') == null").asBoolean(),
                "no realm filter or column in the table");
        // The new account under the worlds, as wide as they are, the cards beside both.
        assertTrue(browser.eval("(() => { const w = document.querySelector('.pl-worlds').getBoundingClientRect();"
                + " const n = document.querySelector('.pl-new .ch-new').getBoundingClientRect();"
                + " const c = document.querySelector('.pl-cards').getBoundingClientRect();"
                + " return Math.abs(n.left - w.left) < 1 && Math.abs(n.right - w.right) < 1 && n.top > w.bottom"
                + " && Math.abs(c.top - w.top) < 1 && Math.abs(c.bottom - w.bottom) < 1; })()").asBoolean(),
                "the new account under the worlds, the cards as tall as the worlds beside them");
        // One screen: the page does not scroll, the footer on it, the table taking the rest.
        assertTrue(browser.eval("(() => { const f = document.querySelector('.hm-footer').getBoundingClientRect();"
                + " return document.documentElement.scrollHeight <= innerHeight && f.bottom <= innerHeight + 1"
                + " && document.querySelector('.ch-table').getBoundingClientRect().bottom <= f.top; })()").asBoolean(),
                "the page one screen high, the footer on it");
        assertEquals(IN_CARD, browser.eval(scroller(".ch-thead", ".ch-rows")).asString(),
                "the rows scroll in the card, their gutter kept, the head as wide");
        browser.screenshot(SHOTS.resolve("characters.png"));
        assertTrue(browser.eval("document.querySelector('.ch-allow') == null").asBoolean(), "no count of accounts beside Create");
        // The user's creation bucket empty, its next account due in 9 minutes: Create is off and the line under it says when.
        f.query("UPDATE users SET create_bucket_full_ms = (extract(epoch FROM now()) * 1000)::bigint + 99 * 600000 + 540000"
                + " WHERE id = (SELECT user_id FROM accounts WHERE username = 'Wren') RETURNING id");
        browser.navigate(site + "/characters");
        browser.waitFor("document.querySelector('.ch-new-why')?.innerText === 'Next in 9 min'"
                + " && document.querySelector('.ch-new button[type=submit]').disabled");
        browser.screenshot(SHOTS.resolve("characters-next-account.png"));
        f.query("UPDATE users SET create_bucket_full_ms = 0 RETURNING id");
        browser.navigate(site + "/characters");
        browser.waitFor("document.querySelectorAll('.ch-row').length === 1 && document.querySelector('.ch-new-why').innerText === ''");
        browser.type(".cf-find input", "zzz");
        browser.waitFor("document.querySelectorAll('.ch-row').length === 0");
        browser.eval("document.querySelector('.cf-find .clearable-x').click()");
        browser.waitFor("document.querySelectorAll('.ch-row').length === 1");
        assertTrue(browser.eval("[...document.querySelectorAll('.ch-row')].every(r => r.querySelector('a.ch-play') != null)")
                .asBoolean(), "every row its Play");
        String shown = browser.eval("document.querySelector('.pl-head h1').innerText.replace('World ', '')").asString();
        assertEquals("/play/web?world=" + shown + "&character=Wren",
                browser.eval("document.querySelector('.ch-play').getAttribute('href')").asString(),
                "the browser client, as the character, on the page's world");
        browser.eval("document.querySelector('.ch-open').click()");
        // The character's panes, faded in over their placeholder.
        String panes = "document.querySelector('.cd-panes > .swap-layer:not([inert])')";
        browser.waitFor("location.pathname === '/worlds/radium' && location.search === '?c=Wren'"
                + " && " + panes + "?.querySelectorAll('.stats-panel .stats-skill').length === 18"
                + " && getComputedStyle(" + panes + ").opacity === '1'");
        String stats = browser.eval(panes + ".querySelector('.stats-panel').innerText").asString();
        assertTrue(stats.contains("Combat level") && stats.contains("Quest Points") && stats.contains("Fatigue"),
                "the client's stats tab: " + stats);
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(t => t.innerText === 'Inventory').click()");
        browser.waitFor(panes + ".querySelector('.cd-pane.on .slot-grid') != null");
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(t => t.innerText === 'Bank').click()");
        browser.waitFor(panes + ".querySelector('.cd-pane.on.insp-bank') != null");
        browser.screenshot(SHOTS.resolve("character.png"));

        browser.navigate(site + "/hiscores");
        browser.waitFor("document.querySelectorAll('.hs-row').length === 1");
        assertTrue(browser.eval("document.querySelector('.hs-row').innerText").asString().contains("Wren"));
        assertTrue(browser.eval("[...document.querySelectorAll('.hs-choice')].some(c => c.innerText.trim() === 'Fighting')")
                .asBoolean(), "rsc.vet's tables");
        // A change of table moves nothing: the table's box stays, and its rows stay until the next table's come.
        browser.eval("window.__table = document.querySelector('.hs-table').getBoundingClientRect().height;"
                + " window.__emptied = false; window.__moved = false;"
                + " new MutationObserver(() => { if (document.querySelectorAll('.hs-row').length === 0) window.__emptied = true;"
                + " if (document.querySelector('.hs-table').getBoundingClientRect().height !== window.__table) window.__moved = true; })"
                + ".observe(document.querySelector('.hs-table'), {subtree: true, childList: true, characterData: true})");
        browser.eval("[...document.querySelectorAll('.hs-choice')].find(c => c.innerText.trim() === 'Fishing').click()");
        browser.waitFor("location.search === '?skill=fishing' && document.querySelectorAll('.hs-row').length === 1");
        assertFalse(browser.eval("window.__emptied").asBoolean(), "the rows never emptied between the tables");
        assertFalse(browser.eval("window.__moved").asBoolean(), "the table's box never changed");
        assertTrue(browser.eval("document.documentElement.scrollHeight <= innerHeight").asBoolean(), "the hiscores one screen high");
        assertEquals(IN_CARD, browser.eval(scroller(".hs-thead", ".hs-rows")).asString(),
                "the rows scroll in the card, their gutter kept, the head as wide");
        browser.screenshot(SHOTS.resolve("hiscores.png"));

        browser.eval("document.querySelector('a.hm-user').click()");
        browser.waitFor("location.pathname === '/account' && document.querySelector('.ac-row') != null");
        assertFalse(browser.eval("document.body.innerText").asString().contains("Game password"), "no game password row");
        browser.screenshot(SHOTS.resolve("account.png"));
        // The rules and the FAQ give the sign-up policy's online limit as the website serves it.
        browser.navigate(site + "/rules");
        browser.waitFor("document.body.innerText.includes('Welcome. You may play 300 bots concurrently in each realm.')");
        browser.navigate(site + "/faq");
        browser.waitFor("document.body.innerText.includes('How many characters can I play?')");
        assertTrue(browser.eval("document.body.innerText").asString().contains("300 per realm."), "the FAQ's number the same");
        assertEquals("https://rsc.vet/wiki/index.php/RSC_Cabbage#RSC_Coleslaw|https://github.com/FastRSC/FastRSC|https://rsc.vet",
                browser.eval("[...document.querySelectorAll('.info-sec a')].map(a => a.href.replace(/\\/$/, ''))"
                        + ".filter(h => !h.endsWith('LICENSE')).join('|')").asString(),
                "the wiki's page on Kimchi's custom content, the source, and the project it is built on, linked");
        assertEquals("https://github.com/FastRSC/FastRSC",
                browser.eval("document.querySelector('.hm-footer a').href.replace(/\\/$/, '')").asString(),
                "the footer's FastRSC the source");

        browser.viewport(390, 844, true);
        for (String path : new String[] {"/", "/play/1", "/characters", "/account", "/hiscores", "/news", "/faq"}) {
            browser.navigate(site + path);
            browser.waitFor("getComputedStyle(document.querySelector('.hm-tabs')).display === 'grid'");
            assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), path + ": no sideways scroll");
        }
        browser.screenshot(SHOTS.resolve("account-phone.png"));
        for (int width : new int[] {390, 1100}) {
            browser.viewport(width, 844, width < 720);
            browser.navigate(site + "/play/1");
            browser.waitFor("document.querySelectorAll('.pl-big').length === 3");
            assertEquals("Launcher|Map|Play in browser", browser.eval(CARDS_AS_SEEN).asString(), width + ": the same order");
            browser.screenshot(SHOTS.resolve("play-" + width + ".png"));
        }
        browser.viewport(390, 844, true);
        // On a touch screen the page scrolls, never a table inside it.
        for (String[] table : new String[][] {{"/characters", ".ch-page .ch-rows"}, {"/hiscores", ".hs-rows"}}) {
            browser.navigate(site + table[0]);
            browser.waitFor("document.querySelector('" + table[1] + " :not([aria-hidden])') != null");
            assertEquals("visible", browser.eval("getComputedStyle(document.querySelector('" + table[1] + "')).overflowY")
                    .asString(), table[0] + ": the rows in the page, no scroller of their own");
        }
    }

    @Test
    void aCharacterOfARealmWithoutFatigueHasNoneInItsStats() throws Exception {
        f = WebFixture.withoutFatigue(dir);
        f.start();
        wren();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        f.signIn(browser, site, "Wren", "/characters");
        browser.waitFor("document.querySelectorAll('.ch-row').length === 1");
        browser.eval("document.querySelector('.ch-open').click()");
        String panes = "document.querySelector('.cd-panes > .swap-layer:not([inert])')";
        browser.waitFor(panes + "?.querySelectorAll('.stats-panel .stats-skill').length === 18");
        String stats = browser.eval(panes + ".querySelector('.stats-panel').innerText").asString();
        assertTrue(stats.contains("Quest Points") && !stats.contains("Fatigue"), "the realm's stats tab: " + stats);
    }

    /** Wren's character in radium, at Lumbridge: level 30 in each skill. */
    private void wren() throws Exception {
        f.query("INSERT INTO characters (account_id, realm, last_login_ws,"
                + " last_ip, hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat,"
                + " block_private, block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type,"
                + " cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item,"
                + " inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths,"
                + " npc_kills, combat_style, fatigue, x, y) SELECT a.id, r.id, 1700000000, '0.0.0.0',"
                + " 2, 8, 14, 0, 1, 2, true, 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{}', '{}', '{}', '{}', '{}', array_fill(30, ARRAY[18]), array_fill(30, ARRAY[18]),"
                + " array_fill(60000::bigint, ARRAY[18]), 0, 0, 0, 0, 0, 0, 122, 648 FROM accounts a, realms r"
                + " WHERE a.username = 'Wren' AND r.name = 'radium' RETURNING id");
    }

    @Test
    void aRealmsLabelLeadsToItsFaqAnswerAndTheRestOfTheCardToPlay() throws Exception {
        f = new WebFixture(dir, "site.realm.radium.label = Custom content",
                "site.realm.radium.label_href = /faq#what-custom-content-does-kimchi-have");
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 600, false);
        browser.navigate(site + "/");
        browser.waitFor("document.querySelector('.hm-realm .hm-figs .fig') != null");
        assertEquals("a|/faq#what-custom-content-does-kimchi-have|Custom content",
                browser.eval("(() => { const l = document.querySelector('.hm-realm-name .hm-label');"
                        + " return [l.localName, l.getAttribute('href'), l.innerText.trim()].join('|'); })()").asString(),
                "the label a link of its own, to the site's FAQ answer");
        assertEquals("div", browser.eval("document.querySelector('.hm-realm').localName").asString(),
                "no link inside a link: the card's is a link of its own over it");
        // The keyboard reaches the card's link, then the label's.
        String focused = "document.activeElement?.className ?? ''";
        for (int i = 0; i < 30 && !browser.eval(focused).asString().contains("hm-realm-link"); i++) {
            key("Tab", 9);
        }
        assertTrue(browser.eval(focused).asString().contains("hm-realm-link"), "the card's link is in the tab order");
        key("Tab", 9);
        assertTrue(browser.eval(focused).asString().contains("hm-label"), "then the label's");
        assertEquals("underline", browser.eval("getComputedStyle(document.activeElement).textDecorationLine").asString(),
                "a focused label underlined, as the site's links are");
        // Hovered, the label is underlined and the card's Play is not lit.
        String play = "getComputedStyle(document.querySelector('.hm-play')).backgroundColor";
        browser.eval("document.activeElement.blur()");
        String playAtRest = browser.eval(play).asString();
        double[] label = point(".hm-label", 0.5);
        move(label[0], label[1]);
        browser.waitFor("document.querySelector('.hm-label').matches(':hover')");
        assertEquals("underline", browser.eval("getComputedStyle(document.querySelector('.hm-label')).textDecorationLine")
                .asString());
        assertEquals(playAtRest, browser.eval(play).asString(), "the label's hover is not the card's");
        browser.screenshot(SHOTS.resolve("label-hover.png"));
        // A click on the label: the FAQ, at its answer.
        click(label[0], label[1]);
        browser.waitFor("location.pathname === '/faq' && location.hash === '#what-custom-content-does-kimchi-have'"
                + " && document.getElementById('what-custom-content-does-kimchi-have') != null");
        assertAnswerInView();
        assertEquals("1x or 2x XP rate with 30% faster in-game action speeds (skilling and fighting)|Playable with IdleRSC bots"
                + "|Improved trading with bank certificates instead of old market certificates"
                + "|Ability to uncert market certificates directly in bank|Auction House"
                + "|Custom items, sceneries, skills, monsters, and quests|Graphical reworks"
                + "|Batched skilling activities & Regular Ironman, Hardcore Ironman, and Ultimate Ironman modes available"
                + "|Fatigue disabled (optional to turn off XP gain using sleep)|Global$ PM everyone chat enabled",
                browser.eval("[...document.querySelectorAll('#what-custom-content-does-kimchi-have ul.info-list > li')]"
                        + ".map(li => li.innerText.trim()).join('|')").asString(), "the answer's bullets");
        assertEquals("More on the OpenRSC wiki: RSC Coleslaw|https://rsc.vet/wiki/index.php/RSC_Cabbage#RSC_Coleslaw|_blank"
                + "|noopener noreferrer", browser.eval("(() => { const p = document.querySelector("
                + "'#what-custom-content-does-kimchi-have ul + p'); const a = p.querySelector('a');"
                + " return [p.innerText.trim(), a.href, a.target, a.rel].join('|'); })()").asString(),
                "then the wiki's page, in a new tab");
        assertEquals("disc", browser.eval("getComputedStyle(document.querySelector('.info-list')).listStyleType").asString());
        assertTrue(browser.eval("document.getElementById('is-it-free') != null").asBoolean(), "every answer has its anchor");
        browser.screenshot(SHOTS.resolve("faq-answer.png"));
        // Loaded at the answer: there too.
        browser.navigate(site + "/news");
        browser.waitFor("location.pathname === '/news'");
        browser.navigate(site + "/faq#what-custom-content-does-kimchi-have");
        browser.waitFor("document.getElementById('what-custom-content-does-kimchi-have') != null && scrollY > 0");
        assertAnswerInView();
        // A click anywhere else on the card, its name and its figures among it, is the realm's play page.
        for (String at : List.of(".hm-realm .realm-tag", ".hm-realm .fig", ".hm-realm .rv")) {
            browser.navigate(site + "/");
            browser.waitFor("document.querySelector('.hm-realm .hm-figs .fig') != null"
                    + " && document.querySelector('.hm-label') != null");
            double[] p = point(at, at.endsWith(".rv") ? 0.2 : 0.5);
            click(p[0], p[1]);
            browser.waitFor("location.pathname === '/worlds/radium' && document.querySelectorAll('.pl-big').length === 3");
        }
        browser.viewport(390, 844, true);
        browser.navigate(site + "/");
        browser.waitFor("document.querySelector('.hm-realm .hm-figs .fig') != null && document.querySelector('.hm-label') != null");
        browser.screenshot(SHOTS.resolve("label-phone.png"));
        double[] tap = point(".hm-label", 0.5);
        click(tap[0], tap[1]);
        browser.waitFor("location.pathname === '/faq' && document.getElementById('what-custom-content-does-kimchi-have') != null");
        assertAnswerInView();
    }

    /**
     * Each realm's 3D card has a map link in its image's top-right corner once a frame shows, to the 3D map on what the
     * frame shows: its world, its floor, its camera at its angle. A click on it is the map there, not the realm's play page.
     */
    @Test
    void aCardsMapLinkOpensTheMapOnWhatItsFrameShows() throws Exception {
        SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
        realms.put("radium", List.of(1));
        realms.put("kimchi", List.of(1001));
        String cache = Objects.requireNonNull(System.getProperty("fastrsc.web.clientCache"), "fastrsc.web.clientCache");
        f = new WebFixture(dir, realms,
                "map.data_root = " + TestInputs.dataRoot(),
                "map.client_cache = " + cache,
                "map.realm.radium.conf = uranium.conf",
                "map.realm.kimchi.conf = rsccoleslaw.conf");
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        browser.navigate(site + "/");
        browser.waitFor("document.querySelectorAll('.hm-realm .hm-realm-map').length === 2");
        for (String realm : realms.keySet()) {
            String card = ".hm-realm[data-realm=" + realm + "]";
            assertTrue(browser.eval("(() => { const c = document.querySelector('" + card + " .rv').getBoundingClientRect();"
                    + " const m = document.querySelector('" + card + " .hm-realm-map').getBoundingClientRect();"
                    + " return m.width > 0 && m.top - c.top < 24 && c.right - m.right < 24; })()").asBoolean(),
                    realm + ": the link in the image's top-right corner");
            assertEquals("a|Map|", browser.eval("(() => { const m = document.querySelector('" + card + " .hm-realm-map');"
                    + " return [m.localName, m.getAttribute('aria-label'), m.getAttribute('title') ?? ''].join('|'); })()")
                    .asString(), realm + ": a link, labelled, no tooltip");
            assertMapLinkIsTheShownFrames(realm, realms.get(realm).getFirst());
        }
        browser.screenshot(Files.createDirectories(SHOTS).resolve("card-map-link.png"));

        String kimchi = ".hm-realm[data-realm=kimchi] .hm-realm-map";
        String href = browser.eval("document.querySelector('" + kimchi + "').getAttribute('href')").asString();
        double[] p = point(kimchi, 0.5);
        click(p[0], p[1]);
        browser.waitFor("location.pathname === '/map' && document.querySelector('.r-top [data-control=world-button]') != null");
        assertEquals(href, browser.eval("(() => { const u = new URL(performance.getEntriesByType('navigation')[0]?.name"
                + " ?? location.href); return u.pathname + u.search; })()").asString(), "the map, at the link's address");
        browser.screenshot(SHOTS.resolve("card-map-link-map.png"));
    }

    /**
     * The map link of {@code realm}'s card: the map in 3D (no tab named) on {@code world}, at the angle of the frame shown,
     * and where the shot's view of that frame has it.
     */
    private void assertMapLinkIsTheShownFrames(String realm, int world) throws Exception {
        String card = ".hm-realm[data-realm=" + realm + "]";
        for (int tries = 0; ; tries++) {
            String[] shown = browser.eval("(() => { const c = document.querySelector('" + card + "');"
                    + " return c.querySelector('.rv').dataset.frame + ' ' + c.querySelector('.hm-realm-map').getAttribute('href');"
                    + " })()").asString().split(" ");
            long frame = Long.parseLong(shown[0].replaceAll(".*/card3d/(\\d+)\\.jpg$", "$1"));
            URI link = URI.create(shown[1]);
            assertEquals("/map", link.getPath(), realm + ": " + link);
            Map<String, String> q = new LinkedHashMap<>();
            for (String kv : link.getRawQuery().split("&")) {
                q.put(kv.substring(0, kv.indexOf('=')), kv.substring(kv.indexOf('=') + 1));
            }
            assertEquals(String.valueOf(world), q.get("world"), realm + ": its world: " + link);
            assertFalse(q.containsKey("tab"), realm + ": the map in 3D: " + link);
            CardAngle angle = CardAngle.ALL.get(Math.floorMod(frame, CardAngle.ALL.size()));
            assertEquals(angle.yaw(), Double.parseDouble(q.get("yaw")), realm + ": the shown frame's angle: " + link);
            assertEquals(angle.pitch(), Double.parseDouble(q.get("pitch")), realm + ": the shown frame's angle: " + link);
            JsonNode shot = WebFixture.MAPPER.readTree(f.get("/api/realms/players").body()).path(realm);
            if (shot.path("frame").asLong() == frame) {
                JsonNode v = shot.path("view");
                for (String k : List.of("x", "z", "zoom")) {
                    assertEquals(v.path(k).asDouble(), Double.parseDouble(q.get(k)), realm + ": the view's " + k + ": " + link);
                }
                assertEquals(List.of("ground", "floor1", "floor2", "underground").get(v.path("floor").asInt()), q.get("floor"),
                        realm + ": the view's floor: " + link);
                return;
            }
            assertTrue(tries < 20, realm + ": the shown frame is now's within ten seconds");
            Thread.sleep(500);
        }
    }

    /** The FAQ's answer on screen, the page scrolled to it, its heading under the top bar. */
    private void assertAnswerInView() throws Exception {
        browser.waitFor("(() => { const r = document.getElementById('what-custom-content-does-kimchi-have')"
                + ".getBoundingClientRect(); const bar = document.querySelector('.hm-top').getBoundingClientRect();"
                + " return scrollY > 0 && r.top >= bar.bottom - 1 && r.top < innerHeight / 2; })()");
    }

    /** The point {@code down} of the way down the first {@code selector}, half way across. */
    private double[] point(String selector, double down) throws Exception {
        String[] xy = browser.eval("(() => { const r = document.querySelector('" + selector + "').getBoundingClientRect();"
                + " return (r.left + r.width / 2) + ',' + (r.top + r.height * " + down + "); })()").asString().split(",");
        return new double[] {Double.parseDouble(xy[0]), Double.parseDouble(xy[1])};
    }

    private void move(double x, double y) throws Exception {
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", x, "y", y));
    }

    /** A mouse's click at the page's point, as a person's lands: on whatever is drawn there. */
    private void click(double x, double y) throws Exception {
        move(x, y);
        for (String type : List.of("mousePressed", "mouseReleased")) {
            browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", x, "y", y, "button", "left", "clickCount", 1));
        }
    }

    private void key(String key, int code) throws Exception {
        for (String type : List.of("keyDown", "keyUp")) {
            browser.send("Input.dispatchKeyEvent", Map.of("type", type, "key", key, "code", key, "windowsVirtualKeyCode", code));
        }
    }

    @Test
    void theBrowserClientsPageHasTheSiteBarAndTheClientFillsTheRest() throws Exception {
        Files.createDirectories(dir.resolve("client/teavm"));
        // As the client starts: its canvas stretched over the frame, drawn at 512x346 until a later tick sizes it.
        Files.writeString(dir.resolve("client/teavm/classes.js"), "function main() {"
                + " var c = document.createElement('canvas'); c.width = 512; c.height = 346;"
                + " c.style.cssText = 'position:fixed;top:0;left:0;width:100vw;height:100vh;display:block';"
                + " document.body.appendChild(c); }\n");
        f = new WebFixture(dir, "map.play_client = client", "map.link_origin = wss://game.example.org");
        f.start();
        f.linked(1, "radium", "radium-1");
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);

        browser.navigate(site + "/worlds/radium");
        browser.waitFor("document.querySelector('a.pl-big.primary') != null");
        assertTrue(browser.eval("document.querySelector('.pl-cards > .pl-big:first-child .pl-downloads') != null"
                + " && document.querySelector('.pl-cards > .pl-big:nth-child(2)').getAttribute('href') === '/map?world=1'"
                + " && document.querySelector('.pl-cards > .pl-big:nth-child(3)').matches('a.primary')")
                .asBoolean(), "the launcher first, the map second, Play in browser third");
        // Signed out, Play in browser is the login page, which comes back to the client's page.
        browser.eval("document.querySelector('a.pl-big.primary').click()");
        browser.waitFor("location.pathname === '/login' && document.querySelector('.lg-card') != null");
        assertEquals("?return=%2Fplay%2Fweb%3Fworld%3D1", browser.eval("location.search").asString());
        f.signIn(browser, site, "Wren", "/worlds/radium");
        // Signed in, Play in browser brings the characters to the front over the page, which keeps their place; the
        // page stays. Escape puts them back, as does the shade.
        browser.navigate(site + "/worlds/radium");
        browser.waitFor("document.querySelector('a.pl-big.primary') != null && document.getElementById('characters') != null");
        double before = browser.eval("document.querySelector('.hm-footer').getBoundingClientRect().top").asDouble();
        browser.eval("document.querySelector('a.pl-big.primary').click()");
        browser.waitFor("document.querySelector('#characters.front[role=dialog]') != null"
                + " && document.querySelector('.ch-backdrop') != null"
                + " && document.getElementById('characters').getAnimations().length === 0");
        assertTrue(browser.eval("(() => { const c = document.getElementById('characters').getBoundingClientRect();"
                + " return c.left > 0 && c.right < innerWidth && c.top > 0 && c.bottom < innerHeight; })()").asBoolean(),
                "the characters over the page, inside the screen");
        assertEquals(before, browser.eval("document.querySelector('.hm-footer').getBoundingClientRect().top").asDouble(), 1,
                "the page under them as it was");
        browser.screenshot(SHOTS.resolve("play-in-browser-front.png"));
        browser.eval("window.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape'}))");
        browser.waitFor("document.querySelector('#characters.front') == null && document.querySelector('.ch-backdrop') == null");
        browser.eval("document.querySelector('a.pl-big.primary').click()");
        browser.waitFor("document.querySelector('.ch-backdrop') != null");
        browser.eval("document.querySelector('.ch-backdrop').click()");
        browser.waitFor("document.querySelector('#characters.front') == null");
        assertEquals("/worlds/radium", browser.eval("location.pathname + location.search + location.hash").asString());
        browser.screenshot(SHOTS.resolve("play-in-browser-scrolled.png"));
        // Without a character in the world's realm, the client's page sends the user to the realm's page, where one is
        // made.
        browser.navigate(site + "/play/web?world=1");
        browser.waitFor("location.pathname === '/worlds/radium' && document.querySelector('a.pl-big.primary') != null");
        f.realmBooted();
        // A boot registers the world afresh, its link cleared until its JVM's endpoint publishes it again.
        f.linked(1, "radium", "radium-1");
        browser.navigate(site + "/play/web?world=1");
        browser.waitFor("location.pathname === '/play/web' && document.querySelector('iframe') != null"
                + " && document.querySelector('iframe').contentDocument?.querySelector('canvas') != null");
        assertEquals("Play|Map|Bots|Rules|Hiscores|FAQ",
                browser.eval("[...document.querySelectorAll('.cl-top .hm-nav a')].map(a => a.innerText).join('|')").asString());
        assertEquals("Play", browser.eval("document.querySelector('.cl-top .hm-nav a.on').innerText").asString());
        assertTrue(browser.eval("document.querySelector('.cl-top [data-control=world-button]').innerText.includes('World 1')")
                .asBoolean());
        assertTrue(browser.eval("(() => { const bar = document.querySelector('.cl-top').getBoundingClientRect();"
                + " const r = document.querySelector('iframe').getBoundingClientRect();"
                + " return r.top === bar.bottom && r.left === 0 && r.width === innerWidth && r.bottom === innerHeight; })()")
                .asBoolean(), "the client fills the page under the bar");
        assertEquals("512x346", browser.eval("(() => { const c = document.querySelector('iframe').contentDocument"
                + ".querySelector('canvas'); const fit = getComputedStyle(c).objectFit; return fit === 'none'"
                + " ? c.width + 'x' + c.height : fit; })()").asString(), "a frame drawn before the client sizes its canvas is"
                + " shown at its own size, not blown up");
        browser.screenshot(SHOTS.resolve("client.png"));
        browser.eval("document.querySelector('[data-control=world-button]').click()");
        browser.waitFor("document.querySelector('.cl-worlds .wl-row.on') != null");
        assertEquals("/play/web?world=1&character=Wren",
                browser.eval("document.querySelector('.cl-worlds .wl-row').getAttribute('href')").asString());
        browser.screenshot(SHOTS.resolve("client-worlds.png"));

        // The character button beside the world button names the character played, the one last played; its panel
        // lists the realm's characters as the characters page does, by name to start, its headings sorting them.
        f.query("UPDATE signup_policy SET accounts_need_login = false RETURNING 1");
        for (String name : new String[] {"Ash Pine", "Birch", "Cedar"}) {
            assertEquals(201, browser.eval("fetch('/api/accounts', {method: 'POST', headers: {'Content-Type':"
                    + " 'application/json'}, body: JSON.stringify({name: '" + name + "'})}).then(r => r.status)").asInt());
        }
        f.query("UPDATE characters SET last_login_ws = 1700000100 WHERE id = " + characterOf("Cedar") + " RETURNING id");
        f.query("UPDATE characters SET last_login_ws = 1700000000 WHERE id = " + characterOf("Ash Pine") + " RETURNING id");
        f.query("UPDATE characters SET last_login_ws = 1600000000 WHERE id = " + characterOf("Wren") + " RETURNING id");
        browser.navigate(site + "/play/web?world=1");
        browser.waitFor("document.querySelector('iframe')?.getAttribute('src') === '/play/web/frame?world=1&character=Cedar'");
        assertEquals("character-button", browser.eval("document.querySelector('[data-control=world-button]')"
                + ".nextElementSibling.dataset.control").asString(), "right after the world button");
        assertEquals("Cedar", browser.eval("document.querySelector('[data-control=character-button]').innerText.trim()")
                .asString());
        browser.eval("document.querySelector('[data-control=character-button]').click()");
        browser.waitFor("document.querySelector('.cl-characters .ch-row.on') != null");
        assertEquals("Ash Pine|Birch|Cedar|Wren", browser.eval("[...document.querySelectorAll('.cl-characters .ch-name')]"
                + ".map(n => n.innerText).join('|')").asString());
        assertEquals("Cedar", browser.eval("document.activeElement.querySelector('.ch-name').innerText").asString(),
                "the one played focused");
        assertTrue(browser.eval("(() => { const b = document.querySelector('[data-control=character-button]')"
                + ".getBoundingClientRect(); const p = document.querySelector('[data-control=characters]').getBoundingClientRect();"
                + " return Math.abs(p.left - b.left) < 1 && p.top >= b.bottom && document.querySelector('.cl-worlds') == null"
                + " && document.querySelector('[data-control=character-button]').getAttribute('aria-expanded') === 'true'; })()")
                .asBoolean(), "the panel under its button, the world panel shut");
        browser.screenshot(SHOTS.resolve("client-characters.png"));
        browser.type(".cl-characters .cf-find input", "bir");
        browser.waitFor("document.querySelectorAll('.cl-characters .ch-row').length === 1");
        assertEquals("/play/web?world=1&character=Birch",
                browser.eval("document.querySelector('.cl-characters .ch-row').getAttribute('href')").asString());
        assertEquals("1 / 4", browser.eval("document.querySelector('.cl-characters .ch-foot').innerText").asString());
        browser.screenshot(SHOTS.resolve("client-characters-filtered.png"));
        browser.eval("document.querySelector('.cl-characters .ch-row').click()");
        browser.waitFor("location.search === '?world=1&character=Birch'"
                + " && document.querySelector('iframe')?.getAttribute('src') === '/play/web/frame?world=1&character=Birch'"
                + " && document.querySelector('.cl-characters') == null");
        assertEquals("Birch", browser.eval("document.querySelector('[data-control=character-button]').innerText.trim()")
                .asString());
        // A world picked keeps the character.
        browser.eval("document.querySelector('[data-control=world-button]').click()");
        browser.waitFor("document.querySelector('.cl-worlds .wl-row.on') != null");
        assertEquals("/play/web?world=1&character=Birch",
                browser.eval("document.querySelector('.cl-worlds .wl-row').getAttribute('href')").asString());

        browser.viewport(390, 844, true);
        browser.navigate(site + "/play/web?world=1");
        browser.waitFor("getComputedStyle(document.querySelector('.hm-tabs')).display === 'grid'"
                + " && document.querySelector('iframe') != null");
        assertTrue(browser.eval("(() => { const r = document.querySelector('iframe').getBoundingClientRect();"
                + " return r.bottom === document.querySelector('.hm-tabs').getBoundingClientRect().top; })()").asBoolean(),
                "the client stops at the tab bar");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        assertTrue(browser.eval(BAR_FITS).asBoolean(), "the phone's bar holds its controls side by side");
        browser.screenshot(SHOTS.resolve("client-phone.png"));
        browser.eval("document.querySelector('[data-control=character-button]').click()");
        browser.waitFor("document.querySelector('.cl-characters .ch-row.on') != null");
        assertTrue(browser.eval("(() => { const p = document.querySelector('.cl-characters').getBoundingClientRect();"
                + " return p.left >= 0 && p.right <= innerWidth"
                + " && p.bottom <= document.querySelector('.hm-tabs').getBoundingClientRect().top; })()").asBoolean(),
                "the panel on the screen, over the tab bar");
        browser.screenshot(SHOTS.resolve("client-phone-characters.png"));
        assertEquals("844 390", browser.eval("document.documentElement.scrollHeight + ' ' + document.documentElement.scrollWidth")
                .asString(), "the phone's page never scrolls");
        // A desktop window dragged as narrow as it goes, under the phone's breakpoint.
        browser.viewport(500, 700, false);
        browser.navigate(site + "/play/web?world=1");
        browser.waitFor("getComputedStyle(document.querySelector('.hm-tabs')).display === 'grid'"
                + " && document.querySelector('iframe') != null");
        assertTrue(browser.eval(BAR_FITS).asBoolean(), "the narrow bar holds its controls side by side");
        browser.screenshot(SHOTS.resolve("client-narrow.png"));
        assertEquals("700 500", browser.eval("document.documentElement.scrollHeight + ' ' + document.documentElement.scrollWidth")
                .asString(), "the narrow page never scrolls");
    }

    /** A table's rows as they scroll inside its card: overflow, their gutter, the head's, and whether the head is as wide. */
    private static String scroller(String head, String rows) {
        return "(() => { const h = document.querySelector('" + head + "'), r = document.querySelector('" + rows + "');"
                + " const s = getComputedStyle(r); return [s.overflowY, s.scrollbarGutter, getComputedStyle(h).scrollbarGutter,"
                + " h.clientWidth === r.clientWidth].join(' '); })()";
    }

    private static final String IN_CARD = "auto stable stable true";

    /** The client page's top bar: what it shows side by side, none over another, the last inside the screen. */
    private static final String BAR_FITS = "(() => { const els = [...document.querySelector('.cl-top').children]"
            + ".map(e => e.getBoundingClientRect()).filter(r => r.width > 0);"
            + " return els.every((r, i) => i === 0 || els[i - 1].right <= r.left + 0.5) && els.at(-1).right <= innerWidth; })()";

    private String characterOf(String account) throws Exception {
        return f.query("SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = '"
                + account + "'").getFirst();
    }

    @Test
    void aNewUserMakesTheirFirstCharacterBeforeAnythingElse() throws Exception {
        f = new WebFixture(dir);
        f.start();
        f.realmBooted();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        // The browser begins the sign-in (its binding cookie set), the provider grants it, the browser comes back.
        browser.navigate(site + "/api/auth/oauth/discord/start?return=/characters");
        browser.waitFor("location.href.includes('/authorize?')");
        String back = f.provider.grant(java.net.URI.create(browser.eval("location.href").asString()), "4001", "fresh", "Fresh");
        browser.navigate(site + back);
        browser.waitFor("location.pathname === '/welcome' && document.querySelector('.wc-card .ch-new input') != null");
        assertTrue(browser.eval("document.querySelector('.ch-table') == null").asBoolean(), "no characters page before the first");
        browser.waitFor("document.activeElement === document.querySelector('.wc-card .ch-new input')");
        assertTrue(browser.eval("document.querySelector('.wc-card .ch-new.first') != null").asBoolean(), "the field lit");
        browser.screenshot(SHOTS.resolve("welcome.png"));
        browser.viewport(390, 844, true);
        browser.waitFor("getComputedStyle(document.querySelector('.hm-tabs')).display === 'grid'");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        browser.screenshot(SHOTS.resolve("welcome-phone.png"));
        browser.viewport(1440, 900, false);
        // Gated from its first paint: the page sent for another of the user's pages opens on the step.
        browser.navigate(site + "/characters");
        browser.waitFor("document.querySelector('.wc-card') != null");
        assertEquals("/welcome", browser.eval("location.pathname").asString());
        // The account page is not gated: a user can log out before making a character.
        browser.navigate(site + "/account");
        browser.waitFor("document.querySelector('.ac-page .ac-foot button') != null");
        assertEquals("/account", browser.eval("location.pathname").asString());
        browser.navigate(site + "/welcome");
        browser.waitFor("document.querySelector('.wc-card .ch-new input') != null");

        browser.type(".wc-card .ch-new input", "Fresh One");
        browser.waitFor("document.querySelector('.name-field.free') != null");
        browser.eval("document.querySelector('.wc-card .ch-new button[type=submit]').click()");
        browser.waitFor("location.pathname.startsWith('/worlds/') && location.hash === '#characters'"
                + " && document.querySelector('.ch-row.fresh') != null");
        assertTrue(browser.eval("document.querySelector('.ch-row.fresh').innerText").asString().contains("Fresh One"));
        browser.navigate(site + "/account");
        browser.waitFor("document.querySelector('.ac-row') != null");
    }

    /**
     * Play in browser's characters and the client's character panel make a new account, each its name field after the
     * rows: a name taken is refused there, by the live check and by the website on Create; a name made plays at once, the
     * client's frame never logged in as another character while the user's answer is still to come. A user with no
     * character in the realm finds the field first, lit and focused, on the page and at the front.
     */
    @Test
    void playInBrowsersCharactersMakeANewAccountWhichPlaysAtOnce() throws Exception {
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "function main() {}\n");
        f = new WebFixture(dir, "map.play_client = client", "map.link_origin = wss://game.example.org");
        f.start();
        f.realmBooted();
        f.linked(1, "radium", "radium-1");
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        f.signIn(browser, site, "Wren", "/worlds/radium");

        // At the front: the field after the table, a row's the focus, not the field's.
        browser.navigate(site + "/worlds/radium");
        browser.waitFor("document.querySelector('a.pl-big.primary') != null && document.querySelectorAll('.ch-row').length === 1");
        assertTrue(browser.eval("document.querySelector('.pl-new .ch-new.first') == null").asBoolean(), "the page's field unlit");
        browser.eval("document.querySelector('a.pl-big.primary').click()");
        browser.waitFor("document.querySelector('#characters.front') != null"
                + " && document.getElementById('characters').getAnimations().length === 0");
        assertTrue(browser.eval("(() => { const n = document.querySelector('#characters > .ch-new');"
                + " return n != null && !n.classList.contains('first') && n.previousElementSibling.classList.contains('ch-split')"
                + " && !n.contains(document.activeElement); })()").asBoolean(), "the field after the table, unlit");
        browser.screenshot(SHOTS.resolve("front-new-account.png"));
        // Taken, by the live check: Create stays off.
        browser.type("#characters .ch-new input", "Kestrel");
        browser.waitFor("document.querySelector('#characters .name-field.refused') != null");
        assertEquals("Taken", browser.eval("document.querySelector('#characters .ch-new-why').innerText").asString());
        assertTrue(browser.eval("document.querySelector('#characters .ch-new button[type=submit]').disabled").asBoolean());
        browser.screenshot(SHOTS.resolve("front-refused.png"));
        // Taken between the check and Create: the website's refusal, the same line.
        browser.eval("document.querySelector('#characters .ch-new input').select()");
        browser.type("#characters .ch-new input", "Fern");
        browser.waitFor("document.querySelector('#characters .name-field.free') != null");
        assertEquals(201, browser.eval("fetch('/api/accounts', {method: 'POST', headers: {'Content-Type': 'application/json'},"
                + " body: JSON.stringify({name: 'Fern'})}).then(r => r.status)").asInt());
        browser.eval("document.querySelector('#characters .ch-new button[type=submit]').click()");
        browser.waitFor("document.querySelector('#characters .ch-new-why').innerText === 'Taken'");
        assertEquals("/worlds/radium", browser.eval("location.pathname").asString(), "still at the front");
        // Made: the client as it at once, no frame for another before it.
        browser.eval("window.__frames = []; new MutationObserver(() => { const s = document.querySelector('iframe')"
                + "?.getAttribute('src'); if (s && window.__frames.at(-1) !== s) window.__frames.push(s); })"
                + ".observe(document.body, {subtree: true, childList: true, attributes: true})");
        browser.eval("document.querySelector('#characters .ch-new input').select()");
        browser.type("#characters .ch-new input", "Birch");
        browser.waitFor("document.querySelector('#characters .name-field.free') != null");
        browser.eval("document.querySelector('#characters .ch-new button[type=submit]').click()");
        browser.waitFor("location.pathname === '/play/web' && location.search === '?world=1&character=Birch'"
                + " && document.querySelector('iframe')?.getAttribute('src') === '/play/web/frame?world=1&character=Birch'");
        assertEquals("/play/web/frame?world=1&character=Birch", browser.eval("window.__frames.join(' ')").asString());

        // The client's character panel: the field at its foot; made, it is played at once.
        browser.eval("document.querySelector('[data-control=character-button]').click()");
        browser.waitFor("document.querySelector('.cl-characters .ch-row.on') != null");
        assertEquals("Birch|Fern|Wren", browser.eval("[...document.querySelectorAll('.cl-characters .ch-name')]"
                + ".map(n => n.innerText).join('|')").asString());
        assertTrue(browser.eval("(() => { const n = document.querySelector('.cl-characters > .ch-new');"
                + " return n != null && !n.classList.contains('first') && n.previousElementSibling.classList.contains('ch-foot'); })()")
                .asBoolean(), "the field at the panel's foot, unlit");
        assertEquals("Birch", browser.eval("document.activeElement.querySelector('.ch-name').innerText").asString(),
                "the one played focused");
        browser.screenshot(SHOTS.resolve("client-panel-new-account.png"));
        browser.type(".cl-characters .ch-new input", "Wren");
        browser.waitFor("document.querySelector('.cl-characters .ch-new-why').innerText === 'Taken'");
        browser.screenshot(SHOTS.resolve("client-panel-refused.png"));
        browser.eval("document.querySelector('.cl-characters .ch-new input').select()");
        browser.type(".cl-characters .ch-new input", "Cedar");
        browser.waitFor("document.querySelector('.cl-characters .name-field.free') != null");
        browser.eval("document.querySelector('.cl-characters .ch-new button[type=submit]').click()");
        browser.waitFor("location.search === '?world=1&character=Cedar' && document.querySelector('.cl-characters') == null"
                + " && document.querySelector('iframe')?.getAttribute('src') === '/play/web/frame?world=1&character=Cedar'");
        assertEquals("/play/web/frame?world=1&character=Birch /play/web/frame?world=1&character=Cedar",
                browser.eval("window.__frames.join(' ')").asString(), "no frame for another character between");
        browser.waitFor("document.querySelector('[data-control=character-button]').innerText.trim() === 'Cedar'");

        // A phone: the panel on the screen, the field in it.
        browser.viewport(390, 844, true);
        browser.waitFor("getComputedStyle(document.querySelector('.hm-tabs')).display === 'grid'");
        browser.eval("document.querySelector('[data-control=character-button]').click()");
        browser.waitFor("document.querySelector('.cl-characters .ch-row.on') != null");
        assertTrue(browser.eval("(() => { const n = document.querySelector('.cl-characters .ch-new').getBoundingClientRect();"
                + " return n.left >= 0 && n.right <= innerWidth"
                + " && n.bottom <= document.querySelector('.hm-tabs').getBoundingClientRect().top; })()").asBoolean(),
                "the field on the screen, over the tab bar");
        browser.screenshot(SHOTS.resolve("client-panel-phone.png"));
        browser.viewport(1440, 900, false);

        // A user with no character in the realm: the field first, lit and focused, on the page and at the front.
        f.operator.accounts().create("Oak", WebFixture.PASSWORD, "0.0.0.0");
        f.query("DELETE FROM characters WHERE account_id = (SELECT id FROM accounts WHERE username = 'Oak') RETURNING id");
        assertEquals(200, browser.eval("fetch('/api/auth/logout', {method: 'POST', headers: {'Content-Type':"
                + " 'application/json'}, body: '{}'}).then(r => r.status)").asInt());
        f.signIn(browser, site, "Oak", "/worlds/radium");
        browser.navigate(site + "/worlds/radium");
        browser.waitFor("document.querySelector('a.pl-big.primary') != null && document.querySelector('.ch-empty') != null");
        assertTrue(browser.eval("document.querySelector('.pl-new .ch-new.first') != null").asBoolean(), "the page's field lit");
        browser.eval("document.querySelector('a.pl-big.primary').click()");
        browser.waitFor("document.querySelector('#characters.front') != null"
                + " && document.getElementById('characters').getAnimations().length === 0");
        browser.waitFor("document.activeElement === document.querySelector('#characters .ch-new input')");
        assertTrue(browser.eval("(() => { const n = document.querySelector('#characters > .ch-new');"
                + " return n.classList.contains('first') && n.nextElementSibling.classList.contains('ch-split'); })()").asBoolean(),
                "the field first, lit");
        browser.screenshot(SHOTS.resolve("front-first.png"));
        browser.viewport(390, 844, true);
        browser.waitFor("getComputedStyle(document.querySelector('.hm-tabs')).display === 'grid'");
        assertTrue(browser.eval("(() => { const n = document.querySelector('#characters .ch-new').getBoundingClientRect();"
                + " return n.left >= 0 && n.right <= innerWidth && n.top >= 0 && n.bottom <= innerHeight; })()").asBoolean(),
                "the field on the phone's screen");
        browser.screenshot(SHOTS.resolve("front-first-phone.png"));
        browser.viewport(1440, 900, false);
        browser.type("#characters .ch-new input", "Oaken");
        browser.waitFor("document.querySelector('#characters .name-field.free') != null");
        browser.eval("document.querySelector('#characters .ch-new button[type=submit]').click()");
        browser.waitFor("location.pathname === '/play/web' && location.search === '?world=1&character=Oaken'"
                + " && document.querySelector('iframe')?.getAttribute('src') === '/play/web/frame?world=1&character=Oaken'");
    }

    /**
     * With invite codes set, a new user's sign-in comes back to the login page's code field: a wrong code says so and
     * makes no user, the right one goes on to the first-character step.
     */
    @Test
    void aNewUserGivesAnInviteCodeAfterTheProvider() throws Exception {
        java.util.List<String> settings = new java.util.ArrayList<>();
        settings.add("site.invite_codes = open-sesame");
        f = new WebFixture(dir, settings.toArray(String[]::new));
        f.start();
        f.realmBooted();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        browser.navigate(site + "/api/auth/oauth/discord/start?return=/characters");
        browser.waitFor("location.href.includes('/authorize?')");
        String back = f.provider.grant(java.net.URI.create(browser.eval("location.href").asString()), "4201", "guest", "Guest");
        browser.navigate(site + back);
        browser.waitFor("location.pathname === '/login' && document.querySelector('.lg-invite input') != null");
        assertTrue(browser.eval("document.querySelector('.lg-card a.btn') == null").asBoolean(), "the code alone, no provider button");
        browser.screenshot(SHOTS.resolve("invite.png"));

        browser.type(".lg-invite input", "wrong-code");
        browser.eval("document.querySelector('.lg-invite button[type=submit]').click()");
        browser.waitFor("document.querySelector('.lg-invite .ch-new-why').innerText.trim() === 'Wrong code'");
        assertEquals(java.util.List.of("0"), f.query("SELECT count(*) FROM user_logins WHERE subject = '4201'"));
        browser.screenshot(SHOTS.resolve("invite-wrong.png"));

        browser.eval("document.querySelector('.lg-invite input').select()");
        browser.type(".lg-invite input", "open-sesame");
        browser.eval("document.querySelector('.lg-invite button[type=submit]').click()");
        browser.waitFor("location.pathname === '/welcome' && document.querySelector('.wc-card .ch-new input') != null");
        assertEquals(java.util.List.of("1"), f.query("SELECT count(*) FROM user_logins WHERE subject = '4201'"));
    }

    @Test
    void signedOutPlayInBrowserSignsInMakesTheFirstCharacterThenOpensTheClientAsIt() throws Exception {
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "function main() {}\n");
        java.util.List<String> settings = new java.util.ArrayList<>();
        settings.addAll(java.util.List.of("map.play_client = client", "map.link_origin = wss://game.example.org"));
        f = new WebFixture(dir, settings.toArray(String[]::new));
        f.start();
        f.realmBooted();
        f.linked(1, "radium", "radium-1");
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);

        browser.navigate(site + "/worlds/radium");
        browser.waitFor("document.querySelector('a.pl-big.primary') != null");
        browser.eval("document.querySelector('a.pl-big.primary').click()");
        browser.waitFor("location.pathname === '/login' && document.querySelector('.lg-card .btn') != null");
        assertEquals("Log in with Discord", browser.eval("document.querySelector('.lg-card .btn').innerText.trim()")
                .asString());
        browser.screenshot(SHOTS.resolve("login.png"));
        browser.eval("document.querySelector('.lg-card .btn').click()");
        browser.waitFor("location.href.includes('/authorize?')");
        String back = f.provider.grant(java.net.URI.create(browser.eval("location.href").asString()), "4101", "player", "Player");
        browser.navigate(site + back);
        // A new user: the first-character step first, then the page asked for.
        browser.waitFor("location.pathname === '/welcome' && document.querySelector('.wc-card .ch-new input') != null");
        browser.type(".wc-card .ch-new input", "Player One");
        browser.waitFor("document.querySelector('.name-field.free') != null");
        browser.eval("document.querySelector('.wc-card .ch-new button[type=submit]').click()");
        browser.waitFor("location.pathname === '/play/web' && location.search === '?world=1'"
                + " && /^\\/play\\/web\\/frame\\?world=1&character=Player%20One$/"
                + ".test(document.querySelector('iframe')?.getAttribute('src'))");
        assertEquals("/play/web/frame?world=1&character=Player%20One",
                browser.eval("document.querySelector('iframe').getAttribute('src')").asString(), "logged in as the new character");
        browser.screenshot(SHOTS.resolve("client-signed-in.png"));
        // After a logout the client asks the frame for a new token; signed out of the website, the frame sends the
        // page to the sign-in, back to the client's page.
        browser.waitFor("document.querySelector('iframe').contentWindow.OPENRSC?.relogin != null");
        String again = "new Promise(r => document.querySelector('iframe').contentWindow.OPENRSC.relogin("
                + "(a, t) => r(a + ':' + (t.length > 0))))";
        assertEquals("Player One:true", browser.eval(again).asString(), "a new token for the character");
        assertEquals(200, browser.eval("fetch('/api/auth/logout', {method: 'POST', headers: {'Content-Type':"
                + " 'application/json'}, body: '{}'}).then(r => r.status)").asInt());
        browser.eval("document.querySelector('iframe').contentWindow.OPENRSC.relogin(() => undefined)");
        browser.waitFor("location.pathname === '/login'");
        assertEquals("?return=%2Fplay%2Fweb%3Fworld%3D1", browser.eval("location.search").asString());
    }
}
