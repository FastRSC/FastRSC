package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;

/**
 * The page's fit in the window, the files' tree and the editor's scripts that do not compile or check ({@link
 * LabPageBrowserTest}). A class of its own, so that the checks' shards run it beside the others.
 */
class LabPageFilesBrowserTest extends LabPageBrowserTest {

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
            browser.eval("document.querySelector('[aria-label=Realm] a[href=\"?realm=" + realm + "\"]').click()");
            List<String> want = realm.equals("kimchi")
                    ? List.of("Stats", "Inventory", "Equipment", "Bank", "Quests", "Cache")
                    : List.of("Stats", "Inventory", "Bank", "Quests", "Cache");
            await("document.querySelector('[aria-label=Realm] [aria-checked=true]').getAttribute('href') === '?realm=" + realm + "' && "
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

    @Test
    void theTreeMakesRenamesAndRunsAScriptAndScrollsAlone() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null && document.querySelector('.bl-tree-row.running') != null");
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

        // A click opens a script, and runs nothing; Run this file runs it.
        browser.click(row("examples/miner.ts") + ".click()");
        browser.waitFor(SHOWN + " === 'examples/miner.ts'");
        assertEquals(true, browser.eval(row("examples/woodcutter.ts") + ".classList.contains('running')").asBoolean(),
                "the script running, once another is opened");
        await("document.querySelector('.bl-run-this') != null");
        browser.click("document.querySelector('.bl-run-this').click()");
        await(row("examples/miner.ts") + ".classList.contains('running')"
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
        browser.waitFor(row("mover.ts") + " == null && " + row("examples/miner.ts") + ".classList.contains('running')");
        browser.screenshot(SHOTS.resolve("tree-shown-again.png"));
        assertEquals(List.of(), failures);
    }

    @Test
    void theTreeMarksScriptsTheLabsFilesAreReadOnlyAndTheTabsAreKept() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:helpers.ts', 'export const x = 1;')");
        browser.eval("localStorage.setItem('fastrsc.lab.file:lib/deep/more.ts', 'export const y = 2;')");
        browser.eval("localStorage.setItem('fastrsc.lab.file:lib/axes.ts', "
                + "'export const axes: Items = [ItemId.DRAGON_WOODCUTTING_AXE, ItemId.BRONZE_AXE];')");
        browser.navigate(page);
        await(TABS + ".length > 0 && " + row("examples/woodcutter.ts") + "?.classList.contains('running') && " + row("helpers.ts") + " != null"
                + " && " + row("lib/deep/more.ts") + " != null");

        // Each file's kind; the lab's own files in their folder at the top.
        String kind = ".querySelector('.bl-tree-kind').dataset.kind";
        assertEquals("script", browser.eval(row("examples/woodcutter.ts") + kind).asString());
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
            {"examples/woodcutter.ts", "examples"}, {"lib/deep", "lib"},
            {"lib/deep/more.ts", "lib/deep"},
        }) {
            String left = ".getBoundingClientRect().left";
            double off = browser.eval(row(childOf[0]) + ".querySelector(':is(.bl-tree-kind, .bl-tree-icon)')" + left + " - "
                    + row(childOf[1]) + ".querySelector('.bl-tree-name')" + left).asDouble();
            assertTrue(Math.abs(off) <= 1, childOf[0] + "'s icon, " + off + "px from " + childOf[1] + "'s name");
        }

        // A click opens; the script running stays the one running.
        browser.click(row("examples/fisher.ts") + ".click()");
        browser.waitFor(SHOWN + " === 'examples/fisher.ts'");
        assertEquals(true, browser.eval(row("examples/woodcutter.ts") + ".classList.contains('running')").asBoolean(),
                "the script running, once another is opened");

        // The lab's files: read-only, and neither renamed, deleted nor dragged.
        browser.click(row("@fastrsc/library") + ".click()");
        browser.waitFor(SHOWN + " === '@fastrsc/library'");
        assertEquals(true, browser.eval("document.querySelector('.bl-run-this') == null").asBoolean(),
                "Run this file, the file shown the library");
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
        pick("examples/fisher.ts");
        browser.screenshot(SHOTS.resolve("files-run-picked.png"));
        await("!" + RUN + ".disabled");
        browser.click(RUN + ".click()");
        await(row("examples/fisher.ts") + ".classList.contains('running')"
                + " && document.querySelector('.bl-evaltext')?.textContent.startsWith('Ran')");

        // Tabs: switched, closed by × and by the middle button, and kept across a reload.
        assertEquals("examples/woodcutter.ts,examples/fisher.ts,@fastrsc/library,@fastrsc/radium/bot.d.ts*", browser.eval(TABS_OPEN).asString());
        browser.click(tab("examples/fisher.ts") + ".querySelector('.bl-tab-name').click()");
        browser.waitFor(SHOWN + " === 'examples/fisher.ts'");
        browser.click("document.querySelector('[aria-label=\"Close @fastrsc/radium/bot.d.ts\"]').click()");
        browser.eval(tab("@fastrsc/library") + ".dispatchEvent(new MouseEvent('auxclick', {button: 1, bubbles: true}))");
        browser.waitFor("(" + TABS_OPEN + ") === 'examples/woodcutter.ts,examples/fisher.ts*'");
        browser.screenshot(SHOTS.resolve("files-tabs.png"));
        browser.navigate(page);
        await(TABS + ".length > 0 && (" + TABS_OPEN + ") === 'examples/woodcutter.ts,examples/fisher.ts*'"
                + " && " + CONFIG + ".value === 'examples/fisher.ts'");
        browser.click("document.querySelector('[aria-label=\"Close examples/fisher.ts\"]').click()");
        browser.click("document.querySelector('[aria-label=\"Close examples/woodcutter.ts\"]').click()");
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

        // Back and Forward: to the very place gone from, its line and its scroll, and to the place gone to.
        String line = "document.querySelector('.bl-monaco .active-line-number')?.textContent";
        String back = "document.querySelector('[aria-label=Back]')";
        String forward = "document.querySelector('[aria-label=Forward]')";
        browser.click(row("examples/fisher.ts") + ".click()");
        browser.waitFor(SHOWN + " === 'examples/fisher.ts'");
        definitionOf("ScriptConfig", "@fastrsc/radium/config.d.ts");
        await(line + " != null");
        String declared = browser.eval(line).asString();
        browser.click(back + ".click()");
        await(SHOWN + " === 'examples/fisher.ts' && " + line + " === '5'");
        browser.click(forward + ".click()");
        await(SHOWN + " === '@fastrsc/radium/config.d.ts' && " + line + " === '" + declared + "'");
        browser.click(back + ".click()");
        await(SHOWN + " === 'examples/fisher.ts' && " + line + " === '5'");
        // From far down the file, scrolled: back to the same line where it was on the screen.
        String text = "document.querySelector('.bl-monaco .native-edit-context, .bl-monaco textarea')";
        browser.eval(text + ".focus()");
        for (String type : List.of("keyDown", "keyUp")) {
            browser.send("Input.dispatchKeyEvent", Map.of("type", type, "key", "End", "code", "End",
                    "windowsVirtualKeyCode", 35, "modifiers", 2));
        }
        String opponent = "[...document.querySelectorAll('.bl-monaco .view-lines span')].find(e => e.children.length === 0"
                + " && e.textContent === 'playerOpponent')";
        await(opponent + " != null");
        double top = browser.eval(opponent + ".getBoundingClientRect().top").asDouble();
        definitionOf("playerOpponent", "@fastrsc/radium/bot.d.ts");
        browser.click(back + ".click()");
        await(SHOWN + " === 'examples/fisher.ts' && " + line + " === '58' && " + opponent + " != null");
        assertEquals(top, browser.eval(opponent + ".getBoundingClientRect().top").asDouble(), 1,
                "playerOpponent's place on the screen, back from its declaration");

        // An example: read-only, neither renamed, deleted nor dragged; copied, the copy the person's to edit.
        String editor = "document.querySelector('.bl-monaco .native-edit-context, .bl-monaco textarea')";
        browser.click(row("examples/miner.ts") + ".click()");
        browser.waitFor(SHOWN + " === 'examples/miner.ts'");
        browser.eval(editor + ".focus()");
        browser.send("Input.insertText", Map.of("text", "XYZZY"));
        browser.eval("new Promise(r => setTimeout(r, 300))");
        assertEquals(false, browser.eval("document.querySelector('.bl-monaco .view-lines').textContent.includes('XYZZY')").asBoolean(),
                "an example, typed into");
        assertEquals("Copy", browser.eval("[...document.querySelectorAll('.bl-tree-acts button')].map(b => b.textContent.trim()).join()")
                .asString(), "an example's actions");
        assertEquals(false, browser.eval(row("examples/miner.ts") + ".draggable").asBoolean(), "an example, dragged");
        browser.click(button("Copy") + ".click()");
        browser.waitFor(row("miner.ts") + " != null && " + SHOWN + " === 'miner.ts'");
        browser.eval(editor + ".focus()");
        browser.send("Input.insertText", Map.of("text", "// XYZZY\n"));
        browser.waitFor("localStorage.getItem('fastrsc.lab.file:miner.ts')?.includes('XYZZY')");
        assertEquals(false, browser.eval("localStorage.getItem('fastrsc.lab.file:examples/miner.ts') != null").asBoolean(),
                "the example, stored");
    }

    @Test
    void aScriptThatDoesNotCompileStartsTheWorldAndRunsOnceAnEditFixesIt() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
        browser.eval("localStorage.setItem('fastrsc.lab.file:counter.ts', `" + SCRIPT + "`);"
                + " localStorage.setItem('fastrsc.lab.file:lib/count.ts', `" + BROKEN + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'counter.ts');");
        browser.navigate(page);

        // The world, the bot and the character as for any script; the error said as a run's would be, at its file.
        await(TABS + ".length > 0 && document.querySelector('.bl-map canvas') != null"
                + " && " + STATUS + ".startsWith('lib/count.ts:1: ')");
        browser.screenshot(SHOTS.resolve("broken-start.png"));
        assertEquals(true, browser.eval(RUN + ".disabled").asBoolean(), "Run, while the script does not compile");

        // Fixed in the editor: the run starts again with the script, and runs, whichever file is shown.
        typeLibrary(FIXED);
        await("!" + STATUS + ".includes('count.ts:') && !" + RUN + ".disabled");
        browser.click(RUN + ".click()");
        await("document.querySelector('.bl-evaltext')?.textContent.startsWith('Ran')");
        browser.screenshot(SHOTS.resolve("broken-fixed.png"));
    }

    @Test
    void aTypeScriptErrorKeepsRunOffUntilAnEditFixesIt() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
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
        // Run on for a script that does not import it, picked to run; off again for this one, picked back.
        pick("examples/woodcutter.ts");
        await("!" + RUN + ".disabled");
        pick("counter.ts");
        await(RUN + ".disabled");

        // Fixed in the editor: Run on again, and the run runs the fixed text.
        typeLibrary(TYPE_FIXED);
        await("!" + RUN + ".disabled && !" + STATUS + ".includes('count.ts:')");
        browser.click(RUN + ".click()");
        await("document.querySelector('.bl-evaltext')?.textContent.startsWith('Ran')");
        browser.screenshot(SHOTS.resolve("type-fixed.png"));
    }

    @Test
    void aFileOfAnEarlierApiIsUpgradedAsThePageLoadsAndUndoPutsItBack() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await(row("examples/woodcutter.ts") + " != null");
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
}
