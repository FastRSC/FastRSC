package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.fail;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The bot lab ({@code /lab/bots}) in a headless Chromium, over both realms' real bakes ({@link WebFixture#labBakes}),
 * switched from Radium to Kimchi and back: the editor strikes through the woodcutter template's {@code
 * ItemId.DRAGON_WOODCUTTING_AXE}, a Kimchi-only name, on Radium only; and the character panel shows the realm picked, its
 * tabs and skills, or nothing while its run starts, never the other realm's. A tick's notes and costs leave the code's
 * wrapping as it was without a run: the costs in a column of the gutter, the notes after the lines' ends, cut at the
 * view's edge with their whole text as their tip. Run by {@code :web:browserTest}; each step's capture is in {@code
 * web/build/browser/lab/}.
 */
@Tag("browser")
class LabEditorBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("lab");
    /** How long the page, a realm's first run and TypeScript's first check of the script may take. */
    private static final long LOAD_MS = 180_000;
    /** The script's lines naming the axe, and how many of them are struck through. */
    private static final String AXE = """
            (() => {
              const lines = [...document.querySelectorAll('.bl-monaco .view-line')]
                  .filter(l => l.textContent.includes('DRAGON_WOODCUTTING_AXE'));
              const struck = lines.filter(l => [...l.querySelectorAll('.squiggly-inline-deprecated')]
                  .some(s => s.textContent.includes('DRAGON_WOODCUTTING_AXE')));
              return lines.length + ' ' + struck.length;
            })()""";
    /** The character panel's layout: its tabs, and whether the open tab names Kimchi's own skills; empty when not shown. */
    private static final String PANEL = """
            (() => {
              const tabs = [...document.querySelectorAll('.bl-char [role=tab]')].map(t => t.textContent.trim()).join();
              const pane = document.querySelector('.bl-char .cd-pane.on')?.textContent ?? '';
              return tabs === '' ? '' : tabs + (/Runecraft|Harvesting/.test(pane) ? ' +Runecraft,Harvesting' : '');
            })()""";
    private static final String RADIUM = "Stats,Inventory,Bank,Quests,Cache";
    private static final String KIMCHI = "Stats,Inventory,Equipment,Bank,Quests,Cache +Runecraft,Harvesting";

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
    void aRealmSwitchShowsOnlyThatRealm() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1920, 1080, false);
        browser.navigate("http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots");
        await("document.querySelector('select[aria-label=Realm]')?.value === 'radium'"
                + " && (" + AXE + ").split(' ')[1] !== '0' && " + PANEL + " === '" + RADIUM + "'", LOAD_MS);
        browser.screenshot(SHOTS.resolve("editor-radium.png"));
        List<String> failures = new ArrayList<>();

        switchTo("kimchi", KIMCHI, failures);
        String none = "/^[1-9]\\d* 0$/.test(" + AXE + ")";
        await(none, 30_000);
        // TypeScript's check of the script has come back by then: what it marks stays.
        Thread.sleep(2_000);
        await(none, 0);
        browser.screenshot(SHOTS.resolve("editor-kimchi.png"));

        switchTo("radium", RADIUM, failures);
        await("(" + AXE + ").split(' ')[1] !== '0'", 30_000);
        browser.screenshot(SHOTS.resolve("editor-radium-again.png"));
        assertEquals(List.of(), failures);
    }

    /**
     * A script with lines at and near the editor's 80 columns: loops whose counts and costs change from tick to tick, a
     * done's note that does, and a line that wraps.
     */
    private static final String NEAR = """
            // Notes and costs at the ends of lines near the wrap column, changing a lot.

            export const scriptConfig: ScriptConfig = {lab: {start: {x: 545, y: 602}}};

            let n = 0;
            const sizes = [
                [1],
                [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
                [1, 2, 3],
                [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21],
            ];
            const words = ["done", "a longer note, of a done() whose words change from tick to tick", "a note"];

            export function onTick(): Action {
                n = n + 1;
                let s = 0;
                for (const x of sizes[n % 4]) s = s + x * x + x * 3 + (x % 7) * (x % 5) + 1;
                for (const y of sizes[(n + 1) % 4]) s = s + y * 3 + (y % 7) * (y % 5) + 12;
                return said(s);
            }

            function said(s: number): Action {
                return s > 0 ? done(words[n % 3]) : done("none at all, as nothing was summed, as said here");
            }
            """;
    /** Each line number shown, with its row's top, and the count of rows: the code's wrapping, as drawn. */
    private static final String ROWS = """
            [...document.querySelectorAll('.bl-monaco .line-numbers')]
                .map(e => e.textContent.trim() + '@' + Math.round(e.getBoundingClientRect().top)).join(' ')
                + ' / ' + document.querySelectorAll('.bl-monaco .view-line').length""";
    /**
     * Each frame for {@code ms}, as the run ticks: the code's wrapping (ROWS) each way it was drawn; the notes shown, each
     * with whether it was cut and its tip; the costs' cells' lefts and widths, and their classes by row.
     */
    private static final String WATCH = """
            new Promise(done => {
              const seen = {rows: [], notes: [], cells: [], costs: []};
              const add = (a, x) => { if (!a.includes(x)) a.push(x); };
              const end = performance.now() + %d;
              const frame = () => {
                add(seen.rows, %s);
                for (const n of document.querySelectorAll('.bl-monaco .bl-notes')) {
                  if (!n.parentElement.hasAttribute('monaco-visible-content-widget')) continue;
                  add(seen.notes, JSON.stringify([n.classList.contains('cut'), n.textContent.trim(), n.dataset.tip ?? null]));
                }
                for (const c of document.querySelectorAll('.bl-monaco .cldr.bl-cost')) {
                  const r = c.getBoundingClientRect();
                  add(seen.cells, r.left + ' ' + r.width);
                  add(seen.costs, Math.round(r.top) + ' ' + c.className);
                }
                if (performance.now() < end) requestAnimationFrame(frame); else done(seen);
              };
              requestAnimationFrame(frame);
            })""";

    @Test
    void aTicksNotesAndCostsLeaveTheCodesWrappingAsItWas() throws Exception {
        f = WebFixture.labBakes(dir);
        f.start();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1920, 1080, false);
        String page = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port() + "/lab/bots";
        browser.navigate(page);
        await("document.querySelector('.bl-tree-row[data-path=\"examples/woodcutter.ts\"]') != null", LOAD_MS);
        browser.eval("localStorage.setItem('fastrsc.lab.file:near.ts', `" + NEAR + "`);"
                + " localStorage.setItem('fastrsc.lab.open', 'near.ts');");
        browser.navigate(page);
        String run = "document.querySelector('.bl-bar .bl-primary')";
        await("document.querySelector('.bl-tab.on')?.dataset.tab === 'near.ts' && !" + run + ".disabled", LOAD_MS);
        Thread.sleep(1_000);
        String still = browser.eval(ROWS).asString();
        browser.click(run + ".click()");
        await("document.querySelector('.bl-monaco .bl-notes.cut') != null", LOAD_MS);
        JsonNode seen = browser.eval(WATCH.formatted(8_000, ROWS));
        browser.screenshot(SHOTS.resolve("editor-trace.png"));

        List<String> rows = new ArrayList<>();
        seen.path("rows").forEach(r -> rows.add(r.asString()));
        assertEquals(List.of(still), rows, "the code's rows, run and not");
        List<String> failures = new ArrayList<>();
        int cut = 0;
        for (JsonNode n : seen.path("notes")) {
            JsonNode note = WebFixture.MAPPER.readTree(n.asString());
            boolean isCut = note.get(0).asBoolean();
            String tip = note.get(2).isNull() ? null : note.get(2).asString();
            if (isCut) {
                cut++;
            }
            if (isCut != (tip != null) || (tip != null && !tip.equals(note.get(1).asString()))) {
                failures.add("a note's tip: " + n.asString());
            }
        }
        if (cut == 0) {
            failures.add("no note cut at the view's edge: " + seen.path("notes"));
        }
        if (seen.path("cells").size() != 1) {
            failures.add("the costs' cells, not one column: " + seen.path("cells"));
        }
        Set<String> changing = new HashSet<>();
        Set<String> once = new HashSet<>();
        for (JsonNode c : seen.path("costs")) {
            String top = c.asString().split(" ")[0];
            if (!once.add(top)) {
                changing.add(top);
            }
        }
        if (changing.isEmpty()) {
            failures.add("no line's cost changed: " + seen.path("costs"));
        }
        assertEquals(List.of(), failures);
    }

    /**
     * Picks {@code realm} and waits for its panel, {@code layout}: each layout the panel takes on the way, as the page
     * draws it, is either that or none.
     */
    private void switchTo(String realm, String layout, List<String> failures) throws Exception {
        browser.eval("(() => { window.panelSeen = new Set(); const seen = () => window.panelSeen.add(" + PANEL + ");"
                + " new MutationObserver(seen).observe(document.querySelector('.bl-char'),"
                + " {subtree: true, childList: true, characterData: true});"
                + " const s = document.querySelector('select[aria-label=Realm]');"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '" + realm + "');"
                + " s.dispatchEvent(new Event('change', {bubbles: true}));"
                + " requestAnimationFrame(() => { seen(); requestAnimationFrame(seen); }); })()");
        await(PANEL + " === '" + layout + "'", LOAD_MS);
        for (JsonNode seen : browser.eval("[...window.panelSeen]")) {
            String s = seen.asString();
            if (!s.isEmpty() && !s.equals(layout)) {
                failures.add("switched to " + realm + ", the panel showed " + s);
            }
        }
    }

    /** Waits until {@code expression} is true in the page, for up to {@code ms}; with 0, it is true now. */
    private void await(String expression, long ms) throws Exception {
        long end = System.nanoTime() + ms * 1_000_000;
        do {
            try {
                if (browser.eval(expression).asBoolean(false)) {
                    return;
                }
            } catch (IllegalStateException e) {
                // The page not there yet.
            }
            Thread.sleep(200);
        } while (System.nanoTime() < end);
        fail("never true: " + expression + "\nthe axe's lines, and how many are struck through: " + browser.eval(AXE).asString()
                + "\nthe panel: " + browser.eval(PANEL).asString() + "\n" + browser.logged());
    }
}
