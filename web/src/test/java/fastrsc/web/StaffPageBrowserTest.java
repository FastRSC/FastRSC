package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The staff pages in a headless Chromium against the website over a real database ({@link WebFixture}): signed out,
 * {@code /staff} goes to the login page; a player has no Staff link, and {@code /staff} sends them home. A Moderator has
 * the top bar's Staff link and the staff pages under the site's top bar with the worlds (the fixture's one world down),
 * finds a player by name and opens their page: the user, its accounts' characters, the activity and the sessions, no
 * address, no rank to set; the audit, their own rows alone, filtered by action; then mutes the player from its page, and
 * shadow mutes them for a custom length; a ban for good waits for its confirmation, then is refused for want of a fresh
 * sign-in; bans the player for an hour and lifts the ban. An Admin sets the player's rank from its page once signed in
 * again. Run by {@code :web:browserTest}, which needs a
 * Chromium ({@link Chromium}); each step's capture is in {@code web/build/browser/}.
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
        f = new WebFixture(dir);
        StaffEndpointsTest.character(f, "Wren");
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
        browser.waitFor("location.pathname === '/staff' && document.querySelector('.st-find input') != null");
        assertTrue(browser.eval("document.querySelector('a.hm-staff').classList.contains('on')").asBoolean());
        assertTrue(browser.eval("document.activeElement === document.querySelector('.st-find input')").asBoolean(), "the search has the focus");
        browser.send("Input.insertText", java.util.Map.of("text", "wre"));
        browser.eval("document.querySelector('.st-find').requestSubmit()");
        browser.waitFor("location.search === '?q=wre' && document.querySelector('.st-found.st-row a.st-link') != null");
        browser.waitFor("document.querySelector('.st-world[data-world=\"1\"].down') != null");
        browser.screenshot(SHOTS.resolve("staff-search.png"));
        browser.eval("document.querySelector('.st-found.st-row a.st-link').click()");
        browser.waitFor("location.pathname === '/staff/p/Wren' && document.querySelectorAll('.st-chars.st-row').length === 1");
        browser.waitFor("document.querySelector('.st-act.st-row:not([aria-hidden]), .st-card .st-empty') != null");
        String page = browser.eval("document.querySelector('.st-page').innerText").asString();
        assertTrue(page.contains("Wren") && page.contains("Accounts"), page);
        assertFalse(page.contains("0.0.0.0"), "no address for a Moderator: " + page);
        browser.screenshot(SHOTS.resolve("staff-player.png"));
        browser.eval("[...document.querySelectorAll('.st-tabs button')].find(b => b.textContent === 'Sessions').click()");
        browser.waitFor("document.querySelector('.st-sess.st-thead') != null");
        assertFalse(browser.eval("document.querySelector('.st-sess.ips') != null").asBoolean(), "no address column");

        browser.eval("[...document.querySelectorAll('.st-nav a')].find(a => a.textContent === 'Audit').click()");
        browser.waitFor("location.pathname === '/staff/audit' && document.querySelector('.st-act.st-row:not([aria-hidden])') != null");
        assertFalse(browser.eval("[...document.querySelectorAll('.st-filter .section-label')].some(l => l.textContent === 'By')")
                .asBoolean(), "no issuer to choose below Admin");
        String issuers = browser.eval("[...document.querySelectorAll('.st-act.st-row:not([aria-hidden]) > :nth-child(3)')].map(e => e.textContent)"
                + ".join(',')").asString();
        assertTrue(issuers.matches("Kestrel(,Kestrel)*"), "a Moderator's own rows: " + issuers);
        browser.eval("(() => { const i = [...document.querySelectorAll('.st-filter')].find(l => l.textContent.startsWith('Action'))"
                + ".querySelector('input'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, 'staff_read');"
                + " i.dispatchEvent(new Event('input', {bubbles: true})); document.querySelector('.st-filters').requestSubmit(); })()");
        browser.waitFor("location.search === '?action=staff_read' && document.querySelector('.st-act.st-row:not([aria-hidden])') != null"
                + " && [...document.querySelectorAll('.st-act.st-row .st-action')].every(e => e.textContent === 'staff_read')");
        browser.screenshot(SHOTS.resolve("staff-audit.png"));

        browser.navigate(site + "/staff/p/Wren");
        browser.waitFor("document.querySelector('.st-sanction select') != null");
        assertTrue(browser.eval("[...document.querySelectorAll('.st-sanction button')].every(b => b.disabled)").asBoolean(),
                "nothing given before a length is chosen");
        sanction("1440", "caps", "Mute");
        waitForQuery("SELECT k.v FROM accounts a JOIN users u ON u.id = a.user_id, unnest(u.cache_key, u.cache_value) k(k, v)"
                + " JOIN cache_keys n ON n.id = k.k WHERE n.name = 'mute_expires' AND a.username = 'Wren' AND k.v <> '0'", "Wren muted");
        browser.waitFor("[...document.querySelectorAll('.sanction b')].some(b => b.textContent === 'Muted')");
        choose("custom", "");
        browser.waitFor("document.querySelector('.st-minutes input') != null");
        type(".st-minutes input", "2880");
        browser.eval("document.querySelector('.st-check input').click()");
        press("Mute");
        waitForQuery("SELECT 1 FROM staff_actions WHERE action = 'mute' AND detail ->> 'minutes' = '2880' AND detail ->> 'shadow' = 'true'",
                "the custom length's staff row");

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
                .isEmpty(), "a password login's session bans for good only once signed in again");

        sanction("60", "", "Ban");
        waitForQuery("SELECT 1 FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'Wren' AND u.banned_until_ms > 0", "Wren banned");
        browser.waitFor("[...document.querySelectorAll('.sanction b')].some(b => b.textContent === 'Banned')");
        browser.waitFor("[...document.querySelectorAll('.st-act.st-row .st-action')].some(e => e.textContent === 'ban')");
        browser.screenshot(SHOTS.resolve("staff-sanctions.png"));
        browser.eval("[...document.querySelectorAll('.sanction')].find(s => s.querySelector('b').textContent === 'Banned')"
                + ".querySelector('button').click()");
        waitForQuery("SELECT 1 FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = 'Wren' AND u.banned_until_ms = 0", "the ban lifted");
        browser.waitFor("![...document.querySelectorAll('.sanction b')].some(b => b.textContent === 'Banned')");

        browser.viewport(390, 844, true);
        browser.navigate(site + "/staff/p/Wren");
        browser.waitFor("document.querySelectorAll('.st-chars.st-row').length === 1");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        browser.screenshot(SHOTS.resolve("staff-player-phone.png"));

        assertFalse(browser.eval("document.querySelector('.st-rank') != null").asBoolean(), "no rank to set for a Moderator");
        assertFalse(browser.eval("[...document.querySelectorAll('.st-nav a')].some(a => a.textContent === 'IPs')").asBoolean(),
                "no IP bans below Super Moderator");
        logOut();
        logIn("Heron");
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
        f.stepUp("Heron");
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
        browser.eval("(() => { const s = document.querySelector('.st-sanction select');"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '60');"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
        press("Ban IP");
        browser.waitFor("[...document.querySelectorAll('.st-ips.st-row')].some(r => r.textContent.includes('10.7.7.7'))");
        assertEquals("IP 10.7.7.7 has been banned for 60 minutes.", browser.eval("document.querySelector('.st-done').textContent").asString());
        assertEquals(java.util.List.of("10.7.7.7"), f.query("SELECT host FROM ip_sanctions WHERE kind = 'ban'"));
        browser.screenshot(SHOTS.resolve("staff-ips.png"));
        browser.eval("[...document.querySelectorAll('.st-ips.st-row')].find(r => r.textContent.includes('10.7.7.7')).querySelector('button').click()");
        browser.waitFor("![...document.querySelectorAll('.st-ips.st-row')].some(r => r.textContent.includes('10.7.7.7'))");
        assertEquals(java.util.List.of(), f.query("SELECT host FROM ip_sanctions"), "an Admin's lift");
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
        if (!browser.eval("location.href.startsWith('" + site + "')").asBoolean()) {
            browser.navigate(site + "/news");
        }
        assertEquals(200, browser.eval("fetch('/api/auth/login', {method: 'POST', headers: {'Content-Type': "
                + "'application/json'}, body: JSON.stringify({username: '" + name + "', password: '" + WebFixture.PASSWORD
                + "'})}).then(r => r.status)").asInt());
    }

    private void logOut() throws Exception {
        assertEquals(200, browser.eval("fetch('/api/auth/logout', {method: 'POST', headers: {'Content-Type':"
                + " 'application/json'}, body: '{}'}).then(r => r.status)").asInt());
    }
}
