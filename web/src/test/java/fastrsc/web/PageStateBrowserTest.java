package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.web.map.PageBuild;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * What a page knows of the website while it is open, in a headless Chromium against the website over a real database
 * ({@link WebFixture}): each page's boot block names the login it is served as, the public's, an owner's or staff's,
 * and the build the website's answers name; a logout elsewhere, the page's next answer a 401, drops a staff page to the
 * login page, and a ban, its next answer a 403, sends it home, neither reloading it; a page served as an older build
 * than the website's shows Reload to update, and reloads only when it is clicked. Run by {@code :web:browserTest}.
 */
@Tag("browser")
class PageStateBrowserTest {

    private static final String BOOT = "JSON.parse(document.getElementById('boot').textContent)";
    /** The staff pages' navigation, drawn. */
    private static final String STAFF_PAGE =
            "[...document.querySelectorAll('.st-nav a')].some(a => a.textContent === 'Users')";
    private static final String RELOAD = "document.querySelector('[data-control=reload]')";
    /** Set in the page; gone once it reloads. */
    private static final String STAYED = "window.__stayed === true";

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

    private void start() throws Exception {
        f = new WebFixture(dir);
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.start();
        site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
    }

    private JsonNode session() throws Exception {
        return browser.eval(BOOT + ".session");
    }

    @Test
    void eachPageIsServedAsItsLoginAndTheWebsitesBuild() throws Exception {
        start();
        browser.navigate(site + "/map");
        browser.waitFor("document.querySelector('[data-control=login]') != null");
        JsonNode anonymous = session();
        assertFalse(anonymous.path("authed").asBoolean(), anonymous.toString());
        assertFalse(anonymous.path("unchecked").asBoolean(), anonymous.toString());
        String build = browser.eval(BOOT + ".build").asString();
        assertTrue(build.matches("[0-9a-f]{16} \\d+"), build);
        assertEquals(build, browser.eval("fetch('/api/realms').then(r => r.headers.get('" + PageBuild.HEADER + "'))")
                .asString(), "the build the website's answers name");

        f.signIn(browser, site, "Wren", "/news");
        browser.navigate(site + "/map");
        browser.waitFor("document.querySelector('.r-top a[data-control=account]') != null");
        JsonNode owner = session();
        assertEquals("Wren", owner.path("username").asString(), owner.toString());
        assertFalse(owner.path("staff").asBoolean(), owner.toString());
        assertEquals("[\"Wren\"]", owner.path("characters").toString());
        assertFalse(browser.eval("document.querySelector('[data-control=account] .pill') != null").asBoolean(),
                "no Staff pill for an owner");

        f.signIn(browser, site, "Kestrel", "/news");
        browser.navigate(site + "/map");
        browser.waitFor("document.querySelector('[data-control=account] .pill') != null");
        JsonNode staff = session();
        assertEquals("Kestrel", staff.path("username").asString(), staff.toString());
        assertTrue(staff.path("staff").asBoolean(), staff.toString());
        browser.navigate(site + "/staff/characters");
        browser.waitFor(STAFF_PAGE);
        assertTrue(session().path("staff").asBoolean());
        assertEquals(build, browser.eval(BOOT + ".build").asString(), "the staff pages' build is the website's");
        assertFalse(browser.eval(RELOAD + " != null").asBoolean(), "a page of the build served is told nothing");
    }

    @Test
    void aLogoutElsewhereOrABanDropsAStaffPageInPlace() throws Exception {
        start();
        f.signIn(browser, site, "Heron", "/news");
        browser.navigate(site + "/staff/characters");
        // The staff link drawn: the page's ask of who it is, which may follow its navigation, has its answer.
        browser.waitFor(STAFF_PAGE + " && document.querySelector('a.hm-staff') != null");
        browser.eval("window.__stayed = true");
        // Another tab's logout: the page hears nothing of it until its next answer. Looked at as the logout's answer
        // comes, before the answer of a request of the page's own, sent meanwhile, can tell it.
        assertEquals("200 staff", browser.eval("fetch('/api/auth/logout', {method: 'POST', headers: {'Content-Type':"
                + " 'application/json'}, body: '{}'}).then(r => r.status + (document.querySelector('a.hm-staff') != null"
                + " ? ' staff' : ' not staff'))").asString(), "still shown as staff");
        browser.eval("[...document.querySelectorAll('.st-nav a')].find(a => a.textContent === 'Users').click()");
        browser.waitFor("location.pathname === '/login' && document.querySelector('a.hm-staff') == null");
        assertTrue(browser.eval(STAYED).asBoolean(), "the page was not reloaded");

        f.signIn(browser, site, "Kestrel", "/news");
        browser.navigate(site + "/staff/characters");
        browser.waitFor(STAFF_PAGE);
        browser.eval("window.__stayed = true");
        f.operator.accounts().ban("Kestrel", 60, "test");
        browser.eval("[...document.querySelectorAll('.st-nav a')].find(a => a.textContent === 'Users').click()");
        browser.waitFor("location.pathname === '/' && document.querySelector('a.hm-user') != null"
                + " && document.querySelector('a.hm-staff') == null");
        assertTrue(browser.eval(STAYED).asBoolean(), "the page was not reloaded");
    }

    @Test
    void aPageOfAnOlderBuildOffersAReloadAndWaitsForIt() throws Exception {
        start();
        // The page as an older build's: its boot block's build rewritten as the page reads it.
        browser.send("Page.enable", Map.of());
        browser.send("Page.addScriptToEvaluateOnNewDocument", Map.of("source", """
                const byId = Document.prototype.getElementById;
                Document.prototype.getElementById = function (id) {
                    const el = byId.call(this, id);
                    if (id === "boot" && el != null && el.dataset.older == null) {
                        const b = JSON.parse(el.textContent);
                        b.build = "0000000000000000 1";
                        el.textContent = JSON.stringify(b);
                        el.dataset.older = "1";
                    }
                    return el;
                };
                """));
        for (String page : new String[] {"/map", "/news"}) {
            browser.navigate(site + page);
            browser.waitFor(RELOAD + "?.textContent === 'Reload to update'");
            browser.eval("window.__stayed = true");
            Thread.sleep(6_000);
            assertTrue(browser.eval(STAYED).asBoolean(), page + ": not reloaded by itself");
            assertTrue(browser.eval(RELOAD + " != null").asBoolean(), page + ": the notice stays");
            browser.eval(RELOAD + ".click()");
            browser.waitFor("window.__stayed !== true && document.readyState !== 'loading'");
        }
    }
}
