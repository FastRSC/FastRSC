package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.admin.Users;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The staff pages in a headless Chromium against the website over a real database ({@link WebFixture}, two realms):
 * signed out, {@code /staff} goes to the login page; a player has no Staff link, and {@code /staff} sends them home. A
 * Moderator has the top bar's Staff link, which opens the first realm's characters under the site's top bar with the
 * worlds (the fixture's worlds down); an old search link ({@code /staff?q=}) lands on them filtered; finds a player by
 * name and opens its character's page (its stored panels, its save's quests, its logs), and from there their player's
 * page in that realm: the user, its accounts' characters in one realm at a time by the realm
 * switch, the activity and the sessions, no address, no rank to set; the audit, their own rows alone, their views and
 * sign-ins left out until asked for, filtered by actions from its menu by label, each row a plain line; a realm's characters and the logins, each newest first with no search, the characters a page at a time and
 * narrowed by a name or a former name, never by an address, no address, no row's id in the page; then mutes the player
 * from its page, and shadow mutes them for a custom length; a ban for good waits for its confirmation, then is refused
 * for want of a fresh sign-in; bans the player for an hour and lifts the ban. An Admin sets the player's rank from its
 * page once signed in again, and sees the characters' addresses and finds them by one; bans an IP, the form's controls one
 * height on one line with its message below them, and lifts it. Run by {@code
 * :web:browserTest}, which needs a Chromium ({@link Chromium}); each step's capture is in {@code web/build/browser/}.
 */
@Tag("browser")
class StaffPageBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser"));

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
    void theStaffPagesAreStaffsAlone() throws Exception {
        java.util.SequencedMap<String, java.util.List<Integer>> realms = new java.util.LinkedHashMap<>();
        realms.put("radium", java.util.List.of(1));
        realms.put("kimchi", java.util.List.of(2));
        f = new WebFixture(dir, realms);
        StaffEndpointsTest.character(f, "Wren");
        try (java.sql.Connection c = f.operator.deployment().db().connection()) {
            int kimchi = (int) HomeDemoHost.one(c, "SELECT id FROM realms WHERE name = 'kimchi'");
            HomeDemoHost.character(c, "Wren", "kimchi", kimchi, 18, 60, new java.util.Random(2), 2, false,
                    System.currentTimeMillis() - 7_200_000, null, 0);
            c.commit();
        }
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.start();
        site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));

        browser.navigate(site + "/staff");
        browser.waitFor("location.pathname === '/login'");
        assertEquals("/staff", browser.eval("new URLSearchParams(location.search).get('return')").asString());

        logIn("Wren");
        browser.navigate(site + "/staff");
        browser.waitFor("location.pathname === '/' && document.querySelector('a.hm-user') != null");
        assertFalse(browser.eval("document.querySelector('a.hm-staff') != null").asBoolean(), "no Staff link for a player");
        logOut();

        logIn("Kestrel");
        browser.navigate(site + "/hiscores");
        browser.waitFor("document.querySelector('a.hm-staff') != null");
        browser.eval("document.querySelector('a.hm-staff').click()");
        String listed = "document.querySelectorAll('.st-clist.st-row:not([aria-hidden])')";
        browser.waitFor("location.pathname === '/staff/characters' && location.search === '' && " + listed + ".length > 0");
        assertTrue(browser.eval("document.querySelector('a.hm-staff').classList.contains('on')").asBoolean());
        assertEquals("Characters,Users,Audit", browser.eval("[...document.querySelectorAll('.st-nav a')].map(a => a.textContent).join(',')")
                .asString(), "no Search link");
        assertEquals("/staff/characters?realm=radium", browser.eval("document.querySelector('.st-tools .realm-switch [aria-checked=true]')"
                + ".getAttribute('href')").asString(), "the first realm's");
        type(".st-find input", "wre");
        browser.eval("document.querySelector('.st-find').requestSubmit()");
        browser.waitFor("location.search === '?realm=radium&q=wre' && " + listed + ".length === 1");
        browser.waitFor("document.querySelector('.st-world[data-world=\"1\"].down') != null");
        browser.screenshot(SHOTS.resolve("staff-filtered.png"));
        browser.navigate(site + "/staff?q=wre");
        browser.waitFor("location.pathname === '/staff/characters' && location.search === '?q=wre' && " + listed + ".length === 1"
                + " && document.querySelector('.st-find input').value === 'wre'");
        assertEquals("Wren", browser.eval(listed + "[0].querySelector('a.st-link').textContent").asString(), "an old search link, filtered");
        browser.eval(listed + "[0].querySelector('a.st-link').click()");
        character();
        browser.eval("[...document.querySelectorAll('.st-who a.btn')].find(a => a.textContent === 'Player').click()");
        browser.waitFor("location.pathname === '/staff/p/Wren' && location.search === '?realm=radium'"
                + " && document.querySelectorAll('.st-chars.st-row').length === 1");
        assertEquals("/staff/c/radium/Wren", browser.eval("document.querySelector('.st-chars.st-row a.st-link').getAttribute('href')").asString(),
                "an account's character in the realm shown");
        browser.waitFor("document.querySelector('.st-act.st-row:not([aria-hidden]), .st-card .st-empty') != null");
        String page = browser.eval("document.querySelector('.st-page').innerText").asString();
        assertTrue(page.contains("Wren") && page.contains("Accounts"), page);
        assertFalse(page.contains("0.0.0.0"), "no address for a Moderator: " + page);
        assertFalse(browser.eval("[...document.querySelectorAll('.st-chars.st-thead span')].some(s => s.textContent === 'Realm')").asBoolean(),
                "one realm at a time: no Realm column");
        assertTrue(browser.eval("[...document.querySelectorAll('.st-nav a')].find(a => a.textContent === 'Characters')"
                + ".getAttribute('aria-current') === 'page'").asBoolean(), "a player's page is the characters'");
        browser.screenshot(SHOTS.resolve("staff-player.png"));
        String radiumRow = browser.eval("document.querySelector('.st-chars.st-row').innerText").asString();
        browser.eval("document.querySelector('.st-titled .realm-switch a[href=\"/staff/p/Wren?realm=kimchi\"]').click()");
        browser.waitFor("location.search === '?realm=kimchi' && document.querySelectorAll('.st-chars.st-row').length === 1"
                + " && document.querySelector('.st-titled .realm-switch [aria-checked=true]').getAttribute('href') === '/staff/p/Wren?realm=kimchi'");
        String kimchiRow = browser.eval("document.querySelector('.st-chars.st-row').innerText").asString();
        assertTrue(kimchiRow.startsWith("Wren") && !kimchiRow.equals(radiumRow), "Wren's Kimchi character: " + kimchiRow + " / " + radiumRow);
        browser.screenshot(SHOTS.resolve("staff-player-kimchi.png"));
        browser.eval("[...document.querySelectorAll('.st-tabs button')].find(b => b.textContent === 'Sessions').click()");
        browser.waitFor("document.querySelector('.st-sess.st-thead') != null");
        assertFalse(browser.eval("document.querySelector('.st-sess.ips') != null").asBoolean(), "no address column");

        browser.eval("[...document.querySelectorAll('.st-nav a')].find(a => a.textContent === 'Audit').click()");
        browser.waitFor("location.pathname === '/staff/audit' && document.querySelector('.st-card .st-empty') != null");
        assertEquals(0, browser.eval("document.querySelectorAll('.st-act.st-row:not([aria-hidden])').length").asInt(),
                "the Moderator's views and sign-ins left out until asked for, and no real action yet");
        assertFalse(browser.eval("[...document.querySelectorAll('.st-filter .section-label')].some(l => l.textContent === 'By')")
                .asBoolean(), "no issuer to choose below Admin");
        actionFilter();
        lists();

        browser.navigate(site + "/staff/p/Wren");
        browser.waitFor("document.querySelector('.st-sanction select') != null");
        assertTrue(browser.eval("[...document.querySelectorAll('.st-sanction button')].every(b => b.disabled)").asBoolean(),
                "nothing given before a length is chosen");
        sanction("1440", "caps", "Mute");
        waitForQuery("SELECT u.mute_until_ms FROM accounts a JOIN users u ON u.id = a.user_id"
                + " WHERE a.username = 'Wren' AND u.mute_until_ms <> 0", "Wren muted");
        browser.waitFor("[...document.querySelectorAll('.sanction b')].some(b => b.textContent === 'Muted')");
        choose("custom", "");
        browser.waitFor("document.querySelector('.st-minutes input') != null");
        type(".st-minutes input", "2880");
        browser.eval("document.querySelector('.st-check input').click()");
        press("Mute");
        waitForQuery("SELECT 1 FROM staff_actions WHERE action = 'mute' AND detail ->> 'minutes' = '2880' AND detail ->> 'shadow' = 'true'",
                "the custom length's staff row");

        f.ageSignIns("Kestrel", Users.STEP_UP_MS + 1);
        choose("-1", "");
        browser.waitFor("[...document.querySelectorAll('.st-sanction button')].find(b => b.textContent === 'Ban')?.disabled === true");
        type(".st-reason input", "botting");
        press("Ban");
        browser.waitFor("[...document.querySelectorAll('.st-sanction button')].some(b => b.textContent === 'Confirm')");
        assertTrue(f.query("SELECT 1 FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'Wren' AND u.banned_until_ms <> 0")
                .isEmpty(), "nothing for good before it is confirmed");
        press("Confirm");
        browser.waitFor("document.querySelector('.st-sanction .st-error')?.textContent === 'sign in again to do this'");
        browser.screenshot(SHOTS.resolve("staff-step-up.png"));
        assertTrue(f.query("SELECT 1 FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'Wren' AND u.banned_until_ms <> 0")
                .isEmpty(), "a sign-in no longer fresh bans for good only once signed in again");

        sanction("60", "", "Ban");
        waitForQuery("SELECT 1 FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'Wren' AND u.banned_until_ms > 0", "Wren banned");
        browser.waitFor("[...document.querySelectorAll('.sanction b')].some(b => b.textContent === 'Banned')");
        browser.waitFor("[...document.querySelectorAll('.st-act.st-row .st-action')].some(e => e.textContent === 'Ban')");
        browser.screenshot(SHOTS.resolve("staff-sanctions.png"));
        browser.eval("[...document.querySelectorAll('.sanction')].find(s => s.querySelector('b').textContent === 'Banned')"
                + ".querySelector('button').click()");
        waitForQuery("SELECT 1 FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'Wren' AND u.banned_until_ms = 0", "the ban lifted");
        browser.waitFor("![...document.querySelectorAll('.sanction b')].some(b => b.textContent === 'Banned')");
        realActions();

        browser.viewport(390, 844, true);
        browser.navigate(site + "/staff/p/Wren");
        browser.waitFor("document.querySelectorAll('.st-chars.st-row').length === 1");
        assertTrue(browser.eval("[...document.querySelectorAll('.st-facts small')].some(s => s.textContent.startsWith('Online in ')"
                + " && /^\\d+ \\/ \\d+$/.test(s.nextElementSibling.textContent))").asBoolean(), "a realm's online count and the limit");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        browser.screenshot(SHOTS.resolve("staff-player-phone.png"));
        browser.navigate(site + "/staff/characters");
        browser.waitFor("document.querySelectorAll('.st-clist.st-row:not([aria-hidden])').length === 100");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        browser.screenshot(SHOTS.resolve("staff-characters-phone.png"));
        browser.navigate(site + "/staff/c/radium/Wren");
        browser.waitFor("document.querySelector('.st-who h1')?.textContent === 'Wren' && document.querySelector('.stats-panel') != null");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        browser.screenshot(SHOTS.resolve("staff-character-phone.png"));

        assertFalse(browser.eval("document.querySelector('.st-rank') != null").asBoolean(), "no rank to set for a Moderator");
        assertFalse(browser.eval("[...document.querySelectorAll('.st-nav a')].some(a => a.textContent === 'IPs')").asBoolean(),
                "no IP bans below Super Moderator");
        logOut();
        logIn("Heron");
        f.ageSignIns("Heron", Users.STEP_UP_MS + 1);
        browser.viewport(1440, 900, false);
        browser.navigate(site + "/staff/p/Wren");
        browser.waitFor("document.querySelector('.st-rank select') != null");
        browser.eval("(() => { const s = document.querySelector('.st-rank select');"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '3');"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
        browser.waitFor("!document.querySelector('.st-rank button').disabled");
        browser.screenshot(SHOTS.resolve("staff-rank.png"));
        browser.eval("document.querySelector('.st-rank').requestSubmit()");
        browser.waitFor("document.querySelector('.st-rank .st-error')?.textContent === 'sign in again to do this'");
        f.ageSignIns("Heron", -(Users.STEP_UP_MS + 1));
        browser.eval("document.querySelector('.st-rank').requestSubmit()");
        WebFixture.eventually(() -> {
            try {
                return f.query("SELECT u.rank FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'Wren'")
                        .equals(java.util.List.of("3"));
            } catch (Exception e) {
                return false;
            }
        }, 10_000, "Wren a Moderator");
        browser.waitFor("document.querySelector('.st-rank select').value === '3' && document.querySelector('.st-rank button').disabled");
        browser.navigate(site + "/staff/c/radium/Wren");
        browser.waitFor("[...document.querySelectorAll('.st-facts small')].some(s => s.textContent === 'Last IP')");
        browser.navigate(site + "/staff/characters");
        browser.waitFor("document.querySelector('.st-clist.ips.st-row:not([aria-hidden]) .st-ip') != null");
        assertEquals("IP", browser.eval("document.querySelector('.st-clist.ips.st-thead').lastElementChild.textContent").asString());
        type(".st-find input", "10.6.6.6");
        browser.eval("document.querySelector('.st-find').requestSubmit()");
        browser.waitFor("location.search === '?realm=radium&q=10.6.6.6'"
                + " && document.querySelectorAll('.st-clist.st-row:not([aria-hidden])').length === 100");
        assertTrue(browser.eval("[...document.querySelectorAll('.st-clist.st-row:not([aria-hidden]) .st-ip')].every(e => e.textContent === '10.6.6.6')")
                .asBoolean(), "an Admin finds the characters last on an address");
        assertEquals("Lister105", browser.eval("document.querySelector('.st-clist.st-row:not([aria-hidden]) a.st-link').textContent").asString(),
                "newest first");
        browser.navigate(site + "/staff/p/Wren");
        browser.waitFor("document.querySelector('.st-rank select') != null");

        browser.eval("[...document.querySelectorAll('.st-check')].find(l => l.textContent === 'Related').querySelector('input').click()");
        browser.waitFor("![...document.querySelectorAll('.st-sanction button')].some(b => b.textContent === 'Global mute')");
        sanction("60", "spam", "Ban");
        browser.waitFor("[...document.querySelectorAll('.st-sanction button')].some(b => b.textContent === 'Confirm')");
        String preview = browser.eval("document.querySelector('.st-done').textContent").asString();
        assertTrue(preview.contains("will be banned") || preview.contains("Wren was a webclient-only player."), preview);
        browser.screenshot(SHOTS.resolve("staff-related.png"));
        press("Confirm");
        browser.waitFor("![...document.querySelectorAll('.st-sanction button')].some(b => b.textContent === 'Confirm')"
                + " && document.querySelector('.st-done') != null");
        String related = browser.eval("document.querySelector('.st-done').textContent").asString();
        assertTrue(related.contains("have been banned") || related.contains("Wren was a webclient-only player."), related);

        browser.eval("[...document.querySelectorAll('.st-nav a')].find(a => a.textContent === 'IPs').click()");
        browser.waitFor("location.pathname === '/staff/ips' && document.querySelectorAll('.st-card .card-title').length === 2");
        type("input[aria-label=\"IP or account\"]", "10.7.7.7");
        ipLength("custom");
        browser.waitFor("document.querySelector('.st-ipform input[aria-label=\"Minutes\"]') != null");
        assertOneLineOfControls("with a custom length's minutes");
        ipLength("60");
        browser.waitFor("[...document.querySelectorAll('.st-ipform button')].find(b => b.textContent === 'Ban IP')?.disabled === false");
        browser.eval("[...document.querySelectorAll('.st-ipform button')].find(b => b.textContent === 'Ban IP').click()");
        browser.waitFor("[...document.querySelectorAll('.st-ips.st-row')].some(r => r.textContent.includes('10.7.7.7'))");
        assertEquals("IP 10.7.7.7 has been banned for 60 minutes.", browser.eval("document.querySelector('.st-ip-status .st-done').textContent").asString());
        assertEquals(java.util.List.of("10.7.7.7"), f.query("SELECT host FROM ip_sanctions WHERE kind = 'ban'"));
        assertOneLineOfControls("after a ban");
        assertTrue(browser.eval("document.querySelector('.st-ip-status').getBoundingClientRect().top"
                + " >= document.querySelector('.st-ipform-row').getBoundingClientRect().bottom").asBoolean(), "the message on a line below the controls");
        browser.screenshot(SHOTS.resolve("staff-ips.png"));
        browser.viewport(390, 844, true);
        browser.waitFor("document.querySelector('.st-ip-acts').getBoundingClientRect().width > 300");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        assertTrue(browser.eval("(() => { const h = [...document.querySelectorAll('.st-ipform-row > .field, .st-ip-acts > .btn')]"
                + ".map(e => e.getBoundingClientRect().height); return h.every(x => Math.abs(x - h[0]) < 0.5); })()").asBoolean(),
                "a phone's wrapped controls, one height");
        browser.screenshot(SHOTS.resolve("staff-ips-phone.png"));
        browser.viewport(1440, 900, false);
        browser.eval("[...document.querySelectorAll('.st-ips.st-row')].find(r => r.textContent.includes('10.7.7.7')).querySelector('button').click()");
        browser.waitFor("![...document.querySelectorAll('.st-ips.st-row')].some(r => r.textContent.includes('10.7.7.7'))");
        assertEquals(java.util.List.of(), f.query("SELECT host FROM ip_sanctions"), "an Admin's lift");
    }

    /**
     * The lists, as a Moderator: 105 characters made after Wren, and two logins; each list from the staff links, newest
     * first with nothing typed; the characters' first page and then the rest by More; a former name's start and a name's
     * narrowing them, an address not; a row's account opening its player in the list's realm; no address column and no
     * {@code data-} attribute but the pages' own.
     */
    private void lists() throws Exception {
        f.query("WITH u AS (INSERT INTO users (label, created_ms) SELECT 'Lister ' || g, 0 FROM generate_series(1, 105) g RETURNING id, label),"
                + " a AS (INSERT INTO accounts (username, username_hash, created_ws, creation_ip, user_id) SELECT 'Lister' || substr(label, 8),"
                + " 800000000 + id, 1800000000 + substr(label, 8)::int, '0.0.0.0', id FROM u RETURNING id, created_ws)"
                + " INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour, top_colour,"
                + " trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel, camera_auto,"
                + " one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item,"
                + " eq_amount, eq_noted, inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills,"
                + " pk_deaths, npc_kills, combat_style, fatigue, x, y) SELECT a.id, r.id, 0, '10.6.6.6', 2, 8, 14, 0,"
                + " 1, 2, true, 0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}',"
                + " '{}', '{}', '{1,1,1,10,1,1,1}', '{1,1,1,10,1,1,1}', '{0,0,0,0,0,0,0}', 0, 0, 0, 0, 0, 0, 120, 648 FROM a, realms r"
                + " WHERE r.name = 'radium' RETURNING id");
        // Wren's and Kestrel's logins are their sign-ins' own; given the names and times the page is checked by.
        f.query("UPDATE user_logins l SET username = lower(a.username), display_name = a.username || ' D', linked_ms = v.at"
                + " FROM (VALUES ('Wren', 1000), ('Kestrel', 500)) v(name, at) JOIN accounts a ON a.username = v.name"
                + " WHERE l.user_id = a.user_id RETURNING l.id");
        f.query("INSERT INTO user_logins (user_id, provider, subject, username, display_name, linked_ms) SELECT a.user_id, 'discord',"
                + " 'subject-' || a.username, lower(a.username), a.username || ' D', 2000 FROM accounts a WHERE a.username = 'Lister7'"
                + " RETURNING id");
        int all = Integer.parseInt(f.query("SELECT count(*) FROM characters ch JOIN realms r ON r.id = ch.realm WHERE r.name = 'radium'").getFirst());
        String rows = "document.querySelectorAll('.st-clist.st-row:not([aria-hidden])')";

        browser.eval("[...document.querySelectorAll('.st-nav a')].find(a => a.textContent === 'Characters').click()");
        browser.waitFor("location.pathname === '/staff/characters' && " + rows + ".length === 100");
        assertEquals("Lister105", browser.eval(rows + "[0].querySelector('a.st-link').textContent").asString(), "the newest first");
        assertEquals("Lister104", browser.eval(rows + "[1].querySelector('a.st-link').textContent").asString());
        assertTrue(browser.eval("[...document.querySelectorAll('.st-nav a')].find(a => a.textContent === 'Characters')"
                + ".getAttribute('aria-current') === 'page'").asBoolean());
        assertFalse(browser.eval("document.querySelector('.st-clist.ips') != null").asBoolean(), "no address column below Admin");
        assertFalse(browser.eval("document.querySelector('.st-page').innerText.includes('10.6.6.6')").asBoolean(), "no address");
        browser.screenshot(SHOTS.resolve("staff-characters.png"));
        browser.eval("document.querySelector('.st-foot button').click()");
        browser.waitFor(rows + ".length === " + all + " && document.querySelector('.st-foot') == null");
        assertTrue(browser.eval("[..." + rows + "].some(r => r.querySelector('a.st-link').textContent === 'Wren')").asBoolean(),
                "every character, Wren among them");
        assertEquals("[]", browser.eval("JSON.stringify([...document.querySelectorAll('*')].flatMap(e => [...e.attributes])"
                + ".map(a => a.name).filter(n => n.startsWith('data-') && n !== 'data-staff' && n !== 'data-world' && n !== 'data-sort'"
                + " && n !== 'data-slot'))").asString(), "no row's id in the page");

        f.query("INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason)"
                + " SELECT id, 0, 'Oldlister', 1, 1000, 'Kestrel', '' FROM accounts WHERE username = 'Lister3' RETURNING account_id");
        type(".st-find input", "oldl");
        browser.eval("document.querySelector('.st-find').requestSubmit()");
        browser.waitFor("location.search === '?realm=radium&q=oldl' && " + rows + ".length === 1");
        assertEquals("Lister3 was Oldlister", browser.eval(rows + "[0].firstElementChild.textContent").asString(), "by a former name");
        type(".st-find input", "10.6.6.6");
        browser.eval("document.querySelector('.st-find').requestSubmit()");
        browser.waitFor("location.search === '?realm=radium&q=10.6.6.6' && document.querySelector('.st-card .st-empty') != null");
        assertEquals(0, browser.eval(rows + ".length").asInt(), "no match by address below Admin");
        type(".st-find input", "lister10");
        browser.eval("document.querySelector('.st-find').requestSubmit()");
        browser.waitFor("location.search === '?realm=radium&q=lister10' && " + rows + ".length === 7");
        assertEquals("Lister105,Lister104,Lister103,Lister102,Lister101,Lister100,Lister10", browser.eval("[..." + rows
                + "].map(r => r.querySelector('a.st-link').textContent).join(',')").asString());
        browser.eval(rows + "[6].querySelector('a.st-link').click()");
        browser.waitFor("location.pathname === '/staff/c/radium/Lister10' && document.querySelector('.st-who h1')?.textContent === 'Lister10'");

        String logins = "document.querySelectorAll('.st-llist.st-row:not([aria-hidden])')";
        browser.eval("[...document.querySelectorAll('.st-nav a')].find(a => a.textContent === 'Users').click()");
        browser.waitFor("location.pathname === '/staff/logins' && " + logins + ".length === 3");
        assertEquals("Lister7 D lister7,Wren D wren,Kestrel D kestrel", browser.eval("[..." + logins + "].map(r => r.children[1].textContent).join(',')").asString(),
                "the newest linked first, the login after its user");
        assertEquals("/staff/u/" + f.query("SELECT u.handle FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'Wren'").getFirst(),
                browser.eval(logins + "[1].querySelector('a.st-link').getAttribute('href')").asString(), "its user by handle");
        assertFalse(browser.eval("document.querySelector('.st-page').innerText.includes('subject-')").asBoolean(), "no subject");
        browser.screenshot(SHOTS.resolve("staff-logins.png"));
    }

    /**
     * Wren's character page, as a Moderator, from the characters' list: who it is, its stored panels by tab, its save's
     * quests and cache, its logs by tab, no address, the lookup's staff row naming the account, and no row's id in the
     * page or its address. The page's map, a chunk of its own, is in the page and following Wren's ghost before the page is
     * read for ids: the map's own attributes ({@code data-control}, {@code data-region}, {@code data-layout}, {@code
     * data-follow}, the inspector's {@code data-kind}) are allowed.
     */
    private void character() throws Exception {
        browser.waitFor("location.pathname === '/staff/c/radium/Wren' && document.querySelector('.st-who h1')?.textContent === 'Wren'"
                + " && document.querySelector('.stats-panel') != null");
        assertTrue(browser.eval("[...document.querySelectorAll('.st-nav a')].find(a => a.textContent === 'Characters')"
                + ".getAttribute('aria-current') === 'page'").asBoolean());
        String facts = browser.eval("[...document.querySelectorAll('.st-facts small')].map(s => s.textContent).join(',')").asString();
        assertTrue(facts.contains("Saved tile") && facts.contains("Fatigue") && !facts.contains("IP"), facts);
        assertEquals("Stats,Inventory,Equipment,Bank", browser.eval("[...document.querySelectorAll('.cd-tab')].map(b => b.textContent).join(',')")
                .asString());
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(b => b.textContent === 'Bank').click()");
        browser.waitFor("document.querySelector('.cd-pane.insp-bank.on') != null");
        browser.waitFor("document.querySelectorAll('.st-quests.st-row').length > 40");
        assertTrue(browser.eval("[...document.querySelectorAll('.st-quests.st-row')].some(r => r.textContent.startsWith(\"Cook's assistant\"))")
                .asBoolean(), "the quests by name");
        assertEquals("Game log,Hand-overs,Staff,Sessions", browser.eval("[...[...document.querySelectorAll('.st-tabs')].at(-1).children]"
                + ".map(b => b.textContent).join(',')").asString());
        browser.eval("[...document.querySelectorAll('.st-tabs button')].find(b => b.textContent === 'Sessions').click()");
        browser.waitFor("document.querySelector('.st-sess.st-thead') != null");
        assertEquals(java.util.List.of("character_page"), f.query("SELECT s.detail ->> 'op' FROM staff_actions s JOIN accounts a ON a.id = s.account_id"
                + " WHERE s.action = 'staff_read' AND a.username = 'Wren' AND s.detail ->> 'op' = 'character_page' LIMIT 1"),
                "the lookup's staff row");
        browser.waitFor("document.querySelector('.st-map .world-app')?.dataset.follow === 'ghost'");
        assertEquals("[]", browser.eval("JSON.stringify([...document.querySelectorAll('*')].flatMap(e => [...e.attributes])"
                + ".map(a => a.name).filter(n => n.startsWith('data-') && !['data-staff', 'data-world', 'data-tip', 'data-sort', 'data-slot',"
                + " 'data-control', 'data-region', 'data-layout', 'data-follow', 'data-kind'].includes(n)))").asString(), "no row's id in the page");
        browser.screenshot(SHOTS.resolve("staff-character.png"));
    }

    /**
     * The audit's action menu, a Moderator's: opened over the page with nothing under it moved; Views and sign-ins
     * checked, the Moderator's own views and sign-ins, each by its label, its issuer and its plain line; Viewed checked,
     * the rows that action's alone; Website session checked too, the rows of either, kept by a reload; Escape and a click
     * outside close it.
     */
    private void actionFilter() throws Exception {
        String menu = "document.querySelector('.st-actions-menu')";
        String item = "[...document.querySelectorAll('.st-actions-menu [role=menuitemcheckbox]')].find(e => e.textContent === '%s')";
        String rows = "[...document.querySelectorAll('.st-act.st-row:not([aria-hidden]) .st-action')].map(e => e.textContent)";
        String lines = "[...document.querySelectorAll('.st-act.st-row:not([aria-hidden]) .st-act-detail')].map(e => e.querySelector('summary')"
                + "?.textContent ?? e.textContent)";
        assertEquals("Action", browser.eval("document.querySelector('.st-actions-btn').textContent").asString());
        String before = browser.eval("JSON.stringify([document.querySelector('.st-filters').getBoundingClientRect(),"
                + " document.querySelector('.st-card .st-empty').getBoundingClientRect(), document.documentElement.clientWidth, scrollY])").asString();
        clickOn("document.querySelector('.st-actions-btn')");
        browser.waitFor(menu + " != null && " + String.format(item, "Views and sign-ins") + " != null");
        assertEquals(before, browser.eval("JSON.stringify([document.querySelector('.st-filters').getBoundingClientRect(),"
                + " document.querySelector('.st-card .st-empty').getBoundingClientRect(), document.documentElement.clientWidth, scrollY])").asString(),
                "nothing moves as the menu opens");
        clickOn(String.format(item, "Views and sign-ins"));
        browser.waitFor("location.search === '?routine=1' && document.querySelector('.st-actions-btn').textContent === 'Every action'"
                + " && " + rows + ".includes('Viewed') && " + rows + ".includes('Website session')");
        String issuers = browser.eval("[...document.querySelectorAll('.st-act.st-row:not([aria-hidden]) > :nth-child(3)')].map(e => e.textContent)"
                + ".join(',')").asString();
        assertTrue(issuers.matches("Kestrel(,Kestrel)*"), "a Moderator's own rows: " + issuers);
        assertTrue(browser.eval(lines + ".includes('signed in') && " + lines + ".some(l => l.startsWith('viewed '))").asBoolean(),
                "plain lines: " + browser.eval(lines + ".join(' | ')").asString());
        browser.waitFor(menu + " != null && " + String.format(item, "Viewed") + " != null && " + String.format(item, "Website session") + " != null");
        clickOn(String.format(item, "Viewed"));
        browser.waitFor("location.search === '?action=staff_read&routine=1' && document.querySelector('.st-actions-btn').textContent === 'Viewed'"
                + " && document.querySelector('.st-act.st-row:not([aria-hidden])') != null && " + rows + ".every(a => a === 'Viewed')");
        assertTrue(browser.eval(menu + " != null").asBoolean(), "the menu stays open to check another");
        clickOn(String.format(item, "Website session"));
        String both = rows + ".every(a => a === 'Viewed' || a === 'Website session') && " + rows + ".includes('Viewed') && " + rows
                + ".includes('Website session')";
        browser.waitFor("location.search === '?action=staff_read&action=map_session&routine=1' && document.querySelector('.st-actions-btn')"
                + ".textContent === '2 actions' && " + both);
        browser.screenshot(SHOTS.resolve("staff-audit.png"));
        key("Escape");
        browser.waitFor(menu + " == null");
        browser.navigate(site + "/staff/audit?action=map_session&action=staff_read");
        browser.waitFor("document.querySelector('.st-act.st-row:not([aria-hidden])') != null && " + both);
        assertEquals("2 actions", browser.eval("document.querySelector('.st-actions-btn').textContent").asString(), "a reload keeps them");
        clickOn("document.querySelector('.st-actions-btn')");
        browser.waitFor(menu + " != null && " + String.format(item, "Viewed") + " != null");
        assertEquals("Viewed,Website session", browser.eval("[...document.querySelectorAll('.st-actions-menu [aria-checked=true]')]"
                + ".map(e => e.textContent).join(',')").asString());
        clickOn("document.querySelector('.st-act.st-row:not([aria-hidden]) .st-act-detail')");
        browser.waitFor(menu + " == null");
    }

    /**
     * The audit as it opens, the Moderator's real actions alone, their views and sign-ins left out: each by its label and
     * its plain line, the raw detail behind the line.
     */
    private void realActions() throws Exception {
        browser.navigate(site + "/staff/audit");
        String rows = "[...document.querySelectorAll('.st-act.st-row:not([aria-hidden]) .st-action')].map(e => e.textContent)";
        browser.waitFor(rows + ".includes('Mute') && " + rows + ".includes('Unban')");
        assertFalse(browser.eval(rows + ".some(a => a === 'Viewed' || a === 'Website session')").asBoolean(), browser.eval(rows + ".join(',')")
                .asString());
        String mute = "[...document.querySelectorAll('.st-act.st-row:not([aria-hidden])')].find(r => r.querySelector('.st-action').textContent"
                + " === 'Mute' && r.querySelector('summary')?.textContent === 'mute for 1 d: \"caps\"')";
        browser.waitFor(mute + " != null");
        browser.eval(mute + ".querySelector('summary').click()");
        browser.waitFor(mute + ".querySelector('details').open && " + mute + ".querySelector('details > .muted').textContent.includes('minutes 1440')");
        browser.screenshot(SHOTS.resolve("staff-audit-real.png"));
    }

    /** A click at the middle of the element {@code element} (an expression) names, as a mouse makes it. */
    private void clickOn(String element) throws Exception {
        browser.eval("(" + element + ").scrollIntoView({block: 'nearest'})");
        var at = browser.eval("(() => { const r = (" + element + ").getBoundingClientRect();"
                + " return {x: r.x + r.width / 2, y: r.y + r.height / 2}; })()");
        for (String type : java.util.List.of("mouseMoved", "mousePressed", "mouseReleased")) {
            browser.send("Input.dispatchMouseEvent", java.util.Map.of("type", type, "x", at.path("x").asDouble(), "y", at.path("y").asDouble(),
                    "button", type.equals("mouseMoved") ? "none" : "left", "clickCount", 1));
        }
    }

    private void key(String key) throws Exception {
        for (String type : java.util.List.of("keyDown", "keyUp")) {
            browser.send("Input.dispatchKeyEvent", java.util.Map.of("type", type, "key", key, "code", key));
        }
    }

    /** The IPs page's length {@code value} chosen. */
    private void ipLength(String value) throws Exception {
        browser.eval("(() => { const s = document.querySelector('.st-ipform select');"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '" + value + "');"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
    }

    /** The IPs form's fields and buttons, one height on one line, inside the card's padding. */
    private void assertOneLineOfControls(String when) throws Exception {
        String boxes = browser.eval("JSON.stringify([...document.querySelectorAll('.st-ipform-row > .field, .st-ip-acts > .btn')].map(e => {"
                + " const r = e.getBoundingClientRect(); return [r.top, r.height]; }))").asString();
        assertTrue(browser.eval("(() => { const b = " + boxes + "; return b.length >= 5 && b.every(([t, h]) => Math.abs(t - b[0][0]) < 0.5"
                + " && Math.abs(h - b[0][1]) < 0.5); })()").asBoolean(), "one height on one line " + when + ": " + boxes);
        assertTrue(browser.eval("(() => { const c = document.querySelector('.st-ipform').closest('.card').getBoundingClientRect();"
                + " const f = document.querySelector('.st-ipform-row > .field').getBoundingClientRect(); return f.left - c.left >= 12"
                + " && f.top - c.top >= 12; })()").asBoolean(), "the card's padding around them " + when);
    }

    /** The player page's ban or mute: {@code minutes} chosen, {@code reason} typed, the button labelled {@code act} pressed. */
    private void sanction(String minutes, String reason, String act) throws Exception {
        choose(minutes, reason);
        press(act);
    }

    /** The sanction's length {@code value} chosen and {@code reason} typed. */
    private void choose(String value, String reason) throws Exception {
        browser.eval("(() => { const s = document.querySelector('.st-sanction select');"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '" + value + "');"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
        type(".st-reason input", reason);
    }

    private void type(String input, String text) throws Exception {
        browser.eval("(() => { const i = document.querySelector('" + input + "');"
                + " Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, '" + text + "');"
                + " i.dispatchEvent(new Event('input', {bubbles: true})); })()");
    }

    /** The sanction's button labelled {@code label} pressed once it may be. */
    private void press(String label) throws Exception {
        browser.waitFor("[...document.querySelectorAll('.st-sanction button')].find(b => b.textContent === '" + label + "')?.disabled === false");
        browser.eval("[...document.querySelectorAll('.st-sanction button')].find(b => b.textContent === '" + label + "').click()");
    }

    private void waitForQuery(String sql, String what) throws Exception {
        WebFixture.eventually(() -> {
            try {
                return !f.query(sql).isEmpty();
            } catch (Exception e) {
                return false;
            }
        }, 10_000, what);
    }

    private void logIn(String name) throws Exception {
        f.signIn(browser, site, name, "/news");
    }

    private void logOut() throws Exception {
        assertEquals(200, browser.eval("fetch('/api/auth/logout', {method: 'POST', headers: {'Content-Type':"
                + " 'application/json'}, body: '{}'}).then(r => r.status)").asInt());
    }

    /**
     * An online character's page, a Moderator's: its world's map in the page, following it (Near, a player of the world fed
     * by {@code e2e/fakes.py}), no Recenter while it does; once the follow ends, Recenter in the map's corner, which follows
     * the character again and goes; on a phone, Recenter and Pop out apart. Beside the panels, the map stays as it is
     * through the panels' tabs and an edit of the character. A logout leaves the follow on the character's ghost and a
     * login follows the character again, the map never made again; an offline character's page opens the map on its
     * ghost. "Teleport player" on the map's tile menu is the Tile fact's edit, for those who may move characters.
     */
    @Tag("browser")
    static class EmbeddedMap {

        private static final String MAP = "document.querySelector('.st-map .world-app')";
        /** What the map follows: {@code live} the character, {@code ghost} its ghost, {@code none} neither. */
        private static final String FOLLOW = MAP + "?.dataset.follow";
        private static final String LIVE = FOLLOW + " === 'live'";
        private static final String RECENTER = "document.querySelector('.st-map .embed-ctl button')";
        private static final String POP = "document.querySelector('.st-map .cd-open').getAttribute('href')";
        /** Marks the map's element, so that {@link #SAME_MAP} tells whether the page made it again. */
        private static final String MARK = "(window.theMap = " + MAP + ") != null";
        private static final String SAME_MAP = MAP + " === window.theMap";

        @TempDir
        Path dir;

        private WebFixture f;
        private Chromium browser;
        private Process feed;
        private int feedPort;

        @AfterEach
        void down() {
            if (browser != null) {
                browser.close();
            }
            if (f != null) {
                f.close();
            }
            if (feed != null) {
                feed.destroy();
            }
        }

        @Test
        void recenterFollowsTheCharacterAgain() throws Exception {
            String site = nearOnKimchi(true);
            browser.navigate(site + "/staff/c/kimchi/Near");
            browser.waitFor(LIVE);
            assertFalse(browser.eval(RECENTER + " != null").asBoolean(), "no Recenter while the map follows the character");
            assertTrue(browser.eval(POP + ".includes('player=Near')").asBoolean(), browser.eval(POP).asString());
            endFollow();
            browser.screenshot(SHOTS.resolve("staff-map-recenter.png"));
            browser.eval(RECENTER + ".click()");
            browser.waitFor(LIVE + " && " + RECENTER + " == null");

            browser.viewport(390, 844, true);
            browser.navigate(site + "/staff/c/kimchi/Near");
            browser.waitFor(LIVE);
            endFollow();
            browser.eval(MAP + ".scrollIntoView({block: 'center'})");
            String apart = "(() => { const r = " + RECENTER + ".getBoundingClientRect();"
                    + " const p = document.querySelector('.st-map .cd-open').getBoundingClientRect();"
                    + " return r.right <= p.left || p.right <= r.left || r.bottom <= p.top || p.bottom <= r.top; })()";
            assertTrue(browser.eval(apart).asBoolean(), "Recenter and Pop out apart on a phone");
            browser.screenshot(SHOTS.resolve("staff-map-recenter-phone.png"));
        }

        /**
         * Near logging out while the map follows it: the follow kept, on its ghost (Escape lets it go and Recenter, there
         * only for the ghost, follows it again); Near logging in again: followed live, under its index. The frame never
         * made again.
         */
        @Test
        void aLogoutAndALoginSwitchInPlace() throws Exception {
            String site = nearOnKimchi(true);
            browser.navigate(site + "/staff/c/kimchi/Near");
            browser.waitFor(LIVE);
            browser.eval(MARK);

            away(true);
            browser.waitFor(FOLLOW + " === 'ghost'");
            assertFalse(browser.eval(RECENTER + " != null").asBoolean(), "no Recenter while the map follows the ghost");
            endFollow();
            browser.screenshot(SHOTS.resolve("staff-map-ghost-recenter.png"));
            browser.eval(RECENTER + ".click()");
            browser.waitFor(FOLLOW + " === 'ghost' && " + RECENTER + " == null");

            away(false);
            browser.waitFor(LIVE + " && " + RECENTER + " == null");
            assertTrue(browser.eval(SAME_MAP).asBoolean(), "the map never made again");
        }

        /**
         * An offline character's page: the map of the realm's world, its address naming the character offline at its
         * saved tile, following its ghost; Escape lets the ghost go and Recenter follows it again. Near logging in on that
         * world: followed live, the map never made again.
         */
        @Test
        void anOfflineCharacterIsAGhostOnItsWorldsMap() throws Exception {
            String site = nearOnKimchi(false);
            away(true);
            browser.navigate(site + "/staff/c/kimchi/Near");
            browser.waitFor(FOLLOW + " === 'ghost'");
            String pop = browser.eval(POP).asString();
            String[] tile = f.query("SELECT ch.x, ch.y FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Near'")
                    .getFirst().split(" ");
            assertTrue(pop.contains("world=2&") && pop.contains("player=Near") && pop.contains("x=" + tile[0] + "&")
                    && pop.contains("z=" + tile[1] + "&") && pop.contains("offline=1"), pop);
            browser.eval(MARK);
            assertFalse(browser.eval(RECENTER + " != null").asBoolean(), "no Recenter while the map follows the ghost");
            endFollow();
            browser.eval(RECENTER + ".click()");
            browser.waitFor(FOLLOW + " === 'ghost' && " + RECENTER + " == null");
            browser.screenshot(SHOTS.resolve("staff-map-ghost.png"));

            away(false);
            browser.waitFor(LIVE + " && " + RECENTER + " == null");
            assertTrue(browser.eval(SAME_MAP).asBoolean(), "the map never made again");
        }

        /**
         * An offline character's page opened fresh: its ghost has the look its save shows, its stored colours and what its
         * inventory wields on a realm without the equipment tab, handed to the 3D view from the map's address. Teleported
         * from the map's tile menu: the ghost on the new tile once saved, in the same map. Near logging in: the ghost gone
         * for the player.
         */
        @Test
        void anOfflineCharactersGhostWearsItsLook() throws Exception {
            int port = feed("1", "radium");
            f = WebFixture.gameData(dir, "map.worlds = 1=127.0.0.1:" + port);
            f.operator.accounts().create("Near", WebFixture.PASSWORD, "10.4.4.4");
            try (java.sql.Connection c = f.operator.deployment().db().connection()) {
                int radium = (int) HomeDemoHost.one(c, "SELECT id FROM realms WHERE name = 'radium'");
                try (java.sql.Statement s = c.createStatement()) {
                    s.execute("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at, link) VALUES (1, " + radium
                            + ", '1', 1, true, now() + interval '1 hour', now(), 'radium-1') ON CONFLICT (number) DO UPDATE"
                            + " SET up = true, instance = 1, heartbeat = excluded.heartbeat, link = excluded.link");
                }
                HomeDemoHost.character(c, "Near", "radium", radium, 18, 30, new java.util.Random(3), 1, false,
                        System.currentTimeMillis(), null, 0);
                // A large iron helmet wielded (appearance 14) and an iron short sword carried; colours and a head of its own.
                try (java.sql.Statement s = c.createStatement()) {
                    s.execute("UPDATE characters ch SET inv_item = '{6,1}', inv_amount = '{1,1}', inv_noted = '{f,f}', inv_worn = '{t,f}',"
                            + " hair_colour = 5, top_colour = 3, trouser_colour = 9, skin_colour = 2, head_sprite = 4, body_sprite = 2"
                            + " FROM accounts a WHERE a.id = ch.account_id AND a.username = 'Near'");
                }
                c.commit();
            }
            f.start();
            String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
            browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
            f.signIn(browser, site, "Kestrel", "/news");
            away(true);

            browser.navigate(site + "/staff/c/radium/Near");
            browser.waitFor(FOLLOW + " === 'ghost'");
            String look = "14,2,3,0,0,0,0,0,0,0,0,0|5,3,9,2";
            assertEquals(look, browser.eval("new URLSearchParams(" + POP + ".split('?')[1]).get('look')").asString(),
                    "the map's address");
            String ghosts = "JSON.stringify(window.__mapGhosts?.() ?? null)";
            browser.waitFor(ghosts + ".includes('\"appearance\":\"" + look + "\"')");
            String[] tile = f.query("SELECT ch.x, ch.y FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Near'")
                    .getFirst().split(" ");
            assertEquals("[{\"name\":\"Near\",\"x\":" + tile[0] + ",\"z\":" + tile[1] + ",\"floor\":" + Integer.parseInt(tile[1]) / 944
                    + ",\"appearance\":\"" + look + "\"}]", browser.eval(ghosts).asString(), "the ghost handed to the 3D view");
            browser.screenshot(SHOTS.resolve("staff-map-ghost-look.png"));

            // Teleported while offline: saved to the stored character, and the ghost drawn on its new tile, the map kept.
            browser.eval(MARK);
            browser.eval("window.__mapTileMenu({x: 130, z: 1584, floor: 1}).find(e => e.verb === 'Teleport player').run()");
            browser.waitFor("[...document.querySelectorAll('.st-editbar button')].some(b => b.textContent === 'Save')");
            browser.eval("[...document.querySelectorAll('.st-editbar button')].find(b => b.textContent === 'Save').click()");
            browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
            assertEquals(java.util.List.of("130 1584"),
                    f.query("SELECT ch.x, ch.y FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Near'"));
            browser.waitFor(ghosts + " === '[{\"name\":\"Near\",\"x\":130,\"z\":1584,\"floor\":1,\"appearance\":\"" + look + "\"}]'");
            assertTrue(browser.eval(SAME_MAP).asBoolean(), "the map never made again");

            away(false);
            browser.waitFor(LIVE + " && " + ghosts + " === '[]'");
        }

        /**
         * The map beside the panels, both one height whichever tab is open, nothing below them moving; an edit made while
         * the map follows the character, which reads the page again with the character saved elsewhere, leaves the map as
         * it was, never made again. The world holding the character is this test's: the edit is posted to it
         * and made by the test, as the world makes it.
         */
        @Test
        void tabsAndEditsLeaveTheMapAlone() throws Exception {
            String site = nearOnRadium();
            browser.navigate(site + "/staff/c/radium/Near");
            browser.waitFor(LIVE + " && document.querySelector('.stats-panel') != null");
            String rects = "[" + MAP + ", document.querySelector('.st-panels'), document.querySelector('.st-cgrid').nextElementSibling]"
                    + ".map(e => { const r = e.getBoundingClientRect(); return [r.left, r.top + scrollY, r.width, r.height].join(','); }).join(' ')";
            String first = browser.eval(rects).asString();
            assertEquals(browser.eval("document.querySelector('.st-map').getBoundingClientRect().height").asDouble(),
                    browser.eval("document.querySelector('.st-panels').getBoundingClientRect().height").asDouble(), 0.5,
                    "the map as tall as the panels: " + first);
            for (String tab : java.util.List.of("Inventory", "Equipment", "Bank", "Stats")) {
                browser.eval("[...document.querySelectorAll('.cd-tab')].find(b => b.textContent === '" + tab + "').click()");
                browser.waitFor("document.querySelector('.cd-pane.on')?.getAttribute('aria-label') === '" + tab + "'");
                assertEquals(first, browser.eval(rects).asString(), tab + " open: the map, the panels and what is below them in place");
            }
            browser.screenshot(SHOTS.resolve("staff-map-panels.png"));

            browser.eval(MARK);
            String reads = "performance.getEntriesByType('resource').filter(e => e.name.endsWith('/api/staff/characters/radium/Near')).length";
            int read = browser.eval(reads).asInt();
            browser.eval("[...document.querySelectorAll('.st-who button')].find(b => b.textContent === 'Edit').click()");
            // The fatigue's percent clicked where the facts show it: a field over it, the percent selected, 50 typed over it.
            browser.waitFor("document.querySelector('.st-facts .st-inplace-num.on[aria-label^=Fatigue]') != null");
            browser.eval("document.querySelector('.st-facts .st-inplace-num.on[aria-label^=Fatigue]').click()");
            browser.waitFor("document.activeElement?.matches('.st-facts .st-inplace-field') === true");
            browser.send("Input.insertText", java.util.Map.of("text", "50"));
            for (String type : java.util.List.of("keyDown", "keyUp")) {
                browser.send("Input.dispatchKeyEvent", java.util.Map.of("type", type, "key", "Enter", "code", "Enter",
                        "windowsVirtualKeyCode", 13));
            }
            browser.waitFor("[...document.querySelectorAll('.st-editbar button')].some(b => b.textContent === 'Save')");
            browser.eval("[...document.querySelectorAll('.st-editbar button')].find(b => b.textContent === 'Save').click()");
            WebFixture.eventually(() -> {
                try {
                    return !f.query("SELECT 1 FROM staff_edits WHERE status = 'pending' AND world = 1").isEmpty();
                } catch (Exception e) {
                    return false;
                }
            }, 10_000, "the edit posted to world 1");
            f.query("UPDATE characters ch SET x = ch.x + 3, fatigue = 75000 FROM accounts a WHERE a.id = ch.account_id AND a.username = 'Near'"
                    + " RETURNING ch.id");
            f.query("UPDATE staff_edits SET status = 'applied', result = 'fatigue set to 50%', updated_at = now() RETURNING request_id");
            browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied' && " + reads + " > " + read);
            // A second for the page read again to be drawn.
            browser.eval("new Promise(r => setTimeout(r, 1000))");
            assertTrue(browser.eval(SAME_MAP + " && " + LIVE).asBoolean(), "the map as it was, following the character");
        }

        /**
         * "Teleport player" on a ground tile's menu in the map, for a Moderator, who may move characters: the Tile fact's
         * edit, staged with editing turned on, saved and posted to the character's world like a tile typed there. For
         * a Player Moderator, who may not, the menu offers none. The stand-in bake has no 3D view to right-click in: the
         * menu is the one the view would show ({@code window.__mapTileMenu}).
         */
        @Test
        void teleportPlayerIsTheTileEdit() throws Exception {
            String site = nearOnRadium();
            browser.navigate(site + "/staff/c/radium/Near");
            String verbs = "(window.__mapTileMenu?.({x: 130, z: 1584, floor: 1}) ?? []).map(e => e.verb).join()";
            browser.waitFor(LIVE + " && document.querySelector('.st-facts') != null && " + verbs + " !== ''");
            assertEquals("Teleport player", browser.eval(verbs).asString());
            String bar = "document.querySelector('.st-editbar')";
            assertFalse(browser.eval(bar + " != null").asBoolean(), "nothing staged before it is chosen");
            browser.eval("window.__mapTileMenu({x: 130, z: 1584, floor: 1}).find(e => e.verb === 'Teleport player').run()");
            browser.waitFor("[...document.querySelectorAll('.st-editbar button')].some(b => b.textContent === 'Save')");
            String staged = browser.eval(bar + ".textContent").asString();
            assertTrue(staged.contains("Tile") && staged.contains("130, 640 · floor 1"), staged);
            assertEquals("true", browser.eval("[...document.querySelectorAll('.st-who button')].find(b => b.textContent === 'Edit')"
                    + ".getAttribute('aria-pressed')").asString(), "editing turned on");
            browser.screenshot(SHOTS.resolve("staff-map-teleport.png"));
            browser.eval("[...document.querySelectorAll('.st-editbar button')].find(b => b.textContent === 'Save').click()");
            WebFixture.eventually(() -> {
                try {
                    return !f.query("SELECT 1 FROM staff_edits WHERE status = 'pending' AND world = 1").isEmpty();
                } catch (Exception e) {
                    return false;
                }
            }, 10_000, "the edit posted to world 1");
            assertEquals(java.util.List.of("location 130 1584 Kestrel"),
                    f.query("SELECT op->'edits'->0->>'kind', op->'edits'->0->>'x', op->'edits'->0->>'y', issuer_name FROM staff_edits"),
                    "the Tile fact's edit, Kestrel's, the draft's one edit");

            browser.close();
            browser = Chromium.launch(Files.createDirectories(dir.resolve("profile-pmod")));
            f.signIn(browser, site, "Sable", "/news");
            browser.navigate(site + "/staff/c/radium/Near");
            browser.waitFor(LIVE + " && document.querySelector('.st-facts') != null");
            // A second for a menu the map would be given to reach it.
            browser.eval("new Promise(r => setTimeout(r, 1000))");
            assertEquals("", browser.eval(verbs).asString(), "no Teleport player for a Player Moderator");
            assertFalse(browser.eval(bar + " != null").asBoolean(), "nothing staged for a Player Moderator");
        }

        /**
         * Kestrel signed in on a site of one realm with Near online on radium's world 1, fed by {@code e2e/fakes.py} and
         * taking staff edits (the test makes them, as the world would), and Sable a Player Moderator: the site's address.
         */
        private String nearOnRadium() throws Exception {
            int port = feed("1", "radium");
            f = WebFixture.gameData(dir, "map.worlds = 1=127.0.0.1:" + port);
            f.operator.accounts().create("Near", WebFixture.PASSWORD, "10.4.4.4");
            f.operator.accounts().create("Sable", WebFixture.PASSWORD, "10.4.4.5");
            f.operator.accounts().setGroup("Sable", "Player Moderator", false);
            try (java.sql.Connection c = f.operator.deployment().db().connection()) {
                int radium = (int) HomeDemoHost.one(c, "SELECT id FROM realms WHERE name = 'radium'");
                try (java.sql.Statement s = c.createStatement()) {
                    s.execute("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at, link, staff_edits) VALUES (1, "
                            + radium + ", '1', 1, true, now() + interval '1 hour', now(), 'radium-1', 1) ON CONFLICT (number) DO UPDATE"
                            + " SET up = true, instance = 1, heartbeat = excluded.heartbeat, link = excluded.link, staff_edits = 1");
                }
                HomeDemoHost.character(c, "Near", "radium", radium, 18, 30, new java.util.Random(3), 1, true,
                        System.currentTimeMillis(), null, 0);
                try (java.sql.Statement s = c.createStatement()) {
                    s.execute("UPDATE game_sessions SET epoch = 1 WHERE account_id = (SELECT id FROM accounts WHERE username = 'Near')");
                }
                c.commit();
            }
            f.start();
            String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
            browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
            f.signIn(browser, site, "Kestrel", "/news");
            return site;
        }

        /**
         * Kestrel signed in on a site of two realms, Near a character of kimchi's world 2, fed by {@code e2e/fakes.py},
         * online there or not: the site's address.
         */
        private String nearOnKimchi(boolean online) throws Exception {
            int port = feed("2", "kimchi");
            java.util.SequencedMap<String, java.util.List<Integer>> realms = new java.util.LinkedHashMap<>();
            realms.put("radium", java.util.List.of(1));
            realms.put("kimchi", java.util.List.of(2));
            f = new WebFixture(dir, realms, "map.realm.kimchi.worlds = 2=127.0.0.1:" + port);
            f.operator.accounts().create("Near", WebFixture.PASSWORD, "10.4.4.4");
            try (java.sql.Connection c = f.operator.deployment().db().connection()) {
                int kimchi = (int) HomeDemoHost.one(c, "SELECT id FROM realms WHERE name = 'kimchi'");
                try (java.sql.Statement s = c.createStatement()) {
                    s.execute("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at, link) VALUES (2, " + kimchi
                            + ", '2', 1, true, now() + interval '1 hour', now(), 'kimchi-2') ON CONFLICT (number) DO UPDATE"
                            + " SET up = true, instance = 1, heartbeat = excluded.heartbeat, link = excluded.link");
                }
                HomeDemoHost.character(c, "Near", "kimchi", kimchi, 18, 30, new java.util.Random(3), 2, online,
                        System.currentTimeMillis(), null, 0);
                c.commit();
            }
            f.start();
            String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
            browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
            f.signIn(browser, site, "Kestrel", "/news");
            return site;
        }

        /** Near (the feed's player 1) logged out of the feed's world, or in again. */
        private void away(boolean out) throws Exception {
            var c = (java.net.HttpURLConnection) java.net.URI.create("http://127.0.0.1:" + feedPort + "/fake/away/1").toURL().openConnection();
            c.setRequestMethod(out ? "POST" : "DELETE");
            assertEquals(204, c.getResponseCode());
            c.disconnect();
        }

        /** {@code e2e/fakes.py} feeding {@code world} of {@code realm}, up: its port. */
        private int feed(String world, String realm) throws Exception {
            int port;
            try (java.net.ServerSocket s = new java.net.ServerSocket(0)) {
                port = s.getLocalPort();
            }
            feedPort = port;
            feed = new ProcessBuilder("python3", "-I", Path.of("frontend/e2e/fakes.py").toAbsolutePath().toString(),
                    String.valueOf(port), world, realm, "640")
                    .redirectOutput(ProcessBuilder.Redirect.DISCARD)
                    .redirectError(ProcessBuilder.Redirect.DISCARD)
                    .start();
            int p = port;
            WebFixture.eventually(() -> {
                try (java.net.Socket _ = new java.net.Socket("127.0.0.1", p)) {
                    return true;
                } catch (Exception e) {
                    return false;
                }
            }, 15_000, "the feed of world " + world + " up");
            return port;
        }

        /** The follow ended as Escape pressed in the map ends it, by the selection's going: Recenter shown. */
        private void endFollow() throws Exception {
            browser.eval(MAP + ".dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}))");
            browser.waitFor(FOLLOW + " === 'none' && " + RECENTER + " != null");
        }
    }
}
