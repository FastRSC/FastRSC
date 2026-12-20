package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The bot lab's page ({@code /lab/bots}) in a headless Chromium, over both its realms' real bakes with the lab's world in
 * them ({@link WebFixture#labBakes}): at 1920×1080, 1440×900, 1366×768 and 1200×800, in each realm and with each of
 * the character panel's tabs open, the page fills the window and never scrolls as a whole, the character panel is the
 * game's sidebar's width, the tab strip fits, the inventory's 30 slots are all in its pane with nothing to scroll, and
 * only a long tab scrolls, in its own pane. The files' tree makes and renames a script, opens one that Run runs, marks
 * scripts and library files, holds the lab's own files read-only, and sits beside the editor in the script's column,
 * only its list scrolling; the editor's tabs are kept; folded away, as the page remembers across a reload, the editor
 * takes its place. At each size, the tree shown or not, the editor shows 80 columns of its code beside its gutter, and
 * the world view keeps its size. The world view's menu, the run paused, kills an NPC (its spawn's ghost then drawn) and
 * spawns it again, teleports the bot, spawns an NPC picked by name (killed, no ghost), and kills the bot or sends it a
 * mugger; a drag lets go of the bot until Recenter. A tick's column in the CPU strip, hovered, says what it took;
 * clicked, the script's variables and the strip's numbers are that tick's, running or paused, until Live, Esc or a
 * second click; replayed to, the world is a replay's at that tick, which steps on as the run did and continues as the
 * run, or goes back to it. A "no route" is logged once with a hint, which opens the Route panel's routes on the
 * bot's state at its tick, saying what the best route lacks, until Live. Run by {@code :web:browserTest}; each step's
 * capture is in {@code web/build/browser/lab/}.
 */
@Tag("browser")
class LabPageBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("lab");
    private static final int[][] SIZES = {{1920, 1080}, {1440, 900}, {1366, 768}, {1200, 800}};
    /** How long the lab's world may take to boot and log its bot in, from the realm's bake. */
    private static final long BOOT_MS = 180_000;
    private static final String TABS = "[...document.querySelectorAll('.bl-char [role=tab]')]";
    /**
     * What the page's layout comes to: the document's scroll size and the window's; the character's width, the tab
     * strip's overflow and how far the open tab's pane reaches past its width; the inventory's grid, its slots, how far its
     * last row reaches past its pane and how much it scrolls; and the elements in the character's column that scroll,
     * with whether any is inside another.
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
                charWidth: Math.round(document.querySelector('.bl-char').getBoundingClientRect().width),
                stripOver: strip.scrollWidth - strip.clientWidth,
                paneOverX: (p => p.scrollWidth - p.clientWidth)(document.querySelector('.bl-char .cd-pane.on')),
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
                    check(failures, l.path("charWidth").asInt() == 250, at + ": the character panel is 250px wide: " + l);
                    check(failures, l.path("stripOver").asInt() <= 0, at + ": the tabs overflow their strip: " + l);
                    check(failures, l.path("paneOverX").asInt() <= 0, at + ": the tab is wider than its pane: " + l);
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

    /**
     * The window sizes the tree is laid out at, each with the world view's least width and height in pixels, the tree
     * shown. The editor's column is counted in characters of its font, so the view's size depends on the machine's
     * monospace face: these leave room for one of 0.6em, a 13px character 7.8px wide; with Consolas (0.55em) the view is
     * 722×708, 540×382, 473×250 and 308×282 beside the tree.
     */
    private static final int[][] TREE_SIZES = {{1920, 1080, 640, 660}, {1440, 900, 460, 360},
            {1366, 768, 400, 230}, {1200, 800, 240, 240}};

    /**
     * The files' tree: whether it shows, where it is, the page's and the tree's scrollers; the editor's width, and what
     * 80 characters of its code take with its gutter and its scrollbar; the world view's size.
     */
    private static final String TREE_LAYOUT = """
            (() => {
              const se = document.scrollingElement;
              const scrolls = e => { const s = getComputedStyle(e); return /(auto|scroll)/.test(s.overflowY + s.overflowX)
                  && (e.scrollHeight > e.clientHeight + 1 || e.scrollWidth > e.clientWidth + 1) && e.getClientRects().length > 0; };
              const box = s => document.querySelector(s).getBoundingClientRect();
              const prog = box('.bl-prog'), tree = box('.bl-tree'), code = box('.bl-code');
              const line = document.createElement('span');
              line.textContent = 'x'.repeat(80);
              line.style.position = 'absolute';
              document.querySelector('.bl-monaco .view-lines').append(line);
              const eighty = line.getBoundingClientRect().width;
              line.remove();
              return {
                scrollHeight: se.scrollHeight, innerHeight, scrollWidth: se.scrollWidth, innerWidth,
                shown: document.querySelector('.bl-tree').getClientRects().length > 0,
                scrollers: [...document.querySelectorAll('.bl-tree, .bl-tree *')].filter(scrolls).map(e => e.className.toString()),
                inColumn: tree.left >= prog.left - 0.5 && tree.right <= code.left && tree.bottom <= prog.bottom + 0.5
                    && code.right <= prog.right + 0.5,
                fills: Math.abs(code.left - prog.left) <= 0.5 && Math.abs(code.right - prog.right) <= 0.5,
                editorWidth: box('.bl-monaco .monaco-editor').width,
                eightyWidth: eighty + box('.bl-monaco .margin').width + box('.bl-monaco .scrollbar.vertical').width,
                mapWidth: Math.round(box('.bl-map').width),
                mapHeight: Math.round(box('.bl-map').height),
              };
            })()""";
    private static final String TOGGLE =
            "[...document.querySelectorAll('.bl-head button')].find(b => b.textContent.trim() === 'Files')";

    private static String row(String path) {
        return "document.querySelector('.bl-tree-row[data-path=\"" + path + "\"]')";
    }

    private static String button(String label) {
        return "[...document.querySelectorAll('.bl-tree button')].find(b => b.textContent.trim() === '" + label + "')";
    }

    /** Types {@code name} into the tree's name field, and Enter. */
    private void name(String name) throws Exception {
        browser.waitFor("document.querySelector('.bl-tree-input') === document.activeElement");
        browser.type(".bl-tree-input", name);
        browser.eval("document.querySelector('.bl-tree-input').dispatchEvent("
                + "new KeyboardEvent('keydown', {key: 'Enter', bubbles: true}))");
    }

    @Test
    void theTreeMakesRenamesAndRunsAScriptAndScrollsAlone() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null && document.querySelector('.bl-tree-row.running') != null");
        // More files than the tree's height, in a folder of their own.
        browser.eval("for (let i = 10; i < 50; i++) localStorage.setItem('fastrsc.lab.file:many/file' + i + '.ts', '');");
        browser.navigate(page);
        await(row("many/file49.ts") + " != null && document.querySelector('.bl-tree-row.running') != null");

        browser.click(button("+ File") + ".click()");
        name("walker");
        browser.waitFor(row("walker.ts") + " != null && " + SHOWN + " === 'walker.ts'");
        browser.click(row("walker.ts") + ".click()");
        browser.click(button("Rename") + ".click()");
        name("mover");
        browser.waitFor(row("mover.ts") + " != null && " + row("walker.ts") + " == null");
        browser.screenshot(SHOTS.resolve("tree-made.png"));

        // A click opens a script, and runs nothing; Run runs the file shown.
        browser.click(row("miner.ts") + ".click()");
        browser.waitFor(SHOWN + " === 'miner.ts'");
        assertEquals(true, browser.eval(row("woodcutter.ts") + ".classList.contains('running')").asBoolean(),
                "the script running, once another is opened");
        await("!" + RUN + ".disabled");
        browser.click(RUN + ".click()");
        await(row("miner.ts") + ".classList.contains('running')"
                + " && document.querySelector('.bl-evaltext')?.textContent.startsWith('Ran')");
        browser.screenshot(SHOTS.resolve("tree-running.png"));

        List<String> failures = new ArrayList<>();
        treeLayout(true, failures);

        browser.click(TOGGLE + ".click()");
        browser.waitFor(TOGGLE + ".getAttribute('aria-expanded') === 'false'");
        browser.navigate(page);
        await(TOGGLE + "?.getAttribute('aria-expanded') === 'false' && document.querySelector('.bl-tree-row.running') != null");
        treeLayout(false, failures);

        browser.viewport(1440, 900, false);
        browser.click(TOGGLE + ".click()");
        browser.waitFor(TOGGLE + ".getAttribute('aria-expanded') === 'true'"
                + " && " + row("mover.ts") + "?.getClientRects().length > 0");
        browser.click(row("mover.ts") + ".click()");
        browser.click(button("Delete") + ".click()");
        browser.click("document.querySelector('.bl-tree-danger').click()");
        browser.waitFor(row("mover.ts") + " == null && " + row("miner.ts") + ".classList.contains('running')");
        browser.screenshot(SHOTS.resolve("tree-shown-again.png"));
        assertEquals(List.of(), failures);
    }

    /** At each of {@link #TREE_SIZES}, the tree beside the editor when {@code shown}, else the editor in its place. */
    private void treeLayout(boolean shown, List<String> failures) throws Exception {
        for (int[] size : TREE_SIZES) {
            browser.viewport(size[0], size[1], false);
            browser.eval("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))");
            String name = size[0] + "x" + size[1];
            browser.screenshot(SHOTS.resolve("tree-" + (shown ? "" : "folded-") + name + ".png"));
            String at = (shown ? "the tree at " : "the tree folded at ") + name;
            JsonNode l = browser.eval(TREE_LAYOUT);
            check(failures, l.path("scrollHeight").asInt() <= l.path("innerHeight").asInt()
                    && l.path("scrollWidth").asInt() <= l.path("innerWidth").asInt(), at + ": the page scrolls: " + l);
            check(failures, l.path("shown").asBoolean() == shown, at + ": shown " + shown + ": " + l);
            if (shown) {
                check(failures, l.path("scrollers").size() == 1
                        && l.path("scrollers").get(0).asString().equals("bl-tree-list"), at + ": only the tree's list scrolls: " + l);
                check(failures, l.path("inColumn").asBoolean(), at + ": the tree is in the editor's column, beside it: " + l);
            } else {
                check(failures, l.path("fills").asBoolean(), at + ": the editor fills its column: " + l);
            }
            check(failures, l.path("editorWidth").asDouble() >= l.path("eightyWidth").asDouble(),
                    at + ": the editor shows 80 columns beside its gutter: " + l);
            check(failures, l.path("mapWidth").asInt() >= size[2] && l.path("mapHeight").asInt() >= size[3],
                    at + ": the world view is " + size[2] + "×" + size[3] + "px or more: " + l);
        }
    }

    /** The woodcutter, once a library file's function says so: a script whose library does not compile when broken. */
    private static final String SCRIPT = """
            import {onTick as chop, scriptConfig as woodcutter} from "./woodcutter";
            import {counted} from "./lib/count";

            export const scriptConfig = woodcutter;

            export function onTick(): Action {
                return counted() !== "" ? chop() : idle();
            }
            """;
    private static final String BROKEN = "export function counted(): string { return 1; }";
    private static final String FIXED = "export function counted(): string { return \"1\"; }";
    private static final String RUN = "document.querySelector('.bl-bar .bl-primary')";
    /** The tab shown in the editor. */
    private static final String SHOWN = "document.querySelector('.bl-tab.on')?.dataset.tab";
    private static final String CONFIG = "document.querySelector('[aria-label=\"Run configuration\"]')";
    private static final String STEP = "[...document.querySelectorAll('.bl-bar button')].find(b => b.textContent === 'Step')";
    private static final String STATUS = "document.querySelector('.bl-status').textContent";

    @Test
    void aScriptThatDoesNotCompileStartsTheWorldAndRunsOnceAnEditFixesIt() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:counter.ts', `" + SCRIPT + "`);"
                + " localStorage.setItem('fastrsc.lab.file:lib/count.ts', `" + BROKEN + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'counter.ts');");
        browser.navigate(page);

        // The world, the bot and the character as for any script; the error said as a run's would be, at its file.
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null"
                + " && " + STATUS + ".startsWith('lib/count.ts:1: ')");
        browser.screenshot(SHOTS.resolve("broken-start.png"));
        assertEquals(true, browser.eval(RUN + ".disabled").asBoolean(), "Run, while the script does not compile");

        // Fixed in the editor: the run starts again with the script, and runs.
        typeLibrary(FIXED);
        await("!" + STATUS + ".includes('count.ts:')");
        // Run is off while the file shown is the library file, which is not a script.
        assertEquals(true, browser.eval(RUN + ".disabled").asBoolean(), "Run, the file shown not a script");
        browser.click(tab("counter.ts") + ".querySelector('.bl-tab-name').click()");
        await(SHOWN + " === 'counter.ts' && !" + RUN + ".disabled");
        browser.click(RUN + ".click()");
        await("document.querySelector('.bl-evaltext')?.textContent.startsWith('Ran')");
        browser.screenshot(SHOTS.resolve("broken-fixed.png"));
    }

    /** A library file the bot compiler takes and TypeScript does not: a value that may be null used as a number. */
    private static final String TYPE_BROKEN = "export function counted(): number | null { return 1; }\n"
            + "export function more(): string { return counted() + 1 > 0 ? \"1\" : \"\"; }";
    private static final String TYPE_FIXED = "export function counted(): number | null { return 1; }\n"
            + "export function more(): string { return (counted() ?? 0) + 1 > 0 ? \"1\" : \"\"; }";

    @Test
    void aTypeScriptErrorKeepsRunOffUntilAnEditFixesIt() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:counter.ts', `" + SCRIPT.replace("counted", "more") + "`);"
                + " localStorage.setItem('fastrsc.lab.file:lib/count.ts', `" + TYPE_BROKEN + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'counter.ts');");
        browser.navigate(page);

        // The world as for any script, but TypeScript's error said at its file and line, and nothing runs it.
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null"
                + " && " + STATUS + ".startsWith('lib/count.ts:2: ')");
        browser.screenshot(SHOTS.resolve("type-error.png"));
        assertEquals(true, browser.eval(RUN + ".disabled").asBoolean(), "Run, while TypeScript finds an error");
        assertEquals(true, browser.eval(STEP + ".disabled").asBoolean(), "Step, while TypeScript finds an error");
        // Run on for a script that does not import it, picked to run.
        pick("woodcutter.ts");
        await("!" + RUN + ".disabled");
        pick("");

        // Fixed in the editor: Run on again for the script, shown, and the run runs the fixed text.
        typeLibrary(TYPE_FIXED);
        browser.click(tab("counter.ts") + ".querySelector('.bl-tab-name').click()");
        await(SHOWN + " === 'counter.ts' && !" + RUN + ".disabled && !" + STATUS + ".includes('count.ts:')");
        browser.click(RUN + ".click()");
        await("document.querySelector('.bl-evaltext')?.textContent.startsWith('Ran')");
        browser.screenshot(SHOTS.resolve("type-fixed.png"));
    }

    private static String tab(String name) {
        return "document.querySelector('.bl-tab[data-tab=\"" + name + "\"]')";
    }

    /** The script Run runs picked: {@code ""} for the file shown. */
    private void pick(String script) throws Exception {
        browser.eval("(() => { const s = " + CONFIG + ";"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '" + script + "');"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
        browser.waitFor(CONFIG + ".value === '" + script + "'");
    }

    /** The tabs open, in their order, the one shown marked with a {@code *}. */
    private static final String TABS_OPEN =
            "[...document.querySelectorAll('.bl-tab')].map(t => t.dataset.tab + (t.classList.contains('on') ? '*' : '')).join()";

    @Test
    void aFileOfAnEarlierApiIsUpgradedAsThePageLoadsAndUndoPutsItBack() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        String old = "export const w = () => bot.wallAt(1, 2);";
        String stored = "localStorage.getItem('fastrsc.lab.file:old.ts')";
        // A file without the API's version marked: written before there was one.
        browser.eval("localStorage.setItem('fastrsc.lab.file:old.ts', '" + old + "')");
        browser.navigate(page);
        String notice = "document.querySelector('.bl-upgrade')";
        await(notice + " != null && " + row("old.ts") + " != null");
        assertEquals("Upgraded old.ts: bot.wallAt(…) → bot.wallsAt(…)[0]",
                browser.eval(notice + ".querySelector('span').textContent").asString());
        assertEquals("export const w = () => bot.wallsAt(1, 2)[0];", browser.eval(stored).asString());
        assertTrue(browser.eval("localStorage.getItem('fastrsc.lab.api:old.ts') !== null").asBoolean(), "marked");

        browser.click(notice + ".querySelector('button').click()");
        await(notice + " == null");
        assertEquals(old, browser.eval(stored).asString());
        // Undone, it is the person's to change: not upgraded again.
        browser.navigate(page);
        await(row("old.ts") + " != null");
        assertTrue(browser.eval(notice + " == null").asBoolean(), "upgraded again");
        assertEquals(old, browser.eval(stored).asString());
    }

    @Test
    void theTreeMarksScriptsTheLabsFilesAreReadOnlyAndTheTabsAreKept() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:helpers.ts', 'export const x = 1;')");
        browser.eval("localStorage.setItem('fastrsc.lab.file:lib/deep/more.ts', 'export const y = 2;')");
        browser.eval("localStorage.setItem('fastrsc.lab.file:lib/axes.ts', "
                + "'export const axes: Items = [ItemId.DRAGON_WOODCUTTING_AXE, ItemId.BRONZE_AXE];')");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("woodcutter.ts") + "?.classList.contains('running') && " + row("helpers.ts") + " != null"
                + " && " + row("lib/deep/more.ts") + " != null");

        // Each file's kind; the lab's own files in their folder at the top.
        String kind = ".querySelector('.bl-tree-kind').dataset.kind";
        assertEquals("script", browser.eval(row("woodcutter.ts") + kind).asString());
        assertEquals("lib", browser.eval(row("helpers.ts") + kind).asString());
        assertEquals("lib", browser.eval(row("@fastrsc/library") + kind).asString());
        assertEquals("@fastrsc", browser.eval("document.querySelector('.bl-tree-row').dataset.path").asString());
        // The API's packages are folders of their files, closed until opened.
        for (String pkg : new String[] {"@fastrsc/radium", "@fastrsc/kimchi"}) {
            assertEquals("false", browser.eval(row(pkg) + ".getAttribute('aria-expanded')").asString(), pkg);
            browser.click(row(pkg) + ".click()");
            await(row(pkg + "/defs") + " != null");
        }
        for (String file : new String[] {
            "@fastrsc/radium/bot.d.ts", "@fastrsc/radium/language.d.ts", "@fastrsc/radium/config.d.ts",
            "@fastrsc/kimchi/kimchi.d.ts",
        }) {
            assertEquals("api", browser.eval(row(file) + kind).asString(), file);
        }
        assertEquals(true, browser.eval(row("@fastrsc/radium/defs/items.d.ts") + " == null").asBoolean(),
                "the defs, their folder closed");
        browser.click(row("@fastrsc/radium/defs") + ".click()");
        await(row("@fastrsc/radium/defs/items.d.ts") + " != null");
        assertEquals("api", browser.eval(row("@fastrsc/radium/defs/items.d.ts") + kind).asString());

        // A child's icon starts where its folder's name does, at every depth.
        for (String[] childOf : new String[][] {
            {"@fastrsc/library", "@fastrsc"}, {"@fastrsc/kimchi", "@fastrsc"},
            {"@fastrsc/radium/bot.d.ts", "@fastrsc/radium"}, {"@fastrsc/radium/defs/items.d.ts", "@fastrsc/radium/defs"},
            {"lib/deep", "lib"},
            {"lib/deep/more.ts", "lib/deep"},
        }) {
            String left = ".getBoundingClientRect().left";
            double off = browser.eval(row(childOf[0]) + ".querySelector(':is(.bl-tree-kind, .bl-tree-icon)')" + left + " - "
                    + row(childOf[1]) + ".querySelector('.bl-tree-name')" + left).asDouble();
            assertTrue(Math.abs(off) <= 1, childOf[0] + "'s icon, " + off + "px from " + childOf[1] + "'s name");
        }

        // A click opens; the script running stays the one running.
        browser.click(row("fisher.ts") + ".click()");
        browser.waitFor(SHOWN + " === 'fisher.ts'");
        assertEquals(true, browser.eval(row("woodcutter.ts") + ".classList.contains('running')").asBoolean(),
                "the script running, once another is opened");

        // The lab's files: read-only, and neither renamed, deleted nor dragged.
        browser.click(row("@fastrsc/library") + ".click()");
        browser.waitFor(SHOWN + " === '@fastrsc/library'");
        assertEquals(true, browser.eval(RUN + ".disabled").asBoolean(), "Run, the file shown the library");
        browser.eval("document.querySelector('.bl-monaco .native-edit-context, .bl-monaco textarea').focus()");
        browser.send("Input.insertText", Map.of("text", "XYZZY"));
        browser.eval("new Promise(r => setTimeout(r, 300))");
        assertEquals(false, browser.eval("document.querySelector('.bl-monaco .view-lines').textContent.includes('XYZZY')").asBoolean(),
                "the library, typed into");
        assertEquals(true, browser.eval("document.querySelector('.bl-tree-acts') == null").asBoolean(),
                "Rename and Delete, the library selected");
        assertEquals(false, browser.eval(row("@fastrsc/library") + ".draggable").asBoolean(), "the library, dragged");
        browser.click(row("@fastrsc/radium/bot.d.ts") + ".click()");
        browser.waitFor(SHOWN + " === '@fastrsc/radium/bot.d.ts'");
        browser.screenshot(SHOTS.resolve("files-tree.png"));

        // A tab's × is in the tab, and the mouse on its name lights the tab, not the name alone.
        String on = "document.querySelector('.bl-tab.on')";
        assertEquals(true, browser.eval("(() => { const t = " + on + ".getBoundingClientRect(), x = " + on
                + ".querySelector('.bl-tab-close').getBoundingClientRect(); return x.left >= t.left && x.right <= t.right"
                + " && x.top >= t.top && x.bottom <= t.bottom; })()").asBoolean(), "the × in its tab");
        JsonNode name = browser.eval("(() => { const r = " + on + ".querySelector('.bl-tab-name').getBoundingClientRect();"
                + " return {x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2}; })()");
        browser.send("Input.dispatchMouseEvent",
                Map.of("type", "mouseMoved", "x", name.get("x").asDouble(), "y", name.get("y").asDouble()));
        await(on + ".matches(':hover')");
        assertEquals("rgba(0, 0, 0, 0)",
                browser.eval("getComputedStyle(" + on + ".querySelector('.bl-tab-name')).backgroundColor").asString(),
                "the name's own background, the mouse on it");

        // Run runs the script picked, whichever file is shown.
        pick("fisher.ts");
        browser.screenshot(SHOTS.resolve("files-run-picked.png"));
        await("!" + RUN + ".disabled");
        browser.click(RUN + ".click()");
        await(row("fisher.ts") + ".classList.contains('running')"
                + " && document.querySelector('.bl-evaltext')?.textContent.startsWith('Ran')");

        // Tabs: switched, closed by × and by the middle button, and kept across a reload.
        assertEquals("woodcutter.ts,fisher.ts,@fastrsc/library,@fastrsc/radium/bot.d.ts*", browser.eval(TABS_OPEN).asString());
        browser.click(tab("fisher.ts") + ".querySelector('.bl-tab-name').click()");
        browser.waitFor(SHOWN + " === 'fisher.ts'");
        browser.click("document.querySelector('[aria-label=\"Close @fastrsc/radium/bot.d.ts\"]').click()");
        browser.eval(tab("@fastrsc/library") + ".dispatchEvent(new MouseEvent('auxclick', {button: 1, bubbles: true}))");
        browser.waitFor("(" + TABS_OPEN + ") === 'woodcutter.ts,fisher.ts*'");
        browser.screenshot(SHOTS.resolve("files-tabs.png"));
        browser.navigate(page);
        await(TABS + ".length > 0 && (" + TABS_OPEN + ") === 'woodcutter.ts,fisher.ts*'"
                + " && " + CONFIG + ".value === 'fisher.ts'");
        browser.click("document.querySelector('[aria-label=\"Close fisher.ts\"]').click()");
        browser.click("document.querySelector('[aria-label=\"Close woodcutter.ts\"]').click()");
        browser.waitFor("document.querySelectorAll('.bl-tab').length === 0 && document.querySelector('.bl-monaco') != null");
        browser.screenshot(SHOTS.resolve("files-no-tabs.png"));

        // Go to Definition, as a ctrl-click does: to the file that declares the name, a name of Kimchi's in
        // @fastrsc/kimchi, which adds it; the rest in @fastrsc/radium.
        browser.click(row("lib/axes.ts") + ".click()");
        browser.waitFor(SHOWN + " === 'lib/axes.ts'");
        definitionOf("DRAGON_WOODCUTTING_AXE", "@fastrsc/kimchi/defs/items.d.ts");
        browser.click(tab("lib/axes.ts") + ".querySelector('.bl-tab-name').click()");
        browser.waitFor(SHOWN + " === 'lib/axes.ts'");
        definitionOf("BRONZE_AXE", "@fastrsc/radium/defs/items.d.ts");
    }

    /** F12 on {@code name} in the file shown, and the tab it opens: {@code file}'s. */
    private void definitionOf(String name, String file) throws Exception {
        String span = "[...document.querySelectorAll('.bl-monaco .view-lines span')].find(e => e.children.length === 0"
                + " && e.textContent === '" + name + "')";
        await(span + " != null");
        JsonNode at = browser.eval("(() => { const r = " + span + ".getBoundingClientRect();"
                + " return {x: r.left + r.width / 2, y: (r.top + r.bottom) / 2}; })()");
        String shown = SHOWN + " === '" + file + "'";
        // Before TypeScript's worker has the packages, F12 finds nothing and does nothing: press it until it goes.
        long end = System.nanoTime() + BOOT_MS * 1_000_000;
        while (System.nanoTime() < end) {
            for (String type : List.of("mousePressed", "mouseReleased")) {
                browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", at.get("x").asDouble(),
                        "y", at.get("y").asDouble(), "button", "left", "clickCount", 1));
            }
            for (String type : List.of("keyDown", "keyUp")) {
                browser.send("Input.dispatchKeyEvent",
                        Map.of("type", type, "key", "F12", "code", "F12", "windowsVirtualKeyCode", 123));
            }
            for (int i = 0; i < 10; i++) {
                if (browser.eval(shown).asBoolean(false)) {
                    return;
                }
                Thread.sleep(200);
            }
        }
        fail("never true: " + shown);
    }

    /** A script for Kimchi alone. */
    private static final String KIMCHI_ONLY = """
            export const scriptConfig: ScriptConfig = {
                realms: ["kimchi"],
                lab: {start: {x: 501, y: 456}},
            };

            export function onTick(): Action {
                return idle();
            }
            """;

    @Test
    void aScriptForOneRealmRunsOnlyInIt() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:kimchi.ts', `" + KIMCHI_ONLY + "`)");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("kimchi.ts") + " != null && !" + RUN + ".disabled");

        // On Radium: shown in the tree, tagged in Run's list, and Run off, saying why.
        pick("kimchi.ts");
        await(RUN + ".disabled && " + STATUS + " === 'Kimchi only'");
        assertEquals("kimchi.ts · Kimchi", browser.eval(CONFIG + ".selectedOptions[0].textContent").asString());
        browser.screenshot(SHOTS.resolve("realm-only.png"));

        // On Kimchi: Run on, and it runs.
        browser.eval("(() => { const s = document.querySelector('select[aria-label=Realm]');"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, 'kimchi');"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
        await("document.querySelector('select[aria-label=Realm]').value === 'kimchi' && " + TABS + ".length > 0 && !"
                + RUN + ".disabled");
        browser.click(RUN + ".click()");
        await(row("kimchi.ts") + ".classList.contains('running') && " + RUN + ".textContent === 'Pause'");
        browser.screenshot(SHOTS.resolve("realm-only-runs.png"));
    }

    /**
     * Into Lumbridge castle and up its stairs: its doors shut, the bot opens them itself, as the route says, and stops
     * upstairs.
     */
    private static final String UPSTAIRS = """
            import {walkTo} from "@fastrsc/library";

            export const scriptConfig: ScriptConfig = {
                lab: {start: {x: 150, y: 655}},
            };

            let opened = false;

            export function onTick(): Action {
                const step = bot.route(138, 1595);
                if (step && step.kind == "walk" && step.door) opened = true;
                if (step && step.kind == "interact" && step.command == "Open") opened = true;
                return walkTo(138, 1595) ?? bot.stop("Upstairs");
            }
            """;
    /** Counts its ticks, and stops once it has counted lib/count.ts's limit. */
    private static final String STOPPER = """
            import {limit} from "./lib/count";

            export const scriptConfig: ScriptConfig = {};

            let ticks = 0;
            export function onTick(): Action {
                ticks += 1;
                if (ticks >= limit()) return bot.stop("Counted");
                return idle();
            }
            """;

    @Test
    void aStoppedScriptIsPausedARunResumesItAndAResetRunsAtOnce() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:stopper.ts', `" + STOPPER + "`);"
                + " localStorage.setItem('fastrsc.lab.file:lib/count.ts', 'export function limit(): number { return 3; }');"
                + " localStorage.setItem('fastrsc.lab.open', 'stopper.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null && !" + RUN + ".disabled");
        browser.eval("if (" + RUN + ".textContent === 'Run') " + RUN + ".click()");

        // Stopped: paused, saying why; Run and Step on.
        await(STATUS + " === 'Stopped: Counted' && " + RUN + ".textContent === 'Run'");
        assertEquals("3", browser.eval(variable("ticks")).asString());
        assertEquals(false, browser.eval(RUN + ".disabled || " + STEP + ".disabled").asBoolean(), "Run and Step, on");
        browser.screenshot(SHOTS.resolve("resume-stopped.png"));

        // A step runs it again, from its count: the same cause, the same stop.
        browser.click(STEP + ".click()");
        await(variable("ticks") + " === '4' && " + STATUS + " === 'Stopped: Counted'");

        // Its cause gone, Run resumes it from where it was: the count goes on, the stop no longer said.
        typeLibrary("export function limit(): number { return 1000000; }");
        browser.click(tab("stopper.ts") + ".querySelector('.bl-tab-name').click()");
        await(SHOWN + " === 'stopper.ts' && !" + RUN + ".disabled");
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Pause' && Number(" + variable("ticks") + ") > 6"
                + " && !" + STATUS + ".startsWith('Stopped')");
        browser.screenshot(SHOTS.resolve("resume-running.png"));

        // Reset: a fresh run, running at once.
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Run'");
        int counted = Integer.parseInt(browser.eval(variable("ticks")).asString());
        browser.click("[...document.querySelectorAll('.bl-bar button')].find(b => b.textContent === 'Reset').click()");
        await(RUN + ".textContent === 'Pause' && Number(" + variable("ticks") + ") < " + counted
                + " && Number(" + variable("ticks") + ") > 0");
        browser.screenshot(SHOTS.resolve("resume-reset.png"));
    }

    /** The CPU strip's columns, by their ticks. */
    private static final String COLUMNS = "[...document.querySelectorAll('.bl-quota-strip > g')]";
    private static final String LOOKED = "document.querySelector('.bl-look-tick')?.textContent";

    @Test
    void aTicksColumnHoveredSaysWhatItTookAndClickedShowsTheScriptAsItWasThen() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.open', 'woodcutter.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null && !" + RUN + ".disabled");
        browser.eval("[...document.querySelectorAll('.bl-speed button')].find(b => b.textContent === '4×').click()");
        browser.eval("if (" + RUN + ".textContent === 'Run') " + RUN + ".click()");
        await(COLUMNS + ".length >= 30");

        // Paused, a column hovered: its tick and what it took; clicked, the script as that tick left it.
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Run'");
        int tick = browser.eval(COLUMNS + "[10].dataset.tick").asInt();
        String vars = browser.eval("document.querySelector('.bl-vars').textContent").asString();
        pointAt(10, "mouseMoved");
        await("document.querySelector('.bl-quota-tip')?.textContent.startsWith('Tick " + tick + "')");
        browser.screenshot(SHOTS.resolve("inspect-hover.png"));
        pointAt(10, "mousePressed");
        pointAt(10, "mouseReleased");
        await(LOOKED + " === 'Tick " + tick + "' && document.querySelector('.bl-quota-strip .pin-mark') != null"
                + " && !document.querySelector('.bl-evaltext').textContent.startsWith('…')");
        assertEquals("Map: live", browser.eval("document.querySelector('.bl-look-map').textContent").asString());
        browser.screenshot(SHOTS.resolve("inspect-pinned.png"));

        // Clicked again, live; Esc goes back to live too.
        pointAt(10, "mousePressed");
        pointAt(10, "mouseReleased");
        await(LOOKED + " == null && document.querySelector('.bl-quota-strip .pin-mark') == null");
        assertEquals(vars, browser.eval("document.querySelector('.bl-vars').textContent").asString());
        pointAt(10, "mousePressed");
        pointAt(10, "mouseReleased");
        await(LOOKED + " === 'Tick " + tick + "'");
        for (String type : List.of("keyDown", "keyUp")) {
            browser.send("Input.dispatchKeyEvent", Map.of("type", type, "key", "Escape", "code", "Escape",
                    "windowsVirtualKeyCode", 27));
        }
        await(LOOKED + " == null");

        // Running, the tick looked at stays as the strip moves on, past it, until Live.
        pointAt(10, "mousePressed");
        pointAt(10, "mouseReleased");
        await(LOOKED + " === 'Tick " + tick + "'");
        String banner = browser.eval("document.querySelector('.bl-evaltext').textContent").asString();
        String looked = browser.eval("document.querySelector('.bl-vars').textContent").asString();
        browser.click(RUN + ".click()");
        await("Number(" + COLUMNS + "[0].dataset.tick) > " + tick);
        assertEquals("Tick " + tick, browser.eval(LOOKED).asString());
        assertEquals(looked, browser.eval("document.querySelector('.bl-vars').textContent").asString());
        assertEquals(banner.replaceAll(" · \\d+ of \\d+$", ""), browser.eval(
                "document.querySelector('.bl-evaltext').textContent").asString().replaceAll(" · \\d+ of \\d+$", ""));
        browser.screenshot(SHOTS.resolve("inspect-running.png"));
        browser.click("[...document.querySelectorAll('.bl-look button')].find(b => b.textContent === 'Live').click()");
        await(LOOKED + " == null && " + RUN + ".textContent === 'Pause'");
    }

    /** The button of the strip's banner that says {@code text}. */
    private static String banner(String text) {
        return "[...document.querySelectorAll('.bl-evals button')].find(b => b.textContent === '" + text + "')";
    }

    @Test
    void aReplayShowsTheWorldAsItWasStepsOnAsTheRunDidAndContinuesAsTheRun() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.open', 'woodcutter.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null && !" + RUN + ".disabled");
        browser.eval("[...document.querySelectorAll('.bl-speed button')].find(b => b.textContent === '4×').click()");
        browser.eval("if (" + RUN + ".textContent === 'Run') " + RUN + ".click()");
        await(COLUMNS + ".length >= 40");
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Run'");
        int last = browser.eval(COLUMNS + ".at(-1).dataset.tick").asInt();

        // The tick after the one replayed to, as the run took it.
        int tick = browser.eval(COLUMNS + "[20].dataset.tick").asInt();
        String vars = "document.querySelector('.bl-vars').textContent";
        pointAt(21, "mousePressed");
        pointAt(21, "mouseReleased");
        await(LOOKED + " === 'Tick " + (tick + 1) + "' && !document.querySelector('.bl-evaltext').textContent.startsWith('…')");
        String next = browser.eval(vars).asString();
        pointAt(20, "mousePressed");
        pointAt(20, "mouseReleased");
        await(LOOKED + " === 'Tick " + tick + "' && !document.querySelector('.bl-evaltext').textContent.startsWith('…')");
        String then = browser.eval(vars).asString();

        // Replayed to it: the replay's own world at that tick, its variables the run's then.
        browser.click(banner("Replay") + ".click()");
        await("document.querySelector('.bl-look.replay .bl-look-tick')?.textContent === 'Replay · Tick " + tick + "'");
        assertEquals(then, browser.eval(vars).asString());
        assertEquals(tick, browser.eval(COLUMNS + ".at(-1).dataset.tick").asInt(), "the strip ends at the tick");
        browser.screenshot(SHOTS.resolve("replay-at.png"));

        // A step takes the tick the run took next.
        browser.click(STEP + ".click()");
        await("document.querySelector('.bl-look.replay .bl-look-tick')?.textContent === 'Replay · Tick " + (tick + 1) + "'");
        assertEquals(next, browser.eval(vars).asString());

        // Live: the run as it was left.
        browser.click(banner("Live") + ".click()");
        await("document.querySelector('.bl-look.replay') == null && " + COLUMNS + ".at(-1).dataset.tick == " + last);

        // Replayed again and continued: the replay runs on as the run, from the tick replayed to.
        pointAt(20, "mousePressed");
        pointAt(20, "mouseReleased");
        await(LOOKED + " === 'Tick " + tick + "'");
        browser.click(banner("Replay") + ".click()");
        await("document.querySelector('.bl-look.replay') != null");
        browser.click(banner("Continue from here") + ".click()");
        await("document.querySelector('.bl-look.replay') == null");
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Pause' && Number(" + COLUMNS + ".at(-1).dataset.tick) > " + (tick + 5));
        browser.screenshot(SHOTS.resolve("replay-continued.png"));
    }

    /** The pointer's {@code type} event at the middle of the CPU strip's {@code i}th column. */
    private void pointAt(int i, String type) throws Exception {
        JsonNode at = browser.eval("(() => { const g = " + COLUMNS + "[" + i + "];"
                + " const m = g.ownerSVGElement.getScreenCTM(); const r = g.ownerSVGElement.getBoundingClientRect();"
                + " return {x: m.a * (g.transform.baseVal[0].matrix.e + 1.5) + m.e, y: r.top + r.height / 2}; })()");
        browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", at.get("x").asDouble(),
                "y", at.get("y").asDouble(), "button", type.equals("mouseMoved") ? "none" : "left", "clickCount", 1));
    }

    /** The script's variable {@code name}'s value as the page shows it. */
    private static String variable(String name) {
        return "[...document.querySelectorAll('.bl-vars > div')].find(d => d.querySelector('dt').textContent.endsWith('"
                + name + "'))?.querySelector('dd').textContent";
    }

    @Test
    void walkToTakesTheBotThroughLumbridgeCastlesDoorsAndUpItsStairs() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:upstairs.ts', `" + UPSTAIRS + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'upstairs.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("upstairs.ts") + " != null && !" + RUN + ".disabled");
        browser.click("[...document.querySelectorAll('.bl-speed button')].find(b => b.textContent === '64×').click()");
        pick("upstairs.ts");
        browser.click(RUN + ".click()");
        await(STATUS + " === 'Stopped: Upstairs'");
        browser.screenshot(SHOTS.resolve("upstairs.png"));
        assertEquals("true", browser.eval(variable("opened")).asString(), "the bot opened the castle's doors");
    }

    /**
     * North out of Lumbridge, killed on the way: walkTo walks on from where the bot comes back, with no warning. The
     * script counts the ticks from its respawn to its route's first walk.
     */
    private static final String KILLED = """
            import {walkTo} from "@fastrsc/library";

            export const scriptConfig: ScriptConfig = {
                lab: {start: {x: 160, y: 640}},
            };

            let lastX = 160;
            let lastY = 640;
            let walking = false;
            let respawned: Tick | undefined = undefined;
            let walkedOn = -1;

            export function onTick(): Action {
                const dx = bot.x - lastX;
                const dy = bot.y - lastY;
                if (dx * dx + dy * dy > 25) respawned = bot.now;
                else if ((dx != 0 || dy != 0) && respawned === undefined) walking = true;
                lastX = bot.x;
                lastY = bot.y;
                if (walkedOn >= 0) return bot.stop("Walked on");
                const step = bot.route(122, 520);
                if (respawned !== undefined && step && step.kind == "walk")
                    walkedOn = bot.now.is(respawned) ? 0 : bot.now.is(respawned.after(1)) ? 1 : 2;
                return walkTo(122, 520) ?? bot.stop("There");
            }
            """;

    @Test
    void walkToWalksOnFromWhereAKilledBotComesBackSayingNothing() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:killed.ts', `" + KILLED + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'killed.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("killed.ts") + " != null && !" + RUN + ".disabled");
        pick("killed.ts");
        browser.click(RUN + ".click()");
        await(variable("walking") + " === 'true'");
        // Paused, so the bot stands still under the menu; killed, then run on.
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Run'");
        botMenuWith("Kill ");
        choose("Kill");
        browser.click(RUN + ".click()");
        await(STATUS + " === 'Stopped: Walked on'");
        browser.screenshot(SHOTS.resolve("killed.png"));
        int walkedOn = Integer.parseInt(browser.eval(variable("walkedOn")).asString());
        assertTrue(walkedOn >= 0 && walkedOn <= 1, "ticks from the respawn to the route's first walk: " + walkedOn);
        assertEquals(List.of(), warnings(), "the log's warnings");
    }

    /** On Port Sarim's docks with no coins, for Karamja: the ship's fare unpaid, no route, every tick. */
    private static final String DOCKS = """
            import {walkTo} from "@fastrsc/library";

            export const scriptConfig: ScriptConfig = {
                lab: {start: {x: 337, y: 671}},
            };

            export function onTick(): Action {
                return walkTo(351, 710) ?? idle();
            }
            """;
    private static final String HINTS = "[...document.querySelectorAll('.bl-log .bl-hint')]";
    private static final String PANEL = "document.querySelector('.bl-route')";
    private static final String CLOCK = "document.querySelector('.bl-clock').textContent";

    @Test
    void aNoRoutesHintOpensAllRoutesOnTheStateOfItsTickAndLiveGoesBack() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:docks.ts', `" + DOCKS + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'docks.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("docks.ts") + " != null && !" + RUN + ".disabled");
        pick("docks.ts");
        browser.click(RUN + ".click()");
        await(HINTS + ".length > 0");
        // Once for its ends and state, however many ticks ask again.
        for (int i = 0; i < 3; i++) {
            String now = browser.eval(CLOCK).asString();
            await(CLOCK + " !== '" + now + "'");
        }
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Run'");
        assertEquals(1, browser.eval(HINTS + ".length").asInt(), "one hint");
        assertEquals("No route from (337, 671) to (351, 710) [hint]",
                browser.eval(HINTS + "[0].closest('li').textContent.replace(/^\\S+ /, '')").asString());
        browser.screenshot(SHOTS.resolve("hint-log.png"));

        browser.click(HINTS + "[0].click()");
        await(PANEL + "?.querySelector('.bl-route-hint') != null"
                + " && " + PANEL + ".querySelector('.bl-route-out:not(.busy) .bl-routes-row') != null");
        assertEquals("337, 671|351, 710",
                browser.eval("[...document.querySelectorAll('.bl-route-tile')].map(i => i.value).join('|')").asString(),
                "the hint's ends");
        assertTrue(browser.eval(PANEL + ".querySelector('.bl-route-hint').textContent")
                .asString().contains(": 0 coins"), "the hint's state");
        String why = browser.eval(PANEL + ".querySelector('.bl-route-why')?.textContent ?? ''").asString();
        assertEquals("No route for this state", why);
        assertEquals(0, browser.eval(PANEL + ".querySelectorAll('.bl-routes-row.pick, .bl-route-mismatch').length")
                .asInt(), "no route it gets, and the planner agrees");
        browser.screenshot(SHOTS.resolve("hint-panel.png"));

        // Live: the bot's state now, which is the same, the hint's line gone.
        browser.click("[...document.querySelectorAll('.bl-route-hint button')].find(b => b.textContent === 'Live').click()");
        await(PANEL + ".querySelector('.bl-route-hint') == null"
                + " && " + PANEL + ".querySelector('.bl-route-out:not(.busy) .bl-routes-row') != null");
    }

    /**
     * The bot's menu opened, with an entry starting {@code entry}: a right click on its figure, again where the view
     * had not yet settled under the first.
     */
    private void botMenuWith(String entry) throws Exception {
        List<String> seen = List.of();
        for (int i = 0; i < 5; i++) {
            JsonNode bot = awaitFigure("t => t.key === 'pl:0'", middle(".bl-map"));
            press("right", bot.get("x").asDouble(), bot.get("y").asDouble());
            long end = System.nanoTime() + 2_000_000_000L;
            while (System.nanoTime() < end && browser.eval(MENU + ".length === 0").asBoolean()) {
                Thread.sleep(100);
            }
            List<String> entries = new ArrayList<>();
            browser.eval(MENU).forEach(e -> entries.add(e.asString()));
            if (entries.stream().anyMatch(e -> e.startsWith(entry))) {
                return;
            }
            seen = entries;
            browser.send("Input.dispatchKeyEvent", Map.of("type", "keyDown", "key", "Escape", "code", "Escape",
                    "windowsVirtualKeyCode", 27));
            browser.waitFor(MENU + ".length === 0");
        }
        browser.screenshot(SHOTS.resolve("menu-failed.png"));
        throw new AssertionError("no '" + entry + "' in the bot's menu: " + seen);
    }

    /** The run log's warnings. */
    private List<String> warnings() throws Exception {
        List<String> out = new ArrayList<>();
        browser.eval("[...document.querySelectorAll('.bl-log li')].map(l => l.textContent).filter(t => t.includes('\u26a0'))")
                .forEach(e -> out.add(e.asString()));
        return out;
    }

    /**
     * At Shilo Village's bank: the banker's options held a while, the bank opened and held, closed, then Obli's shop
     * opened and held, closed.
     */
    private static final String WINDOWS = """
            import {openBank, openShop} from "@fastrsc/library";

            export const scriptConfig: ScriptConfig = {
                lab: {
                    start: {x: 401, y: 851},
                    bank: [
                        {item: ItemId.BRONZE_AXE, amount: 1},
                        {item: ItemId.COINS, amount: 250},
                    ],
                },
            };

            let asked = 0;
            let banked = 0;
            let shopped = 0;

            export function onTick(): Action {
                if (bot.bankOpen) {
                    banked += 1;
                    return banked > 20 ? bot.closeBank() : idle();
                }
                if (banked == 0) {
                    if (bot.menu.length > 0 && asked < 20) {
                        asked += 1;
                        return idle();
                    }
                    return openBank();
                }
                if (bot.shopOpen) {
                    shopped += 1;
                    return shopped > 20 ? bot.closeShop() : idle();
                }
                return shopped == 0 ? openShop(NpcId.OBLI) : idle();
            }
            """;
    private static final String SLOTS = "[...document.querySelectorAll('%s .slot')].map(s => s.getAttribute('aria-label'))";

    @Test
    void theWorldViewShowsTheBotsGameWindowsAsItOpensAndClosesThem() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:windows.ts', `" + WINDOWS + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'windows.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("windows.ts") + " != null && !" + RUN + ".disabled");
        pick("windows.ts");
        browser.click(RUN + ".click()");
        await(row("windows.ts") + ".classList.contains('running')");

        // The banker's options, then the bank with its stacks and the pack beside it, gone once closed.
        await("[...document.querySelectorAll('.option-menu-list li')].some(o => o.textContent.toLowerCase().includes('bank'))");
        browser.screenshot(SHOTS.resolve("windows-menu.png"));
        String bank = String.format(SLOTS, ".bank-window .bank-grid-bank");
        await(bank + ".some(t => t.toLowerCase().startsWith('bronze axe (1 banked')) && " + bank + ".some(t => t.startsWith('Coins (250 banked'))");
        assertEquals(0, browser.eval("document.querySelectorAll('.bank-window button, .bank-window [role=menu]').length").asInt(),
                "the bank, only shown");
        browser.screenshot(SHOTS.resolve("windows-bank.png"));
        await("document.querySelector('.bank-window') == null");

        // Obli's shop: its stock with the game's prices, gone once closed.
        String shop = String.format(SLOTS, ".shop-window");
        await(shop + ".some(t => / buy for \\d+ gp, sell for \\d+ gp/.test(t))");
        browser.screenshot(SHOTS.resolve("windows-shop.png"));
        await("document.querySelector('.shop-window') == null");
    }

    /** The world view's entries of its menu open, their text. */
    private static final String MENU = "[...document.querySelectorAll('.w3d-menu-entry')].map(e => e.textContent)";
    /** The bot's tile as the character's header shows it. */
    private static final String TILE = "document.querySelector('.bl-char [aria-label^=\"Tile \"]')?.getAttribute('aria-label')";

    /**
     * The first point of the world view at which the view resolves a figure {@code pred} takes: its point, key, kind,
     * game id and whether it is a spawn's ghost; null when none is drawn. Scanned in 6px steps within 100px of
     * {@code near} when given, then over the whole view, two rows a call: a resolve costs a pick, which on a machine
     * without a GPU is slow.
     */
    private JsonNode figure(String pred, JsonNode near) throws Exception {
        JsonNode r = browser.eval("(r => ({left: r.left, top: r.top, right: r.right, bottom: r.bottom}))"
                + "(document.querySelector('.bl-map').getBoundingClientRect())");
        double left = r.get("left").asDouble() + 6;
        double top = r.get("top").asDouble() + 6;
        double right = r.get("right").asDouble() - 6;
        double bottom = r.get("bottom").asDouble() - 6;
        if (near != null) {
            double x = near.get("x").asDouble();
            double y = near.get("y").asDouble();
            JsonNode p = scan(pred, Math.max(left, x - 100), Math.max(top, y - 100), Math.min(right, x + 100),
                    Math.min(bottom, y + 100));
            if (p != null) {
                return p;
            }
        }
        return scan(pred, left, top, right, bottom);
    }

    private JsonNode scan(String pred, double left, double top, double right, double bottom) throws Exception {
        for (double band = top; band < bottom; band += 12) {
            JsonNode p = browser.eval("(() => { for (let y = " + band + "; y < " + Math.min(bottom, band + 12) + "; y += 6)"
                    + " for (let x = " + left + "; x < " + right + "; x += 6) {"
                    + " const t = window.__w3dResolve(x, y); if (t && t.type === 'entity' && (" + pred + ")(t))"
                    + " return {x, y, key: t.key, kind: t.kind, npcId: t.npcId ?? null, ghost: !!t.ghost}; } return null; })()");
            if (!p.isNull()) {
                return p;
            }
        }
        return null;
    }

    /** Waits until {@link #figure} finds one {@code pred} takes, near {@code near} first when given, and answers it. */
    private JsonNode awaitFigure(String pred, JsonNode near) throws Exception {
        long end = System.nanoTime() + 60_000_000_000L;
        while (System.nanoTime() < end) {
            JsonNode p = figure(pred, near);
            if (p != null) {
                return p;
            }
            Thread.sleep(200);
        }
        browser.screenshot(SHOTS.resolve("menu-failed.png"));
        throw new AssertionError("never drawn: " + pred);
    }

    /** Waits until {@link #figure} finds none {@code pred} takes. */
    private void awaitNoFigure(String pred, JsonNode near) throws Exception {
        long end = System.nanoTime() + 60_000_000_000L;
        while (System.nanoTime() < end) {
            if (figure(pred, near) == null) {
                return;
            }
            Thread.sleep(200);
        }
        browser.screenshot(SHOTS.resolve("menu-failed.png"));
        throw new AssertionError("still drawn: " + pred);
    }

    /** The mouse's {@code button} pressed and let go at ({@code x}, {@code y}). */
    private void press(String button, double x, double y) throws Exception {
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", x, "y", y));
        for (String type : List.of("mousePressed", "mouseReleased")) {
            browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", x, "y", y, "button", button, "clickCount", 1));
        }
    }

    /** The middle of the element {@code selector} names, in the page's pixels. */
    private JsonNode middle(String selector) throws Exception {
        return browser.eval("(r => ({x: r.left + r.width / 2, y: r.top + r.height / 2}))(document.querySelector('" + selector
                + "').getBoundingClientRect())");
    }

    /** The world view's menu opened on the figure {@code at}, its entries once shown. */
    private List<String> menuAt(JsonNode at) throws Exception {
        return menuAt(at.get("x").asDouble(), at.get("y").asDouble());
    }

    /** The world view's menu opened at ({@code x}, {@code y}), its entries once shown. */
    private List<String> menuAt(double x, double y) throws Exception {
        press("right", x, y);
        browser.waitFor(MENU + ".length > 0");
        List<String> entries = new ArrayList<>();
        browser.eval(MENU).forEach(e -> entries.add(e.asString()));
        return entries;
    }

    /** The open menu's entry starting {@code text} chosen. */
    private void choose(String text) throws Exception {
        browser.click("[...document.querySelectorAll('.w3d-menu-entry')].find(e => e.textContent.startsWith('" + text
                + "')).click()");
        browser.waitFor(MENU + ".length === 0");
    }

    @Test
    void theWorldViewsMenuEditsTheWorldWhilePausedAndADragLetsGoOfTheBot() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        browser.navigate("http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots");
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null"
                + " && document.querySelector('.bl-tree-row.running') != null");
        browser.eval("if (" + RUN + ".textContent === 'Pause') " + RUN + ".click()");
        await(RUN + ".textContent === 'Run' && (window.__mapPresented ?? 0) > 0");

        // No buttons under the world view: the menu has what they did.
        assertEquals(true, browser.eval("document.querySelector('.bl-inject') == null && ![...document.querySelectorAll('button')]"
                + ".some(b => ['Attack now', 'Teleport', 'Die', 'Give coins'].includes(b.textContent.trim()))").asBoolean(),
                "the buttons under the world view, gone");
        // The browser's own menu never opens on the view.
        assertEquals(true, browser.eval("(() => { const c = document.querySelector('.bl-map canvas'), r = c.getBoundingClientRect();"
                + " const e = new MouseEvent('contextmenu', {bubbles: true, cancelable: true, clientX: r.left + 20, clientY: r.top + 20});"
                + " c.dispatchEvent(e); return e.defaultPrevented; })()").asBoolean(), "the browser's menu, prevented");
        browser.send("Input.dispatchKeyEvent", Map.of("type", "keyDown", "key", "Escape", "code", "Escape", "windowsVirtualKeyCode", 27));
        browser.waitFor(MENU + ".length === 0");

        // An NPC killed: gone, its spawn's ghost drawn; Force spawn on the ghost brings it back and the ghost goes.
        JsonNode npc = awaitFigure("t => t.kind === 'npc' && !t.ghost", middle(".bl-map"));
        String key = npc.get("key").asString();
        assertTrue(menuAt(npc).stream().anyMatch(e -> e.startsWith("Kill ")), "Kill on an NPC");
        browser.screenshot(SHOTS.resolve("menu-npc.png"));
        choose("Kill");
        JsonNode ghost = awaitFigure("t => t.ghost && t.key === '" + key + "'", npc);
        awaitNoFigure("t => !t.ghost && t.key === '" + key + "'", npc);
        browser.screenshot(SHOTS.resolve("menu-killed.png"));
        assertTrue(menuAt(ghost).stream().anyMatch(e -> e.startsWith("Force spawn ")), "Force spawn on its ghost");
        choose("Force spawn");
        awaitFigure("t => !t.ghost && t.key === '" + key + "'", ghost);
        awaitNoFigure("t => t.ghost && t.key === '" + key + "'", ghost);
        browser.screenshot(SHOTS.resolve("menu-spawned.png"));

        // Teleport here, paused: the bot on the tile at once; a tile it cannot stand on refused, saying so.
        JsonNode bot = awaitFigure("t => t.key === 'pl:0'", middle(".bl-map"));
        String before = browser.eval(TILE).asString();
        boolean moved = false;
        for (int[] off : new int[][] {{60, 40}, {-60, 40}, {60, -40}, {-60, -40}, {100, 0}, {-100, 0}}) {
            List<String> ground = menuAt(bot.get("x").asDouble() + off[0], bot.get("y").asDouble() + off[1]);
            assertTrue(ground.contains("Teleport here"), "the menu on the ground: " + ground);
            choose("Teleport here");
            await("(" + TILE + ") !== '" + before + "' || " + STATUS + ".endsWith(': not walkable')");
            if (!browser.eval(TILE).asString().equals(before)) {
                moved = true;
                break;
            }
        }
        assertTrue(moved, "Teleport here, from " + before);
        assertEquals("Run", browser.eval(RUN + ".textContent").asString(), "the run, paused");
        browser.screenshot(SHOTS.resolve("menu-teleported.png"));

        // A click elsewhere closes the menu.
        menuAt(awaitFigure("t => t.key === 'pl:0'", middle(".bl-map")));
        JsonNode status = middle(".bl-status");
        press("left", status.get("x").asDouble(), status.get("y").asDouble());
        browser.waitFor(MENU + ".length === 0");

        // A drag lets go of the bot: the Recenter in the view's corner, which takes it again.
        JsonNode c = middle(".bl-map");
        double cx = c.get("x").asDouble();
        double cy = c.get("y").asDouble();
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", cx, "y", cy));
        browser.send("Input.dispatchMouseEvent",
                Map.of("type", "mousePressed", "x", cx, "y", cy, "button", "left", "clickCount", 1));
        for (int i = 1; i <= 10; i++) {
            browser.send("Input.dispatchMouseEvent",
                    Map.of("type", "mouseMoved", "x", cx + i * 15, "y", cy + i * 8, "button", "left", "buttons", 1));
        }
        browser.send("Input.dispatchMouseEvent",
                Map.of("type", "mouseReleased", "x", cx + 150, "y", cy + 80, "button", "left", "clickCount", 1));
        browser.waitFor("document.querySelector('.bl-recenter button') != null");
        assertEquals(true, browser.eval("(() => { const m = document.querySelector('.bl-map').getBoundingClientRect(),"
                + " b = document.querySelector('.bl-recenter button').getBoundingClientRect();"
                + " return b.left >= m.left && b.bottom <= m.bottom && b.left - m.left < 40 && m.bottom - b.bottom < 40; })()")
                .asBoolean(),
                "Recenter, in the view's corner");
        browser.screenshot(SHOTS.resolve("menu-dragged.png"));
        String away = browser.eval("JSON.stringify(window.__w3d.target)").asString();
        browser.click("document.querySelector('.bl-recenter button').click()");
        browser.waitFor("document.querySelector('.bl-recenter') == null && JSON.stringify(window.__w3d.target) !== '" + away + "'");

        // Spawn NPC…: the realm's NPCs by name, Kimchi's own not on Radium; the one picked spawned there once, and killed,
        // gone at the next tick with no ghost.
        bot = awaitFigure("t => t.key === 'pl:0'", middle(".bl-map"));
        String picker = "document.querySelector('.bl-picker')";
        String rows = "[...document.querySelectorAll('.bl-picker-row')].map(r => r.textContent)";
        for (int[] off : new int[][] {{0, 50}, {50, 0}, {-50, 0}, {0, -50}, {60, 40}, {-60, 40}}) {
            menuAt(bot.get("x").asDouble() + off[0], bot.get("y").asDouble() + off[1]);
            choose("Spawn NPC");
            await(picker + " != null || " + STATUS + ".endsWith(': not walkable')");
            if (browser.eval(picker + " != null").asBoolean()) {
                break;
            }
        }
        browser.waitFor("document.activeElement === document.querySelector('.bl-picker-input')");
        browser.send("Input.insertText", Map.of("text", "Greatwood"));
        browser.waitFor("document.querySelector('.bl-picker-none') != null");
        browser.eval("document.querySelector('.bl-picker-input').select()");
        browser.send("Input.insertText", Map.of("text", "chicken"));
        browser.waitFor(rows + ".length > 0 && " + rows + ".every(r => r.toLowerCase().includes('chicken'))");
        assertTrue(browser.eval(rows + ".includes('Chicken (level-3)')").asBoolean(), "the chicken, by its name and level");
        browser.screenshot(SHOTS.resolve("menu-picker.png"));
        browser.click("[...document.querySelectorAll('.bl-picker-row')].find(r => r.textContent === 'Chicken (level-3)').click()");
        browser.waitFor(picker + " == null");
        JsonNode chicken = awaitFigure("t => t.kind === 'npc' && t.npcId === 3 && !t.ghost", bot);
        String spawned = chicken.get("key").asString();
        browser.screenshot(SHOTS.resolve("menu-spawned-npc.png"));
        menuAt(chicken);
        choose("Kill");
        // A one-off NPC killed leaves in its next turn, which a step makes.
        browser.click(STEP + ".click()");
        awaitNoFigure("t => t.key === '" + spawned + "'", chicken);
        browser.screenshot(SHOTS.resolve("menu-spawned-killed.png"));

        // The bot's own menu: Attack now spawns its mugger beside it; Kill kills it, as the game's ::kill does.
        List<String> mine = menuAt(awaitFigure("t => t.key === 'pl:0'", middle(".bl-map")));
        assertTrue(mine.stream().anyMatch(e -> e.startsWith("Kill ")) && mine.stream().anyMatch(e -> e.startsWith("Attack now ")),
                "the bot's menu: " + mine);
        browser.screenshot(SHOTS.resolve("menu-bot.png"));
        choose("Attack now");
        awaitFigure("t => t.kind === 'npc' && t.npcId === 21 && !t.ghost", middle(".bl-map"));
        String alive = browser.eval(TILE).asString();
        menuAt(awaitFigure("t => t.key === 'pl:0'", middle(".bl-map")));
        choose("Kill");
        await("(" + TILE + ") !== '" + alive + "'");
        browser.screenshot(SHOTS.resolve("menu-bot-killed.png"));
    }

    /** A bot at Seers' Village's bank that does nothing. */
    private static final String STILL = """
            export const scriptConfig: ScriptConfig = {lab: {start: {x: 501, y: 456}}};

            export function onTick(): Action {
                return idle();
            }
            """;

    @Test
    void npcsWearTheirNamesAndADeadOnesGhostCountsDownToItsRespawn() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("woodcutter.ts") + " != null");
        // A bot that stands still: the NPCs it sees stay where they are drawn across the steps.
        browser.eval("localStorage.setItem('fastrsc.lab.file:still.ts', `" + STILL + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'still.ts');");
        browser.navigate(page);
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null && !" + RUN + ".disabled");
        browser.eval("if (" + RUN + ".textContent === 'Run') " + RUN + ".click()");
        await(row("still.ts") + "?.classList.contains('running') && " + RUN + ".textContent === 'Pause'");
        browser.click(RUN + ".click()");
        await(RUN + ".textContent === 'Run' && (window.__mapPresented ?? 0) > 0");

        // The bot's plate names it, an NPC's names it.
        await(plate("pl:0") + " !== ''");
        String own = browser.eval(plate("pl:0")).asString();
        assertTrue(!own.isBlank() && !own.startsWith("Player"), "the bot's name over it: " + own);
        JsonNode npc = awaitFigure("t => t.kind === 'npc' && !t.ghost", middle(".bl-map"));
        String key = npc.get("key").asString();
        await(plate(key) + " !== ''");
        String name = browser.eval(plate(key)).asString();
        assertTrue(!name.contains("·") && !name.contains("#"), "an NPC's plate, its name alone: " + name);
        String quoted = "'" + name.replace("\\", "\\\\").replace("'", "\\'") + "'";

        // Killed, its ghost's plate counts its respawn down, a tick a step, and holds while paused.
        menuAt(npc);
        choose("Kill");
        awaitFigure("t => t.ghost && t.key === '" + key + "'", npc);
        await(plate(key) + ".startsWith(" + quoted + " + ' · ')");
        int first = respawnTicks(key);
        browser.screenshot(SHOTS.resolve("ghost-countdown.png"));
        Thread.sleep(1500);
        assertEquals(first, respawnTicks(key), "paused, the countdown holds");
        int left = first;
        int steps = 0;
        while (browser.eval(plate(key) + ".includes(' · ')").asBoolean()) {
            assertTrue(steps++ < first + 10, "respawned within its countdown: " + left + " left after " + steps + " steps");
            int was = left;
            browser.click(STEP + ".click()");
            await("!" + plate(key) + ".includes(' · ') || (" + ticksOf(key) + ") < " + was);
            if (browser.eval(plate(key) + ".includes(' · ')").asBoolean()) {
                left = respawnTicks(key);
                assertEquals(was - 1, left, "a step, a tick off the countdown");
            }
        }
        awaitFigure("t => !t.ghost && t.key === '" + key + "'", npc);
        assertEquals(name, browser.eval(plate(key)).asString(), "respawned, its name alone again");
        browser.screenshot(SHOTS.resolve("ghost-respawned.png"));

        // Force spawn clears the countdown at once.
        menuAt(awaitFigure("t => !t.ghost && t.key === '" + key + "'", npc));
        choose("Kill");
        JsonNode ghost = awaitFigure("t => t.ghost && t.key === '" + key + "'", npc);
        await(plate(key) + ".includes(' · ')");
        menuAt(ghost);
        choose("Force spawn");
        await(plate(key) + " === " + quoted);
        browser.screenshot(SHOTS.resolve("ghost-force-spawned.png"));
    }

    /** The text of the nameplate over the entity {@code key}, empty while it has none. */
    private static String plate(String key) {
        return "(document.querySelector('[data-entity-key=\"" + key + "\"]')?.textContent ?? '')";
    }

    /** The respawn ticks a ghost's plate shows, as a script expression. */
    private static String ticksOf(String key) {
        return "Number((" + plate(key) + ".match(/ · (\\d+)t$/) ?? [])[1] ?? NaN)";
    }

    private int respawnTicks(String key) throws Exception {
        return browser.eval(ticksOf(key)).asInt();
    }

    /** {@code text} typed over lib/count.ts in the editor, as a person would. */
    private void typeLibrary(String text) throws Exception {
        browser.eval("if (" + row("lib/count.ts") + " == null) " + row("lib") + ".click()");
        browser.waitFor(row("lib/count.ts") + " != null");
        browser.click(row("lib/count.ts") + ".click()");
        browser.waitFor(SHOWN + " === 'lib/count.ts'");
        browser.eval("document.querySelector('.bl-monaco .native-edit-context, .bl-monaco textarea').focus()");
        for (String type : List.of("rawKeyDown", "keyUp")) {
            browser.send("Input.dispatchKeyEvent", Map.of("type", type, "key", "a", "code", "KeyA",
                    "windowsVirtualKeyCode", 65, "modifiers", 2));
        }
        browser.send("Input.insertText", Map.of("text", text));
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
        fail("never true: " + expression + "\n" + browser.eval("document.body?.innerText") + "\n" + browser.logged());
    }
}
