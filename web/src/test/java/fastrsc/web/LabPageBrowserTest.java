package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.fail;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The bot lab's page ({@code /lab/bots}) in a headless Chromium, over both its realms' real bakes with the lab's world in
 * them ({@link WebFixture#labBakes}): at 1920×1080, 1440×900 and 1366×768, in each realm and with each of the character
 * panel's tabs open, the page fills the window and never scrolls as a whole, the tab strip fits, the inventory's 30 slots
 * are all in its pane with nothing to scroll, and only a long tab scrolls, in its own pane. Run by {@code
 * :web:browserTest}; each step's capture is in {@code web/build/browser/lab/}.
 */
@Tag("browser")
class LabPageBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("lab");
    private static final int[][] SIZES = {{1920, 1080}, {1440, 900}, {1366, 768}};
    /** How long the lab's world may take to boot and log its bot in, from the realm's bake. */
    private static final long BOOT_MS = 180_000;
    private static final String TABS = "[...document.querySelectorAll('.bl-char [role=tab]')]";
    /**
     * What the page's layout comes to: the document's scroll size and the window's; the tab strip's overflow; the
     * inventory's grid, its slots, how far its last row reaches past its pane and how much it scrolls; and the elements in
     * the character's column that scroll, with whether any is inside another.
     */
    private static final String LAYOUT = """
            (() => {
              const se = document.scrollingElement;
              const strip = document.querySelector('.bl-char [role=tablist]');
              const scrolls = e => { const s = getComputedStyle(e); return /(auto|scroll)/.test(s.overflowY + s.overflowX)
                  && (e.scrollHeight > e.clientHeight + 1 || e.scrollWidth > e.clientWidth + 1) && e.getClientRects().length > 0; };
              const scrollers = [...document.querySelectorAll('.bl-char *')].filter(scrolls);
              const grid = document.querySelector('.bl-char .cd-pane.on .slot-grid.insp-slots');
              const pane = grid?.closest('.cd-pane');
              const slots = grid ? [...grid.querySelectorAll(':scope > .slot')] : [];
              return {
                scrollHeight: se.scrollHeight, innerHeight, scrollWidth: se.scrollWidth, innerWidth,
                stripOver: strip.scrollWidth - strip.clientWidth,
                slots: slots.length,
                gridOver: grid ? Math.max(...slots.map(s => s.getBoundingClientRect().bottom)) - pane.getBoundingClientRect().bottom : 0,
                gridScroll: grid ? grid.scrollHeight - grid.clientHeight + pane.scrollHeight - pane.clientHeight : 0,
                scrollers: scrollers.map(e => e.className.toString()),
                nested: scrollers.some(a => scrollers.some(b => a !== b && a.contains(b))),
              };
            })()""";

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
    void thePageFitsTheWindowInEachRealmAndTab() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1920, 1080, false);
        browser.navigate("http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots");
        List<String> failures = new ArrayList<>();
        for (String realm : List.of("radium", "kimchi")) {
            await(TABS + ".length > 0 && document.querySelector('.bl-char .slot-grid') != null");
            browser.eval("(() => { const s = document.querySelector('select[aria-label=Realm]');"
                    + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '" + realm + "');"
                    + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
            List<String> want = realm.equals("kimchi")
                    ? List.of("Stats", "Inventory", "Equipment", "Bank", "Quests", "Cache")
                    : List.of("Stats", "Inventory", "Bank", "Quests", "Cache");
            await("document.querySelector('select[aria-label=Realm]').value === '" + realm + "' && "
                    + TABS + ".map(t => t.textContent.trim()).join() === '" + String.join(",", want) + "'"
                    + " && document.querySelector('.bl-char .slot-grid') != null");
            for (int[] size : SIZES) {
                browser.viewport(size[0], size[1], false);
                for (String tab : want) {
                    browser.eval(TABS + ".find(t => t.textContent.trim() === '" + tab + "').click()");
                    browser.waitFor(TABS + ".find(t => t.textContent.trim() === '" + tab + "').getAttribute('aria-selected') === 'true'");
                    browser.eval("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))");
                    String at = realm + " " + size[0] + "x" + size[1] + " " + tab;
                    browser.screenshot(SHOTS.resolve(realm + "-" + size[0] + "x" + size[1] + "-" + tab.toLowerCase() + ".png"));
                    JsonNode l = browser.eval(LAYOUT);
                    check(failures, l.path("scrollHeight").asInt() <= l.path("innerHeight").asInt()
                            && l.path("scrollWidth").asInt() <= l.path("innerWidth").asInt(), at + ": the page scrolls: " + l);
                    check(failures, l.path("stripOver").asInt() <= 0, at + ": the tabs overflow their strip: " + l);
                    check(failures, !l.path("nested").asBoolean(), at + ": a scroller inside another: " + l);
                    if (tab.equals("Inventory")) {
                        check(failures, l.path("slots").asInt() == 30, at + ": the inventory's 30 slots: " + l);
                        check(failures, l.path("gridOver").asDouble() <= 0.5 && l.path("gridScroll").asInt() <= 0,
                                at + ": the inventory overflows its pane: " + l);
                    }
                    if (List.of("Stats", "Inventory", "Equipment").contains(tab)) {
                        check(failures, l.path("scrollers").isEmpty(), at + ": a game panel scrolls: " + l);
                    }
                }
                browser.eval(TABS + ".find(t => t.textContent.trim() === 'Stats').click()");
            }
        }
        assertEquals(List.of(), failures);
    }

    private static void check(List<String> failures, boolean ok, String what) {
        if (!ok) {
            failures.add(what);
        }
    }

    /** Waits until {@code expression} is true in the page, for as long as the lab's world may take to come up. */
    private void await(String expression) throws Exception {
        long end = System.nanoTime() + BOOT_MS * 1_000_000;
        while (System.nanoTime() < end) {
            try {
                if (browser.eval(expression).asBoolean(false)) {
                    return;
                }
            } catch (IllegalStateException e) {
                // The page not there yet.
            }
            Thread.sleep(200);
        }
        fail("never true: " + expression + "\n" + browser.eval("document.body?.innerText"));
    }
}
