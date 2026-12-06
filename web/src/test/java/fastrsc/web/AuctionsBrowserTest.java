package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The auction house page in a headless Chromium against the website over a real database ({@link WebFixture#auctions}):
 * its tab in the site's bar where a realm has the house and none where none has; the listings for a visitor, cheapest
 * first, an item's name narrowing them as it is typed; a Moderator's Delete turning into its confirmation in place and the
 * listing deleted by the realm's world ({@link AuctionStandIn}), nothing on the page moving throughout; the page at a
 * phone's width. Run by {@code :web:browserTest}; each step's capture is in {@code web/build/browser/auctions/}.
 */
@Tag("browser")
class AuctionsBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("auctions");
    private static final int ARROWS = 11;
    private static final int AXE = 87;
    private static final int PICKAXE = 156;
    private static final String ROWS = "document.querySelectorAll('.ah-page .st-row:not([aria-hidden])')";
    private static final String NAMES = "[..." + ROWS + "].map(r => r.querySelector('.ah-name').textContent)";
    /** Waits until the page has gone a second without a layout shift: done loading what it shows. */
    private static final String SETTLED = "new Promise(r => { let last = performance.now();"
            + " const o = new PerformanceObserver(() => { last = performance.now(); }); o.observe({type: 'layout-shift', buffered: true});"
            + " const tick = () => performance.now() - last > 1000 ? (o.disconnect(), r(true)) : setTimeout(tick, 100); tick(); })";
    /** The page's layout shifts from here on, summed in {@code window.__shift}, what moved in {@code window.__moved}. */
    private static final String WATCH_SHIFTS = "(() => { window.__shift = 0; window.__moved = []; window.__watch?.disconnect();"
            + " window.__watch = new PerformanceObserver(l => { for (const e of l.getEntries()) { window.__shift += e.value;"
            + " for (const s of e.sources) window.__moved.push((s.node?.parentElement?.className ?? '') + ' ' + (s.node?.textContent ?? '').slice(0, 40)"
            + " + ' ' + JSON.stringify(s.previousRect) + ' -> ' + JSON.stringify(s.currentRect)); } });"
            + " window.__watch.observe({type: 'layout-shift'}); })()";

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
    void theTabListsTheHouseAndAModeratorDeletesAListingInPlace() throws Exception {
        f = WebFixture.auctions(dir);
        StaffEndpointsTest.character(f, "Wren");
        long wren = Long.parseLong(f.query("SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                + " WHERE a.username = 'Wren'").getFirst());
        try (Connection c = f.operator.deployment().db().connection()) {
            AuctionStandIn.listing(c, "radium", 1, PICKAXE, 1, 100, wren, "Wren");
            AuctionStandIn.listing(c, "radium", 2, ARROWS, 30, 300, wren, "Wren");
            AuctionStandIn.listing(c, "radium", 3, AXE, 1, 40, wren, "Wren");
        }
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);

        // A visitor: the tab, then the listings, cheapest first; no Delete.
        browser.navigate(site + "/");
        browser.waitFor("document.querySelector('.hm-nav a[href=\"/auctions\"]') != null");
        browser.eval("document.querySelector('.hm-nav a[href=\"/auctions\"]').click()");
        browser.waitFor(ROWS + ".length === 3 && " + NAMES + ".every(n => n !== '')");
        assertEquals("/auctions", browser.eval("location.pathname").asString());
        assertEquals(List.of("bronze Axe", "Bronze Pickaxe", "Bronze Arrows"), strings(browser.eval(NAMES)));
        assertEquals(List.of("30", "10", "300", "Wren"), strings(browser.eval("[...[..." + ROWS + "][2].children].slice(1, 5)"
                + ".map(c => c.textContent)")), "amount, each, price and seller");
        assertEquals(0, browser.eval("document.querySelectorAll('.ah-page button.ah-act').length").asInt(), "no Delete for a visitor");
        browser.eval(SETTLED);
        browser.screenshot(SHOTS.resolve("auctions.png"));

        browser.type(".ah-find input", "bronze a");
        browser.waitFor(ROWS + ".length === 2");
        assertEquals(List.of("bronze Axe", "Bronze Arrows"), strings(browser.eval(NAMES)));
        browser.eval("document.querySelector('.ah-find input').select()");
        browser.type(".ah-find input", "PICK");
        browser.waitFor(ROWS + ".length === 1");
        assertEquals(List.of("Bronze Pickaxe"), strings(browser.eval(NAMES)));
        browser.screenshot(SHOTS.resolve("auctions-search.png"));

        // A Moderator: Delete, its confirmation in place, the world's removal; nothing moves.
        try (AuctionStandIn _ = new AuctionStandIn(f, 1, "radium")) {
            f.signIn(browser, site, "Kestrel", "/auctions");
            browser.waitFor(ROWS + ".length === 3 && " + NAMES + ".every(n => n !== '')"
                    + " && document.querySelectorAll('.ah-page button.ah-act').length === 3");
            browser.eval(SETTLED);
            browser.eval(WATCH_SHIFTS);
            String pickaxe = "[..." + ROWS + "].find(r => r.querySelector('.ah-name').textContent === 'Bronze Pickaxe')";
            JsonNode before = rect(pickaxe + ".querySelector('.ah-act')");
            clickOn(pickaxe + ".querySelector('button.ah-act')");
            browser.waitFor(pickaxe + ".querySelector('button.ah-act')?.textContent === 'Confirm'");
            assertTrue(browser.eval("document.activeElement?.textContent === 'Confirm'").asBoolean(), "the confirmation focused");
            assertEquals(before, rect(pickaxe + ".querySelector('.ah-act')"), "Confirm where Delete was, its size");
            browser.screenshot(SHOTS.resolve("auctions-confirm.png"));

            // Escape takes the confirmation back; nothing was asked.
            key("Escape", 27);
            browser.waitFor(pickaxe + ".querySelector('button.ah-act')?.textContent === 'Delete'");
            assertEquals(List.of("0"), f.query("SELECT count(*) FROM staff_auction_ops"));

            clickOn(pickaxe + ".querySelector('button.ah-act')");
            browser.waitFor(pickaxe + ".querySelector('button.ah-act')?.textContent === 'Confirm'");
            clickOn(pickaxe + ".querySelector('button.ah-act')");
            browser.waitFor("document.querySelector('.ah-note')?.textContent.endsWith('Returned to collections for: Wren')");
            browser.waitFor(pickaxe + "?.querySelector('button.ah-act')?.textContent === 'Removed'");
            assertEquals("Bronze Pickaxe x1: Item has been removed from Auctions. Returned to collections for: Wren",
                    browser.eval("document.querySelector('.ah-note').textContent").asString());
            assertEquals(List.of("true"), f.query("SELECT sold_out FROM auctions WHERE id = 1"));
            assertEquals(List.of("1"), f.query("SELECT count(*) FROM staff_actions WHERE action = 'auction_delete' AND issuer = 'Kestrel'"));
            assertStill("the delete, confirmed and made");
            browser.screenshot(SHOTS.resolve("auctions-deleted.png"));

            // Read again: the listing gone.
            browser.navigate(site + "/auctions");
            browser.waitFor(ROWS + ".length === 2 && " + NAMES + ".every(n => n !== '')");
            assertFalse(strings(browser.eval(NAMES)).contains("Bronze Pickaxe"));

            browser.viewport(390, 844, true);
            browser.eval(SETTLED);
            assertTrue(browser.eval("document.documentElement.scrollWidth <= 390").asBoolean(), "fits a phone");
            browser.screenshot(SHOTS.resolve("auctions-phone.png"));
        }
    }

    @Test
    void noTabWhereNoRealmHasTheHouse() throws Exception {
        f = new WebFixture(dir);
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.navigate(site + "/");
        browser.waitFor("document.querySelector('.hm-nav a[href=\"/hiscores\"]') != null");
        assertEquals(0, browser.eval("document.querySelectorAll('a[href^=\"/auctions\"]').length").asInt());
    }

    private static List<String> strings(JsonNode n) {
        return n.valueStream().map(JsonNode::asString).toList();
    }

    private JsonNode rect(String element) throws Exception {
        return browser.eval("(() => { const b = (" + element + ").getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; })()");
    }

    private void assertStill(String what) throws Exception {
        assertEquals(0.0, browser.eval("window.__shift").asDouble(), () -> {
            try {
                return what + ": " + browser.eval("window.__moved");
            } catch (Exception e) {
                return what;
            }
        });
    }

    private void clickOn(String element) throws Exception {
        browser.waitFor(element + " != null");
        JsonNode r = browser.eval("(() => { const b = (" + element + ").getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()");
        for (String type : new String[] {"mousePressed", "mouseReleased"}) {
            browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", r.get(0).asDouble(), "y", r.get(1).asDouble(),
                    "button", "left", "clickCount", 1));
        }
    }

    private void key(String key, int code) throws Exception {
        for (String type : new String[] {"keyDown", "keyUp"}) {
            browser.send("Input.dispatchKeyEvent", Map.of("type", type, "key", key, "code", key, "windowsVirtualKeyCode", code));
        }
    }
}
