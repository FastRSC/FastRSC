package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.admin.HostedBots;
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

/**
 * The bots pages' Assign in a headless Chromium: on a bot's page and on the list's row, a panel over the page under its
 * button, the page under it unmoved; the script picker focused on opening and its list's rows picked without closing the
 * panel; a compile's errors listed in it; Escape closing it with the button focused again, a click outside closing it, an
 * assign that takes closing it; and at a phone's width, within the screen. The assign's answer is stood in for in the
 * page (a compile refused, else the bot with its new script); the compiler's own are HostedEndpointsTest's. Each step's
 * capture is in {@code web/build/browser/bots-assign/}. Run by {@code :web:browserTest}, which needs a Chromium
 * ({@link Chromium}).
 */
@Tag("browser")
class BotsAssignBrowserTest {

    private static final Path SHOTS =
            Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("bots-assign");
    /** In the page: the map's floors, which the stand-in bake has none of; and the assign's answer. */
    private static final String NET = "(() => { const real = window.fetch.bind(window);"
            + " const answer = (status, body) => Promise.resolve(new Response(JSON.stringify(body),"
            + "  {status, headers: {'Content-Type': 'application/json'}}));"
            + " window.fetch = async (input, init) => {"
            + "  const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;"
            + "  if (/\\/api\\/map\\/floors$/.test(url)) return answer(200, {width: 1008, floorHeight: 944});"
            + "  if (/\\/api\\/me\\/hosted\\/radium\\/Wren$/.test(url) && init?.method === 'PUT') {"
            + "   const {entry, world} = JSON.parse(init.body);"
            + "   if (entry === 'broken.ts') return answer(422, {error: 'compile', message: 'compile',"
            + "    errors: [{file: 'broken.ts', at: 0, end: 1, message: 'boom'}]});"
            + "   const bots = await (await real('/api/me/hosted')).json();"
            + "   return answer(200, {...bots.bots.find(b => b.character === 'Wren'), entry, world}); }"
            + "  return real(input, init); }; })()";
    private static final String POP = "document.querySelector('.pd-pop')";
    private static final String HEAD_ASSIGN = "[...document.querySelectorAll('.bt-bot .page-acts > button')]"
            + ".find(b => b.textContent.trim() === 'Assign')";
    /** The head's Assign with the bot's own buttons beside it, which, the head's buttons kept to its right, move it. */
    private static final String HEAD_READY = HEAD_ASSIGN + " != null && document.querySelector('.bt-bot .page-acts .bt-run') != null";
    private static final String ROW_ASSIGN = "document.querySelector(\"button[aria-label='Assign Wren']\")";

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
    void assignOpensAPanelOverThePageThatClosesOnEscapeAnOutsideClickAndAnAssign() throws Exception {
        SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
        realms.put("radium", List.of(1, 2));
        f = new WebFixture(dir, realms);
        f.start();
        PlayTokenTest.character(f, "Wren", "radium");
        f.query("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) SELECT n, r.id, n::text, 0,"
                + " false, now(), now() FROM realms r, (VALUES (1), (2)) w(n) WHERE r.name = 'radium' RETURNING number");
        long user = Long.parseLong(f.query("SELECT user_id FROM accounts WHERE username = 'Wren'").getFirst());
        String text = "export function onTick(): Action { return idle(); }\n";
        long version = f.operator.accounts().scripts().write(user, "main.ts", text, 0, HostedBots.API).version();
        f.operator.accounts().scripts().write(user, "broken.ts", text, 0, HostedBots.API);
        f.operator.accounts().hosted().assign(user, "radium", "Wren", 1, "main.ts",
                new HostedBots.Compiled("{}", new byte[32], 0, Map.of("main.ts", version), Map.of()), "");

        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        f.signIn(browser, site, "Wren", "/news");
        Files.createDirectories(SHOTS);

        browser.navigate(site + "/bots/radium/Wren");
        browser.eval(NET);
        browser.waitFor(HEAD_READY + " && document.querySelector('.bt-grid') != null");
        double gridTop = top(".bt-grid");
        clickOn(HEAD_ASSIGN);
        browser.waitFor(POP + " != null");
        assertEquals(gridTop, top(".bt-grid"), "the page under the panel unmoved");
        assertTrue(browser.eval("!document.querySelector('main').contains(" + POP + ")").asBoolean(), "over the page");
        browser.waitFor("document.activeElement === document.querySelector('.pd-pop .pk-trigger')");

        clickOn("document.querySelector('.pd-pop .pk-trigger')");
        browser.waitFor("document.querySelector('.pk-pop .pk-row') != null");
        clickOn("[...document.querySelectorAll('.pk-pop .pk-row')].find(r => r.textContent.trim() === 'broken.ts')");
        browser.waitFor("document.querySelector('.pk-pop') == null");
        assertEquals("broken.ts", browser.eval(POP + "?.querySelector('.pk-trigger').textContent.trim()").asString(),
                "the row picked, the panel still open");
        clickOn("document.querySelector('.pd-pop button[type=submit]')");
        browser.waitFor(POP + "?.querySelector('.bt-errors')?.textContent.includes('boom') === true");
        browser.screenshot(SHOTS.resolve("bot-errors.png"));

        key("Escape", 27);
        browser.waitFor(POP + " == null");
        assertTrue(browser.eval("document.activeElement === " + HEAD_ASSIGN).asBoolean(), "the button focused again");

        clickOn(HEAD_ASSIGN);
        browser.waitFor(POP + " != null");
        browser.screenshot(SHOTS.resolve("bot-open.png"));
        mouse(4, 896);
        browser.waitFor(POP + " == null");

        clickOn(HEAD_ASSIGN);
        browser.waitFor(POP + "?.querySelector('.pk-trigger').textContent.trim() === 'main.ts'");
        clickOn("document.querySelector('.pd-pop button[type=submit]')");
        browser.waitFor(POP + " == null");

        browser.navigate(site + "/bots/radium");
        browser.eval(NET);
        browser.waitFor(ROW_ASSIGN + " != null");
        double footTop = top(".ch-foot");
        clickOn(ROW_ASSIGN);
        browser.waitFor(POP + " != null");
        assertEquals(footTop, top(".ch-foot"), "the list under the panel unmoved");
        browser.waitFor("document.activeElement === document.querySelector('.pd-pop .pk-trigger')");
        browser.screenshot(SHOTS.resolve("list-open.png"));
        key("Escape", 27);
        browser.waitFor(POP + " == null");
        assertTrue(browser.eval("document.activeElement === " + ROW_ASSIGN).asBoolean(), "the row's button focused again");

        browser.viewport(390, 844, true);
        browser.navigate(site + "/bots/radium/Wren");
        browser.eval(NET);
        browser.waitFor(HEAD_READY);
        clickOn(HEAD_ASSIGN);
        browser.waitFor(POP + " != null");
        browser.waitFor("(r => r.left >= 0 && r.right <= innerWidth && r.width > 300)(" + POP + ".getBoundingClientRect())");
        assertOpaque();
        browser.screenshot(SHOTS.resolve("phone-bot-open.png"));

        browser.navigate(site + "/bots/radium");
        browser.eval(NET);
        browser.waitFor(ROW_ASSIGN + " != null");
        clickOn(ROW_ASSIGN);
        browser.waitFor(POP + " != null");
        assertOpaque();
        browser.screenshot(SHOTS.resolve("phone-list-open.png"));
    }

    /** The open panel's background is solid: the page's text under it does not show through. */
    private void assertOpaque() throws Exception {
        String bg = browser.eval("getComputedStyle(" + POP + ").backgroundColor").asString();
        assertTrue(bg.startsWith("rgb("), "an opaque panel, not " + bg);
    }

    private double top(String selector) throws Exception {
        return browser.eval("document.querySelector('" + selector + "').getBoundingClientRect().top").asDouble();
    }

    /** A mouse's click on the middle of the element {@code expression} names. */
    private void clickOn(String expression) throws Exception {
        browser.waitFor("(" + expression + ") instanceof Element");
        String at = browser.eval("(e => { e.scrollIntoView({block: 'nearest'}); const r = e.getBoundingClientRect();"
                + " return [r.x + r.width / 2, r.y + r.height / 2].join(','); })(" + expression + ")").asString();
        String[] xy = at.split(",");
        mouse(Double.parseDouble(xy[0]), Double.parseDouble(xy[1]));
    }

    private void mouse(double x, double y) throws Exception {
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", x, "y", y));
        for (String type : List.of("mousePressed", "mouseReleased")) {
            browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", x, "y", y, "button", "left", "clickCount", 1));
        }
    }

    private void key(String key, int code) throws Exception {
        browser.send("Input.dispatchKeyEvent", Map.of("type", "keyDown", "key", key, "code", key, "windowsVirtualKeyCode", code));
        browser.send("Input.dispatchKeyEvent", Map.of("type", "keyUp", "key", key, "code", key, "windowsVirtualKeyCode", code));
    }
}
