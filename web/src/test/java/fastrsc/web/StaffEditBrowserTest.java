package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.store.CacheKeys;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.persist.CharacterRow;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The staff character page's edits in a headless Chromium against the website over a real database, the realm's world
 * reading the game's data ({@link WebFixture#gameData}): an Admin turns the page to its editing mode, spawns coins found
 * by id into the offline character's inventory, confirms the edit from its before and after and sees it made; picks
 * the stack and sets its amount lower; sets the fatigue; each written once to the stored character. A Moderator's page
 * offers the tile and fatigue alone. The editing mode fits a phone's width. Run by {@code :web:browserTest}; each step's
 * capture is in {@code web/build/browser/}.
 */
@Tag("browser")
class StaffEditBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser"));
    private static final int COINS = 10;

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

    /** The stored coins of Wren's inventory, as a login reads them. */
    private int storedCoins() throws Exception {
        long id = Long.parseLong(f.query("SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren'")
                .getFirst());
        var db = f.operator.deployment().db();
        CacheKeys keys = new CacheKeys(db);
        CharacterRow r = db.snapshot(c -> PgCharacterStore.readStored(c, id, keys)).row();
        int n = 0;
        for (CharacterRow.Slot s : r.inventory()) {
            if (s.id() == COINS) {
                n += s.amount();
            }
        }
        return n;
    }

    @Test
    void anAdminEditsAnOfflineCharacter() throws Exception {
        f = WebFixture.gameData(dir);
        StaffEndpointsTest.character(f, "Wren");
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.start();
        site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        int coins = storedCoins();

        f.signIn(browser, site, "Kestrel", "/staff/c/radium/Wren");
        browser.waitFor("document.querySelector('.st-who h1')?.textContent === 'Wren' && document.querySelector('.stats-panel') != null");
        browser.eval("[...document.querySelectorAll('.st-who button')].find(b => b.textContent === 'Edit').click()");
        browser.waitFor("document.querySelector('.st-facts .st-edit-inline') != null");
        assertEquals(2, browser.eval("document.querySelectorAll('.st-facts .st-edit-inline').length").asInt(), "the tile and the fatigue");
        assertFalse(browser.eval("document.querySelector('.st-item') != null || document.querySelector('.st-stat') != null").asBoolean(),
                "no items or stats for a Moderator");
        assertEquals(200, browser.eval("fetch('/api/auth/logout', {method: 'POST', headers: {'Content-Type': 'application/json'},"
                + " body: '{}'}).then(r => r.status)").asInt());

        f.signIn(browser, site, "Heron", "/staff/c/radium/Wren");
        browser.waitFor("document.querySelector('.st-who h1')?.textContent === 'Wren' && document.querySelector('.stats-panel') != null");
        browser.eval("[...document.querySelectorAll('.st-who button')].find(b => b.textContent === 'Edit').click()");
        browser.waitFor("document.querySelectorAll('.st-stat.st-row').length > 10");
        browser.screenshot(SHOTS.resolve("staff-edit-stats.png"));

        // A spawn: coins found by id, an amount, confirmed from its before and after.
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(b => b.textContent === 'Inventory').click()");
        browser.waitFor("document.querySelector('.cd-pane.on .st-spawn input') != null");
        // The fixture's stand-in bake names no item: coins are found by their id.
        type(".cd-pane.on .st-spawn-find input", "10");
        String coinsMatch = "[...document.querySelectorAll('.st-match')].find(m => m.querySelector('.num')?.textContent === '10')";
        browser.waitFor(coinsMatch + " != null");
        browser.eval(coinsMatch + ".click()");
        type(".cd-pane.on .st-spawn .st-num-field input", "1000");
        click(".cd-pane.on .st-spawn button", "Spawn");
        browser.waitFor("document.querySelector('.st-editbar')?.textContent.includes('+1,000')");
        browser.screenshot(SHOTS.resolve("staff-edit-confirm.png"));
        click(".st-editbar button", "Confirm");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        browser.screenshot(SHOTS.resolve("staff-edit-applied.png"));
        assertEquals(coins + 1000, storedCoins(), "made once on the stored character");

        // The stack picked and its amount set lower.
        int now = coins + 1000;
        String coinsRow = "[...document.querySelectorAll('.cd-pane.on .st-item.st-pick')].find(r => r.children[1].textContent === 'Item 10')";
        browser.waitFor(coinsRow + "?.children[2].textContent === '" + String.format(java.util.Locale.ROOT, "%,d", now) + "'");
        browser.eval(coinsRow + ".click()");
        browser.waitFor("document.querySelector('.cd-pane.on .st-items .st-edit-row') != null");
        type(".cd-pane.on .st-items .st-edit-row input", "400");
        click(".cd-pane.on .st-items .st-edit-row button", "Set");
        browser.waitFor("document.querySelector('.st-editbar')?.textContent.includes('Confirm')");
        click(".st-editbar button", "Confirm");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        assertEquals(400, storedCoins(), "set to 400");
        browser.waitFor(coinsRow + "?.children[2].textContent === '400'");
        assertEquals("2", f.query("SELECT count(*) FROM staff_actions WHERE action = 'staff_edit'").getFirst(), "a staff row each");

        // The fatigue.
        type(".st-facts input[aria-label=Percent]", "50");
        click(".st-facts .st-edit-inline button", "Set");
        browser.waitFor("document.querySelector('.st-editbar')?.textContent.includes('50%')");
        click(".st-editbar button", "Confirm");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        assertEquals("75000", f.query("SELECT ch.fatigue FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren'")
                .getFirst());
        browser.screenshot(SHOTS.resolve("staff-edit-desktop.png"));

        browser.viewport(390, 844, true);
        browser.navigate(site + "/staff/c/radium/Wren");
        browser.waitFor("document.querySelector('.st-who h1')?.textContent === 'Wren' && document.querySelector('.stats-panel') != null");
        browser.eval("[...document.querySelectorAll('.st-who button')].find(b => b.textContent === 'Edit').click()");
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(b => b.textContent === 'Inventory').click()");
        browser.waitFor("document.querySelectorAll('.cd-pane.on .st-item.st-pick').length > 0");
        browser.eval("document.querySelector('.cd-pane.on .st-item.st-pick').click()");
        browser.waitFor("document.querySelector('.cd-pane.on .st-items .st-edit-row') != null");
        browser.eval("document.querySelector('.cd-pane.on .st-items .st-edit-row').scrollIntoView({block: 'center'})");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        browser.screenshot(SHOTS.resolve("staff-edit-phone.png"));
        click(".cd-pane.on .st-items .st-edit-row button", "To bank");
        browser.waitFor("document.querySelector('.st-editbar')?.textContent.includes('Confirm')");
        browser.eval("document.querySelector('.st-editbar').scrollIntoView({block: 'start'})");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        browser.screenshot(SHOTS.resolve("staff-edit-phone-confirm.png"));
    }

    private void type(String input, String text) throws Exception {
        browser.waitFor("document.querySelector('" + input + "') != null");
        browser.eval("(() => { const i = document.querySelector('" + input + "');"
                + " Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, '" + text + "');"
                + " i.dispatchEvent(new Event('input', {bubbles: true})); })()");
    }

    /** The button labelled {@code label} among {@code buttons} clicked once it may be. */
    private void click(String buttons, String label) throws Exception {
        browser.waitFor("[...document.querySelectorAll('" + buttons + "')].find(b => b.textContent === '" + label + "')?.disabled === false");
        browser.eval("[...document.querySelectorAll('" + buttons + "')].find(b => b.textContent === '" + label + "').click()");
    }
}
