package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.store.CacheKeys;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.persist.CharacterRow;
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
 * The staff character page's edits in a headless Chromium against the website over a real database, the realm's world
 * reading the game's data ({@link WebFixture#gameData}): an Admin turns the page to its editing mode, which moves
 * nothing; clicks a skill's level, which turns into a field where the number was, its size, focused with the number
 * selected, nothing moved, stages a new level with Enter, saves it from its before and after and sees it made; spawns
 * coins found by id from an empty inventory slot; clicks the stack's cell and sets its amount lower; sets the fatigue
 * where it is shown; sets a picked skill's whole experience on its Total xp line, by a click and from the keyboard; each
 * written once to the stored character. A draft of two edits shows each in place and is saved as one; one refused for a
 * change behind it keeps the draft, naming the change, and saves once that change is taken out. The paper doll stays as
 * it was in the editing mode, a worn item's slot clicked opening its amount over the slot; an inventory and a bank stack
 * open from the keyboard, Escape giving the focus back to the cell. The quests' stages and the cache's values are edited
 * where they are shown too, a save leaving an open field as it was. A Moderator's page offers the tile and fatigue alone.
 * The editing mode fits a phone's width. Run by {@code :web:browserTest}; each step's capture is in
 * {@code web/build/browser/}.
 */
@Tag("browser")
class StaffEditBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser"));
    private static final int COINS = 10;
    /** Waits until the page has gone a second without a layout shift: done loading what it shows. */
    private static final String SETTLED = "new Promise(r => { let last = performance.now();"
            + " const o = new PerformanceObserver(() => { last = performance.now(); }); o.observe({type: 'layout-shift', buffered: true});"
            + " const tick = () => performance.now() - last > 1000 ? (o.disconnect(), r(true)) : setTimeout(tick, 100); tick(); })";
    /**
     * The page's layout shifts from here on (the Layout Instability API's), summed in {@code window.__shift}, what moved
     * in {@code window.__moved}.
     */
    private static final String WATCH_SHIFTS = "(() => { window.__shift = 0; window.__moved = []; window.__watch?.disconnect();"
            + " window.__watch = new PerformanceObserver(l => { for (const e of l.getEntries()) { window.__shift += e.value;"
            + " for (const s of e.sources) window.__moved.push((s.node?.parentElement?.className ?? '') + ' ' + (s.node?.textContent ?? '').slice(0, 40)"
            + " + ' ' + JSON.stringify(s.previousRect) + ' -> ' + JSON.stringify(s.currentRect)); } });"
            + " window.__watch.observe({type: 'layout-shift'}); })()";
    /** Attack's current level in the stats panel: the rect of its digits, them, and its "current/max". */
    private static final String ATTACK_LEVEL = "(() => { const t = document.querySelector('.stats-skill b').firstChild;"
            + " const r = document.createRange(); r.setStart(t, 0); r.setEnd(t, t.length);"
            + " const b = r.getBoundingClientRect(); return [b.x, b.y, b.width, b.height, t.data, t.parentElement.textContent]; })()";
    /** The Total xp line under the stats panel's grid. */
    private static final String TOTAL_XP = "[...document.querySelectorAll('.stats-overall span')].find(s => s.textContent.startsWith('Total xp:'))";
    private static final String FIELD = "(() => { const i = document.activeElement;"
            + " if (!i?.matches('.st-inplace-field')) return null; const b = i.getBoundingClientRect();"
            + " return [b.x, b.y, b.width, b.height, i.value, i.selectionStart === 0 && i.selectionEnd === i.value.length]; })()";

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

    /** Wren as stored, as a login reads it. */
    private CharacterRow stored() throws Exception {
        long id = Long.parseLong(f.query("SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren'")
                .getFirst());
        var db = f.operator.deployment().db();
        CacheKeys keys = new CacheKeys(db);
        return db.snapshot(c -> PgCharacterStore.readStored(c, id, keys)).row();
    }

    /** The stored coins of Wren's inventory, as a login reads them. */
    private int storedCoins() throws Exception {
        int n = 0;
        for (CharacterRow.Slot s : stored().inventory()) {
            if (s.id() == COINS) {
                n += s.amount();
            }
        }
        return n;
    }

    /** Wren's stored experience in {@code skill}, in quarter points. */
    private long storedXp(int skill) throws Exception {
        return Long.parseLong(f.query("SELECT ch.skill_xp[" + (skill + 1) + "] FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                + " WHERE a.username = 'Wren'").getFirst());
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
        browser.waitFor("document.querySelector('.st-facts .st-inplace-num.on') != null");
        assertEquals(2, browser.eval("document.querySelectorAll('.st-facts .st-inplace-num.on').length").asInt(),
                "the tile and the fatigue");
        assertFalse(browser.eval("document.querySelector('.st-edit-stats, .st-grid-edit.on, .st-doll-edit.on') != null").asBoolean(),
                "no items or stats for a Moderator");
        assertEquals(200, browser.eval("fetch('/api/auth/logout', {method: 'POST', headers: {'Content-Type': 'application/json'},"
                + " body: '{}'}).then(r => r.status)").asInt());

        f.signIn(browser, site, "Heron", "/staff/c/radium/Wren");
        browser.waitFor("document.querySelector('.st-who h1')?.textContent === 'Wren' && document.querySelector('.stats-panel') != null");
        browser.eval(SETTLED);
        browser.eval(WATCH_SHIFTS);
        browser.eval("[...document.querySelectorAll('.st-who button')].find(b => b.textContent === 'Edit').click()");
        browser.waitFor("document.querySelector('.st-edit-stats .stats-panel') != null");
        assertStill("the editing mode keeps the page as it was");

        // Attack's level clicked: a field where the number is, its size, focused with the number selected. The pointer
        // over it first shows Attack's lines under the panel, as it does outside the editing mode.
        JsonNode level = browser.eval(ATTACK_LEVEL);
        double x = level.get(0).asDouble() + level.get(2).asDouble() / 2;
        double y = level.get(1).asDouble() + level.get(3).asDouble() / 2;
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", x, "y", y));
        browser.waitFor("document.querySelector('.stats-overall .stats-heading')?.textContent === 'Attack skill'");
        browser.eval(SETTLED);
        browser.eval(WATCH_SHIFTS);
        clickAt(x, y);
        browser.waitFor(FIELD + " != null");
        JsonNode field = browser.eval(FIELD);
        for (int i = 0; i < 4; i++) {
            assertEquals(level.get(i).asDouble(), field.get(i).asDouble(), 0.5, "the field over the number, side " + i);
        }
        assertEquals(level.get(4).asString(), field.get(4).asString(), "the level in it");
        assertTrue(field.get(5).asBoolean(), "the level selected");
        assertStill("nothing moved");
        browser.screenshot(SHOTS.resolve("staff-edit-stats.png"));
        assertEquals(level.get(4).asString(), browser.eval(ATTACK_LEVEL).get(4).asString(), "the panel as it was");
        assertEquals("Attack skill", browser.eval("document.querySelector('.stats-overall .stats-heading').textContent").asString(),
                "Attack's lines kept");
        // Escape drops it; Enter stages the new level.
        key("Escape");
        browser.waitFor(FIELD + " == null");
        assertTrue(browser.eval("document.querySelector('.st-editbar') == null").asBoolean(), "nothing staged");
        clickAt(x, y);
        browser.waitFor(FIELD + " != null");
        int raised = level.get(4).asInt() + 1;
        browser.send("Input.insertText", Map.of("text", String.valueOf(raised)));
        key("Enter");
        String before = level.get(5).asString();
        String staged = before + " → " + raised + before.substring(before.indexOf('/'));
        browser.waitFor("document.querySelector('.st-editbar')?.textContent.includes('" + staged + "')");
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        browser.waitFor("document.querySelector('.stats-skill b')?.textContent.startsWith('" + raised + "/')");

        // Attack's Total xp under the grid: picked, its line's number clicked is a field holding the whole experience;
        // Enter stages a new one, stored as quarter points with the levels it reaches, the boost kept.
        // The line where it is now: the outcome's bar above the panels has moved it down.
        JsonNode attack = rect("document.querySelector('.stats-skill')");
        double lineLeft = attack.get(0).asDouble();
        y = attack.get(1).asDouble() + attack.get(3).asDouble() / 2;
        clickAt(lineLeft + 2, y);
        browser.waitFor("document.querySelector('.stats-skill')?.getAttribute('aria-pressed') === 'true'");
        long xp = storedXp(0) / 4;
        browser.waitFor(TOTAL_XP + "?.textContent === 'Total xp: " + String.format(java.util.Locale.ROOT, "%,d", xp) + "'");
        clickOn(TOTAL_XP);
        browser.waitFor(FIELD + "?.[4] === '" + xp + "'");
        assertTrue(browser.eval(FIELD).get(5).asBoolean(), "the experience selected");
        browser.screenshot(SHOTS.resolve("staff-edit-xp.png"));
        browser.send("Input.insertText", Map.of("text", "13034431"));
        key("Enter");
        browser.waitFor("document.querySelector('.st-editbar')?.textContent.includes('attack xp')"
                + " && document.querySelector('.st-editbar').textContent.includes('→ 13,034,431')");
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        int max = Integer.parseInt(before.substring(before.indexOf('/') + 1));
        browser.waitFor("document.querySelector('.stats-skill b')?.textContent === '" + (raised + 99 - max) + "/99'");
        assertEquals(52_137_724L, storedXp(0), "whole experience stored as quarter points");
        // From the keyboard: Enter on the picked skill's Total xp line, Escape dropping it.
        browser.waitFor(TOTAL_XP + "?.textContent === 'Total xp: 13,034,431'");
        browser.eval(TOTAL_XP + ".focus()");
        key("Enter");
        browser.waitFor(FIELD + "?.[4] === '13034431'");
        key("Escape");
        browser.waitFor(FIELD + " == null");
        attack = rect("document.querySelector('.stats-skill')");
        clickAt(lineLeft + 2, attack.get(1).asDouble() + attack.get(3).asDouble() / 2);
        browser.waitFor("document.querySelector('.stats-skill')?.getAttribute('aria-pressed') === 'false'");

        // A spawn from an empty slot: coins found by id, an amount, confirmed from its before and after.
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(b => b.textContent === 'Inventory').click()");
        clickOn("document.querySelector('.cd-pane.on .slot-grid .slot.slot-none')");
        browser.waitFor("document.activeElement?.matches('.st-inplace-spawn .st-spawn-find input')");
        // Coins found by their id.
        browser.send("Input.insertText", Map.of("text", "10"));
        String coinsMatch = "[...document.querySelectorAll('.st-match')].find(m => m.querySelector('.num')?.textContent === '10')";
        browser.waitFor(coinsMatch + " != null");
        browser.eval(coinsMatch + ".click()");
        type(".st-inplace-spawn .st-num-field input", "1000");
        click(".st-inplace-spawn button", "Spawn");
        browser.waitFor("document.querySelector('.st-editbar')?.textContent.includes('+1,000')");
        browser.screenshot(SHOTS.resolve("staff-edit-confirm.png"));
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        browser.screenshot(SHOTS.resolve("staff-edit-applied.png"));
        assertEquals(coins + 1000, storedCoins(), "made once on the stored character");

        // The stack's cell clicked: its amount over the cell, set lower with Enter.
        int now = coins + 1000;
        String coinsCell = "[...document.querySelectorAll('.cd-pane.on .slot-grid .slot')].find(c => c.dataset.tip === 'Coins "
                + String.format(java.util.Locale.ROOT, "%,d", now) + "')";
        browser.waitFor(coinsCell + " != null");
        browser.eval(SETTLED);
        browser.eval(WATCH_SHIFTS);
        clickOn(coinsCell);
        browser.waitFor(FIELD + "?.[4] === '" + now + "'");
        assertTrue(browser.eval(FIELD).get(5).asBoolean(), "the amount selected");
        assertTrue(browser.eval("document.querySelector('.st-inplace-menu') != null").asBoolean(), "its ops under it");
        assertStill("nothing moved");
        browser.send("Input.insertText", Map.of("text", "400"));
        key("Enter");
        browser.waitFor("document.querySelector('.st-editbar')?.textContent.includes('Save')");
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        assertEquals(400, storedCoins(), "set to 400");
        browser.waitFor("[...document.querySelectorAll('.cd-pane.on .slot-grid .slot')].some(c => c.dataset.tip === 'Coins 400')");
        assertEquals("4", f.query("SELECT count(*) FROM staff_actions WHERE action = 'staff_edit'").getFirst(), "a staff row each");

        // The fatigue, where the facts show it.
        clickOn("document.querySelector('.st-facts .st-inplace-num.on[aria-label^=Fatigue] > span')");
        browser.waitFor(FIELD + " != null");
        browser.send("Input.insertText", Map.of("text", "50"));
        key("Enter");
        browser.waitFor("document.querySelector('.st-editbar')?.textContent.includes('50%')");
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        assertEquals("75000", storedFatigue());
        browser.screenshot(SHOTS.resolve("staff-edit-desktop.png"));

        // The paper doll in the editing mode: as it was, its slots where they were.
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(b => b.textContent === 'Equipment').click()");
        String worn = "document.querySelector('.cd-pane.on .insp-equipment .slot:not(.empty)')";
        browser.waitFor(worn + " != null");
        toggleEdit();
        browser.waitFor("document.querySelector('.st-doll-edit.on') == null");
        browser.eval(SETTLED);
        JsonNode slot = rect(worn);
        String wornSlot = browser.eval(worn + ".dataset.slot").asString();
        browser.eval(WATCH_SHIFTS);
        toggleEdit();
        browser.waitFor("document.querySelector('.st-doll-edit.on .insp-equipment button.slot') != null");
        assertStill("the doll as it was");
        for (int i = 0; i < 4; i++) {
            assertEquals(slot.get(i).asDouble(), rect(worn).get(i).asDouble(), 0.01, "the slot where it was, side " + i);
        }
        // A worn item's slot clicked: its amount over the slot's top, its ops under it.
        clickOn(worn);
        browser.waitFor(FIELD + " != null");
        JsonNode over = browser.eval(FIELD);
        assertEquals(slot.get(0).asDouble(), over.get(0).asDouble(), 0.5, "the field from the slot's left");
        assertEquals(slot.get(1).asDouble(), over.get(1).asDouble(), 0.5, "the field at the slot's top");
        assertTrue(over.get(5).asBoolean(), "the amount selected");
        assertTrue(browser.eval("document.querySelector('.st-doll-edit .st-inplace-menu') != null").asBoolean(), "its ops");
        assertStill("nothing moved");
        browser.screenshot(SHOTS.resolve("staff-edit-doll.png"));
        key("Escape");
        browser.waitFor(FIELD + " == null");
        assertEquals(wornSlot, browser.eval("document.activeElement?.closest('.insp-equipment')"
                + " && document.activeElement.dataset.slot").asString(), "the focus back on the slot");

        // An inventory stack opened from the keyboard: Enter on its cell, Escape back to the cell.
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(b => b.textContent === 'Inventory').click()");
        browser.waitFor(coinsCell400() + " != null");
        browser.eval(SETTLED);
        browser.eval(WATCH_SHIFTS);
        browser.eval(coinsCell400() + ".focus()");
        press("Enter", "\r", 13);
        browser.waitFor(FIELD + "?.[4] === '400'");
        assertStill("nothing moved");
        browser.screenshot(SHOTS.resolve("staff-edit-keyboard.png"));
        key("Escape");
        browser.waitFor(FIELD + " == null");
        assertTrue(browser.eval("document.activeElement === " + coinsCell400()).asBoolean(), "the focus back on the cell");

        // A bank stack, the same with Space.
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(b => b.textContent === 'Bank').click()");
        String banked = "document.querySelector('.cd-pane.on .slot-grid .slot[data-slot]')";
        browser.waitFor(banked + " != null");
        String bankedAmount = browser.eval(banked + ".dataset.tip.replace(/^.* /, '').replaceAll(',', '')").asString();
        browser.eval(banked + ".focus()");
        press(" ", " ", 32);
        browser.waitFor(FIELD + "?.[4] === '" + bankedAmount + "'");
        key("Escape");
        browser.waitFor(FIELD + " == null");
        assertTrue(browser.eval("document.activeElement === " + banked).asBoolean(), "the focus back on the bank cell");

        // A draft of two edits, each shown in place before it is saved, the second made on what the first left: the fatigue,
        // then the coins set lower; saved as one, both made, one staff row.
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(b => b.textContent === 'Inventory').click()");
        String fatigue = "document.querySelector('.st-facts .st-inplace-num.on[aria-label^=Fatigue] > span')";
        stageTyped(fatigue, "30");
        browser.waitFor(fatigue + "?.textContent === '30'");
        stageTyped(coinsCell400(), "250");
        browser.waitFor(coinsCell(250) + " != null");
        assertEquals(2, browser.eval(DRAFTS + ".length").asInt(), "two changes listed");
        assertEquals(400, storedCoins(), "nothing made before the save");
        browser.screenshot(SHOTS.resolve("staff-edit-draft.png"));
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        assertEquals(250, storedCoins());
        assertEquals("45000", storedFatigue());
        assertEquals("6", f.query("SELECT count(*) FROM staff_actions WHERE action = 'staff_edit'").getFirst(), "one staff row for the draft");
        browser.waitFor(coinsCell(250) + " != null && " + fatigue + "?.textContent === '30'");

        // The stored coins changed behind the draft: its save refused whole, the change named and the draft kept; the
        // change taken out, the rest saved.
        stageTyped(fatigue, "60");
        stageTyped(coinsCell(250), "200");
        assertEquals("applied", browser.eval("fetch('/api/staff/characters/radium/Wren/edits', {method: 'POST', headers: {'Content-Type':"
                + " 'application/json'}, body: JSON.stringify({id: crypto.randomUUID(), edit: {kind: 'spawn', to: 'inventory', item: " + COINS
                + ", noted: false, amount: 5}})}).then(r => r.json()).then(o => o.status)").asString());
        assertEquals(255, storedCoins());
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .st-gave')?.textContent.includes('no longer holds')");
        assertEquals(2, browser.eval(DRAFTS + ".length").asInt(), "the draft kept");
        assertTrue(browser.eval(DRAFTS + "[1].classList.contains('st-refused')").asBoolean(), "the refused change marked");
        assertEquals("45000", storedFatigue(), "nothing made");
        browser.screenshot(SHOTS.resolve("staff-edit-refused.png"));
        browser.eval(DRAFTS + "[1].querySelector('button').click()");
        browser.waitFor(DRAFTS + ".length === 1");
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        assertEquals("90000", storedFatigue());
        assertEquals(255, storedCoins());

        browser.viewport(390, 844, true);
        browser.navigate(site + "/staff/c/radium/Wren");
        browser.waitFor("document.querySelector('.st-who h1')?.textContent === 'Wren' && document.querySelector('.stats-panel') != null");
        browser.eval("[...document.querySelectorAll('.st-who button')].find(b => b.textContent === 'Edit').click()");
        browser.eval("[...document.querySelectorAll('.cd-tab')].find(b => b.textContent === 'Inventory').click()");
        String stack = "document.querySelector('.cd-pane.on .slot-grid .slot:not(.slot-none)')";
        browser.waitFor(stack + " != null");
        browser.eval(stack + ".scrollIntoView({block: 'center'})");
        clickOn(stack);
        browser.waitFor("document.querySelector('.st-inplace-menu') != null");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        browser.screenshot(SHOTS.resolve("staff-edit-phone.png"));
        click(".st-inplace-menu button", "To bank");
        browser.waitFor("document.querySelector('.st-editbar')?.textContent.includes('Save')");
        browser.eval("document.querySelector('.st-editbar').scrollIntoView({block: 'start'})");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        browser.screenshot(SHOTS.resolve("staff-edit-phone-confirm.png"));
    }

    /** The first quest's stage in the quests' table, as the editing mode shows it. */
    private static final String STAGE = "document.querySelector('.st-row.st-quests .st-inplace-num.on')";
    /** The open value's ops under it. */
    private static final String OPS = "[...document.querySelectorAll('.st-rows-edit .st-inplace-menu button')].map(b => b.textContent).join()";
    /** The cache entry {@code lab_note}'s value. */
    private static final String NOTE = "[...document.querySelectorAll('.st-row.st-cache')].find(r => r.firstElementChild?.textContent === 'lab_note')"
            + "?.querySelector('.st-inplace-num.on')";

    /**
     * The quests' stages and the cache's values edited where they are shown, as the stats are: a value clicked is a field
     * over it, its ops in a menu under it, nothing moved; Enter stages it and gives the focus back to the value. A save
     * made while a value is open leaves the field, its text and its focus as they were, and the values shown never go back
     * to what they were before it while the page reloads. A new key, its type and value are a row of the table, Enter
     * staging it and clearing the row for the next.
     */
    @Test
    void anAdminEditsTheQuestsAndTheCacheWhereTheyAreShown() throws Exception {
        f = WebFixture.gameData(dir);
        StaffEndpointsTest.character(f, "Wren");
        f.operator.accounts().create("Heron", WebFixture.PASSWORD, "10.3.3.3");
        f.operator.accounts().setGroup("Heron", "Admin", false);
        f.start();
        site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        f.signIn(browser, site, "Heron", "/staff/c/radium/Wren");
        browser.waitFor("document.querySelector('.st-who h1')?.textContent === 'Wren' && document.querySelector('.stats-panel') != null");
        toggleEdit();
        browser.waitFor(STAGE + " != null");
        String quest = browser.eval("document.querySelector('.st-row.st-quests > span').textContent").asString();
        int id = browser.eval("fetch('/api/staff/characters/radium/Wren').then(r => r.json())"
                + ".then(p => p.questList.find(q => q.name === " + WebFixture.MAPPER.writeValueAsString(quest) + ").quest)").asInt();
        int was = stored().quests().getOrDefault(id, 0);
        browser.eval(STAGE + ".scrollIntoView({block: 'center'})");
        browser.eval(SETTLED);
        browser.eval(WATCH_SHIFTS);

        // The stage clicked: a field over it holding the stage, Complete and Reset under it.
        JsonNode shown = rect(STAGE);
        clickOn(STAGE);
        browser.waitFor(FIELD + " != null");
        JsonNode field = browser.eval(FIELD);
        assertEquals(shown.get(1).asDouble(), field.get(1).asDouble(), 0.5, "the field at the stage's top");
        assertEquals(shown.get(3).asDouble(), field.get(3).asDouble(), 0.5, "the stage's height");
        assertEquals(String.valueOf(was), field.get(4).asString(), "the stage in it");
        assertTrue(field.get(5).asBoolean(), "the stage selected");
        assertEquals("Complete,Reset", browser.eval(OPS).asString());
        assertStill("nothing moved");
        browser.screenshot(SHOTS.resolve("staff-edit-quest.png"));
        browser.send("Input.insertText", Map.of("text", "2"));
        key("Enter");
        browser.waitFor(DRAFTS + ".length === 1");
        browser.waitFor(STAGE + ".textContent === 'stage 2'");
        assertTrue(browser.eval("document.activeElement === " + STAGE).asBoolean(), "the focus back on the stage");
        assertEquals(shown.get(1).asDouble(), rect(STAGE).get(1).asDouble(), 0.01, "the draft's bar, at the foot, moved nothing");

        // Opened again and typed over, then saved: the field keeps its text and focus, the stage never goes back.
        clickOn(STAGE);
        browser.waitFor(FIELD + "?.[4] === '2'");
        browser.send("Input.insertText", Map.of("text", "4"));
        browser.eval("(() => { const el = " + STAGE + "; window.__stages = [];"
                + " new MutationObserver(() => window.__stages.push(el.textContent)).observe(el, {subtree: true, childList: true, characterData: true});"
                + " window.__loads = () => performance.getEntriesByType('resource').filter(e => e.name.endsWith('/api/staff/characters/radium/Wren')).length;"
                + " window.__loaded = window.__loads(); })()");
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        browser.waitFor("window.__loads() > window.__loaded");
        browser.eval(SETTLED);
        assertEquals(2, stored().quests().get(id), "made");
        field = browser.eval(FIELD);
        assertEquals("4", field.get(4).asString(), "the field and its text kept, focused");
        assertEquals("[]", browser.eval("JSON.stringify(window.__stages.filter(t => t !== 'stage 2'))").asString(),
                "the stage shown never went back");
        key("Escape");
        browser.waitFor(FIELD + " == null");
        assertEquals("stage 2", browser.eval(STAGE + ".textContent").asString());

        // Complete, from the menu under it: staged at once.
        clickOn(STAGE);
        browser.waitFor(OPS + " === 'Complete,Reset'");
        click(".st-rows-edit .st-inplace-menu button", "Complete");
        browser.waitFor(DRAFTS + ".length === 1 && " + STAGE + ".textContent === 'done'");
        click(".st-editbar button", "Discard");
        browser.waitFor(STAGE + ".textContent === 'stage 2'");

        // A new key: a row of the cache's table, Enter staging it and clearing the row, the focus back on its key.
        browser.eval("[...document.querySelectorAll('.st-tabs button')].find(b => b.textContent === 'Cache').click()");
        browser.waitFor("document.querySelector('.st-cache-new input[aria-label=Key]') != null");
        browser.eval("document.querySelector('.st-cache-new input[aria-label=Key]').focus()");
        browser.send("Input.insertText", Map.of("text", "lab_note"));
        browser.eval("document.querySelector('.st-cache-new input[aria-label=Value]').focus()");
        browser.send("Input.insertText", Map.of("text", "7"));
        browser.screenshot(SHOTS.resolve("staff-edit-cache-new.png"));
        key("Enter");
        browser.waitFor(DRAFTS + ".length === 1 && " + NOTE + "?.textContent === '7'");
        assertTrue(browser.eval("document.activeElement?.matches('.st-cache-new input[aria-label=Key]')"
                + " && [...document.querySelectorAll('.st-cache-new input')].every(i => i.value === '')").asBoolean(),
                "the row cleared, the focus on its key");

        // Its value clicked: a field over it, Delete under it; Enter stages the new value.
        browser.eval(NOTE + ".scrollIntoView({block: 'center'})");
        browser.eval(SETTLED);
        browser.eval(WATCH_SHIFTS);
        clickOn(NOTE);
        browser.waitFor(FIELD + "?.[4] === '7'");
        assertEquals("Delete", browser.eval(OPS).asString());
        assertStill("nothing moved");
        browser.screenshot(SHOTS.resolve("staff-edit-cache.png"));
        browser.send("Input.insertText", Map.of("text", "8"));
        key("Enter");
        browser.waitFor(DRAFTS + ".length === 2 && " + NOTE + "?.textContent === '8'");
        browser.screenshot(SHOTS.resolve("staff-edit-cache-draft.png"));
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        assertEquals(8, stored().cache().get("lab_note"), "set, as an int");

        clickOn(NOTE);
        browser.waitFor(OPS + " === 'Delete'");
        click(".st-rows-edit .st-inplace-menu button", "Delete");
        browser.waitFor(DRAFTS + ".length === 1 && " + NOTE + " == null");
        click(".st-editbar button", "Save");
        browser.waitFor("document.querySelector('.st-editbar .good')?.textContent === 'applied'");
        assertFalse(stored().cache().containsKey("lab_note"), "deleted");
    }

    /** The inventory's coins cell, once the coins are 400. */
    private static String coinsCell400() {
        return coinsCell(400);
    }

    /** The inventory's coins cell while it holds {@code n}. */
    private static String coinsCell(int n) {
        return "[...document.querySelectorAll('.cd-pane.on .slot-grid .slot')].find(c => c.dataset.tip === 'Coins "
                + String.format(java.util.Locale.ROOT, "%,d", n) + "')";
    }

    /** The draft's changes listed in the edit bar. */
    private static final String DRAFTS = "[...document.querySelectorAll('.st-drafts li')]";

    /** Wren's stored fatigue. */
    private String storedFatigue() throws Exception {
        return f.query("SELECT ch.fatigue FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE a.username = 'Wren'").getFirst();
    }

    /** The value {@code element} shows clicked open and {@code text} typed over it with Enter: a change added to the draft. */
    private void stageTyped(String element, String text) throws Exception {
        int drafts = browser.eval(DRAFTS + ".length").asInt();
        clickOn(element);
        browser.waitFor(FIELD + " != null");
        browser.send("Input.insertText", Map.of("text", text));
        key("Enter");
        browser.waitFor(DRAFTS + ".length === " + (drafts + 1));
    }

    /** The page's Edit button pressed, turning the editing mode on or off. */
    private void toggleEdit() throws Exception {
        browser.eval("[...document.querySelectorAll('.st-who button')].find(b => b.textContent === 'Edit').click()");
    }

    /** The box of the element {@code element} evaluates to: x, y, width and height. */
    private JsonNode rect(String element) throws Exception {
        return browser.eval("(() => { const b = (" + element + ").getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; })()");
    }

    /** {@code key} pressed and released as a keyboard does, typing {@code text}: a focused button takes it as a click. */
    private void press(String key, String text, int code) throws Exception {
        browser.send("Input.dispatchKeyEvent", Map.of("type", "keyDown", "key", key, "code", key.equals(" ") ? "Space" : key,
                "text", text, "windowsVirtualKeyCode", code));
        browser.send("Input.dispatchKeyEvent", Map.of("type", "keyUp", "key", key, "code", key.equals(" ") ? "Space" : key,
                "windowsVirtualKeyCode", code));
    }

    /** No layout shift since {@link #WATCH_SHIFTS}. */
    private void assertStill(String what) throws Exception {
        assertEquals(0.0, browser.eval("window.__shift").asDouble(), () -> {
            try {
                return what + ": " + browser.eval("window.__moved");
            } catch (Exception e) {
                return what;
            }
        });
    }

    /** A press and release of the mouse at {@code (x, y)} in the viewport. */
    private void clickAt(double x, double y) throws Exception {
        for (String type : new String[] {"mousePressed", "mouseReleased"}) {
            browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", x, "y", y, "button", "left", "clickCount", 1));
        }
    }

    /** A press and release of the mouse at the middle of the element {@code element} evaluates to. */
    private void clickOn(String element) throws Exception {
        browser.waitFor(element + " != null");
        JsonNode r = browser.eval("(() => { const b = (" + element + ").getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()");
        clickAt(r.get(0).asDouble(), r.get(1).asDouble());
    }

    private void key(String key) throws Exception {
        for (String type : new String[] {"keyDown", "keyUp"}) {
            browser.send("Input.dispatchKeyEvent", Map.of("type", type, "key", key, "code", key,
                    "windowsVirtualKeyCode", key.equals("Enter") ? 13 : 27));
        }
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
