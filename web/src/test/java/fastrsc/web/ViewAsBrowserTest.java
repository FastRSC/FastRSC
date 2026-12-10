package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * View as and New login in a headless Chromium against the website over a real database ({@link WebFixture}): an
 * admin's View as opens a tab signed in as the user, two of them as two users beside the admin's own tab, each its own
 * session through a reload; its pages' sign-in and staff rights its session's, never the admin's cookie, signed in or
 * out; End and the session's hour each leave the tab the public's; a Moderator has no View as; a
 * test login made on the logins page, tagged there, and its first character made in its View as tab. Run by {@code
 * :web:browserTest}; each step's capture is in {@code web/build/browser/view-as/}.
 */
@Tag("browser")
class ViewAsBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("view-as");
    private static final String STATUS = "fetch('/api/auth/status').then(r => r.json())";
    private static final String BANNER = "(document.querySelector('.view-as')?.innerText ?? '')";
    private static final String VIEW_AS = "[...document.querySelectorAll('.st-who button')].find(b => b.innerText === 'View as')";

    @TempDir
    Path dir;

    private WebFixture f;
    private Chromium browser;
    private final List<Chromium> tabs = new ArrayList<>();
    private String site;

    @AfterEach
    void down() {
        tabs.forEach(Chromium::close);
        if (browser != null) {
            browser.close();
        }
        if (f != null) {
            f.close();
        }
    }

    private void start() throws Exception {
        f = new WebFixture(dir, "site.rate_limit_writes = 1000", "site.rate_limit_reads = 1000");
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.start();
        f.realmBooted();
        site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
    }

    private String handle(String account) throws Exception {
        return f.query("SELECT u.handle FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = '" + account + "'").getFirst();
    }

    private String username(Chromium tab) throws Exception {
        return tab.eval(STATUS + ".then(j => j.authed ? j.username : '(public)')").asString();
    }

    /** View as clicked on the user's page the admin's tab shows: the tab it opened, once it shows the home page. */
    private Chromium viewAs(String handle) throws Exception {
        browser.navigate(site + "/staff/u/" + handle);
        browser.waitFor(VIEW_AS + " != null");
        List<String> before = browser.tabs();
        browser.click(VIEW_AS + ".click()");
        String opened = null;
        long end = System.nanoTime() + 30_000_000_000L;
        while (opened == null && System.nanoTime() < end) {
            for (String id : browser.tabs()) {
                if (!before.contains(id)) {
                    opened = id;
                }
            }
            Thread.sleep(50);
        }
        Chromium tab = browser.attach(Objects.requireNonNull(opened, "no tab opened"));
        tabs.add(tab);
        tab.waitFor("(sessionStorage.getItem('fastrsc.viewAs') ?? '').length === 43");
        tab.waitFor(BANNER + ".startsWith('Viewing as')");
        return tab;
    }

    @Test
    void twoViewAsTabsAsTwoLoginsBesideTheAdminsOwnEachKeepItsSession() throws Exception {
        start();
        f.signIn(browser, site, "Heron", "/staff");
        Chromium wren = viewAs(handle("Wren"));
        Chromium kestrel = viewAs(handle("Kestrel"));
        assertEquals("Viewing as Wren · End", wren.eval(BANNER).asString().replaceAll("\\s+", " ").trim());
        assertEquals("Viewing as Kestrel · End", kestrel.eval(BANNER).asString().replaceAll("\\s+", " ").trim());
        assertEquals("Wren", username(wren));
        assertEquals("Kestrel", username(kestrel));
        assertEquals("Heron", username(browser), "the admin's own tab stays the admin");
        assertEquals("", browser.eval(BANNER).asString());
        assertTrue(browser.eval("sessionStorage.getItem('fastrsc.viewAs') === null").asBoolean(), "nothing of it in the admin's tab");
        wren.screenshot(SHOTS.resolve("tab.png"));

        // The tab's pages are the user's: their account page, the staff pages a Moderator's alone.
        wren.navigate(site + "/account");
        wren.waitFor("document.querySelector('.ac-page') != null");
        assertEquals("Wren", wren.eval("fetch('/api/me').then(r => r.json()).then(j => j.user.label)").asString(), "the user's account page");
        wren.waitFor(BANNER + ".startsWith('Viewing as Wren')");
        assertEquals(403, wren.eval("fetch('/api/staff/players?user=" + handle("Kestrel") + "').then(r => r.status)").asInt());
        kestrel.navigate(site + "/staff/u/" + handle("Wren"));
        kestrel.waitFor("document.querySelector('.st-who h1') != null");
        assertTrue(kestrel.eval(VIEW_AS + " == null").asBoolean(), "a Moderator's page: no View as");
        kestrel.navigate(site + "/map");
        kestrel.waitFor(BANNER + ".startsWith('Viewing as Kestrel')");
        assertEquals("Kestrel", username(kestrel), "the map's too");
        assertEquals("Heron", username(browser));

        wren.click("document.querySelector('.view-as button').click()");
        wren.waitFor("sessionStorage.getItem('fastrsc.viewAs') === '' && document.readyState === 'complete'"
                + " && document.querySelector('.view-as') == null");
        assertEquals("(public)", username(wren), "End leaves the tab the public's");
        wren.navigate(site + "/");
        assertEquals("(public)", username(wren), "and a reload too, never the cookie's");
        assertEquals("Kestrel", username(kestrel));
        assertEquals("Heron", username(browser));
        assertEquals(List.of("start Wren", "start Kestrel", "end Wren"), f.query("SELECT detail->>'event', a.username FROM staff_actions s"
                + " JOIN accounts a ON a.user_id = s.user_id WHERE s.action = 'view_as' AND s.issuer = 'Heron' ORDER BY s.id"));
    }

    @Test
    void aTabsPagesFollowItsSessionNeverTheAdminsCookie() throws Exception {
        start();
        f.signIn(browser, site, "Heron", "/staff");
        Chromium wren = viewAs(handle("Wren"));
        // The admin's cookie would pass the staff pages: the tab is a player's, sent home.
        wren.navigate(site + "/staff/logins");
        wren.waitFor("location.pathname === '/' && " + BANNER + ".startsWith('Viewing as Wren')");
        assertEquals("Wren", username(wren));

        // The admin signed out in their own tab: the tab's pages are the user's still.
        assertFalse(browser.eval("fetch('/api/auth/logout', {method: 'POST', headers: {'Content-Type': 'application/json'},"
                + " body: '{}'}).then(r => r.json()).then(j => j.authed)").asBoolean());
        browser.navigate(site + "/account");
        browser.waitFor("location.pathname === '/login'");
        wren.navigate(site + "/account");
        wren.waitFor("location.pathname === '/account' && document.querySelector('.ac-page') != null && "
                + BANNER + ".startsWith('Viewing as Wren')");
        wren.navigate(site + "/characters");
        wren.waitFor("location.pathname.startsWith('/worlds/') && " + BANNER + ".startsWith('Viewing as Wren')");
        assertEquals("Wren", username(wren));

        // Ended, the tab is the public's: the same pages send it to the sign-in.
        wren.click("document.querySelector('.view-as button').click()");
        wren.waitFor("sessionStorage.getItem('fastrsc.viewAs') === '' && document.readyState === 'complete'");
        wren.navigate(site + "/account");
        wren.waitFor("location.pathname === '/login' && document.querySelector('.lg-card') != null");
    }

    @Test
    void atTheEndOfItsSessionTheTabIsThePublics() throws Exception {
        start();
        f.signIn(browser, site, "Heron", "/staff");
        String token = browser.eval("fetch('/api/staff/users/" + handle("Wren") + "/view-as', {method: 'POST',"
                + " headers: {'Content-Type': 'application/json'}, body: '{}'}).then(r => r.json()).then(j => j.token)").asString();
        long lapse = System.currentTimeMillis() + 5_000;
        f.query("UPDATE website_sessions SET expires_ms = " + lapse + ", operator_until_ms = " + lapse
                + " WHERE viewed_by IS NOT NULL RETURNING id");
        Chromium tab = browser.tab("about:blank");
        tabs.add(tab);
        tab.navigate(site + "/");
        tab.eval("sessionStorage.setItem('fastrsc.viewAs', '" + token + "')");
        tab.navigate(site + "/");
        tab.waitFor(BANNER + ".startsWith('Viewing as Wren')");
        assertEquals("Wren", username(tab));
        tab.waitFor("sessionStorage.getItem('fastrsc.viewAs') === '' && document.querySelector('.view-as') == null"
                + " && document.readyState === 'complete'");
        assertEquals("(public)", username(tab));
        assertEquals("Heron", username(browser));
        assertFalse(browser.eval("fetch('/api/auth/status', {headers: {'Fastrsc-View-As': '" + token + "'}}).then(r => r.json())"
                + ".then(j => j.authed)").asBoolean(), "the token is no session past its hour");
    }

    @Test
    void belowAdminThereIsNoViewAs() throws Exception {
        start();
        f.signIn(browser, site, "Kestrel", "/staff/u/" + handle("Wren"));
        browser.waitFor("document.querySelector('.st-who h1') != null");
        assertTrue(browser.eval(VIEW_AS + " == null").asBoolean());
        assertEquals(403, browser.eval("fetch('/api/staff/users/" + handle("Wren") + "/view-as', {method: 'POST',"
                + " headers: {'Content-Type': 'application/json'}, body: '{}'}).then(r => r.status)").asInt());
        assertEquals(List.of("0"), f.query("SELECT count(*) FROM website_sessions WHERE viewed_by IS NOT NULL"));
    }

    @Test
    void aTestLoginIsMadeTaggedAndMakesItsFirstCharacterInItsViewAsTab() throws Exception {
        start();
        f.signIn(browser, site, "Heron", "/staff/logins");
        browser.waitFor("document.querySelector('.st-new input') != null");
        browser.type(".st-new input", "Tester");
        browser.click("document.querySelector('.st-new button[type=submit]').click()");
        browser.waitFor("location.pathname.startsWith('/staff/u/') && document.querySelector('.st-who .st-test') != null");
        String handle = browser.eval("location.pathname.slice('/staff/u/'.length)").asString();
        assertEquals(List.of("Tester true"), f.query("SELECT label, test FROM users WHERE handle = '" + handle + "'"));
        browser.screenshot(SHOTS.resolve("test-login.png"));
        browser.navigate(site + "/staff/logins");
        browser.waitFor("[...document.querySelectorAll('.st-llist')].some(r => r.innerText.includes('Tester')"
                + " && r.querySelector('.st-test') != null)");
        browser.screenshot(SHOTS.resolve("logins.png"));

        Chromium tab = viewAs(handle);
        assertEquals("Tester", username(tab));
        tab.navigate(site + "/welcome");
        tab.waitFor("document.querySelector('.wc-card .ch-new input') != null");
        tab.type(".wc-card .ch-new input", "Test Char");
        tab.waitFor("document.querySelector('.name-field.free') != null");
        tab.eval("document.querySelector('.wc-card .ch-new button[type=submit]').click()");
        tab.waitFor("location.pathname.startsWith('/worlds/') && document.querySelector('.ch-row.fresh') != null");
        assertTrue(tab.eval("document.querySelector('.ch-row.fresh').innerText").asString().contains("Test Char"));
        tab.screenshot(SHOTS.resolve("test-login-character.png"));
        assertEquals(List.of("Test Char"), f.query("SELECT a.username FROM accounts a JOIN users u ON u.id = a.user_id"
                + " WHERE u.handle = '" + handle + "'"));
        assertEquals(List.of(), f.query("SELECT a.username FROM accounts a JOIN users u ON u.id = a.user_id"
                + " JOIN accounts h ON h.user_id = u.id WHERE h.username = 'Heron' AND a.username = 'Test Char'"),
                "the character is the test login's, not the admin's");
        assertFalse(username(browser).equals("Tester"));
    }
}
