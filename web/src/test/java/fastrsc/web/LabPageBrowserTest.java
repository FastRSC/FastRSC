package fastrsc.web;

import static org.junit.jupiter.api.Assertions.fail;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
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
 * second click. A "no route" is logged once with a hint, which opens the Route panel's routes on the
 * bot's state at its tick, saying what the best route lacks, until Live. Run by {@code :web:browserTest}, in the
 * top-level classes that extend this one, which the checks' shards deal out apart; each step's capture is in {@code
 * web/build/browser/lab/}.
 */
@Tag("browser")
abstract class LabPageBrowserTest {

    static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("lab");
    static final int[][] SIZES = {{1920, 1080}, {1440, 900}, {1366, 768}, {1200, 800}};
    /** How long the lab's world may take to boot and log its bot in, from the realm's bake. */
    static final long BOOT_MS = 180_000;
    static final String TABS = "[...document.querySelectorAll('.bl-char [role=tab]')]";
    /**
     * What the page's layout comes to: the document's scroll size and the window's; the character's width, the tab
     * strip's overflow and how far the open tab's pane reaches past its width; the inventory's grid, its slots, how far its
     * last row reaches past its pane and how much it scrolls; and the elements in the character's column that scroll,
     * with whether any is inside another.
     */
    static final String LAYOUT = """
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

    WebFixture f;
    Chromium browser;

    @AfterEach
    void down() {
        if (browser != null) {
            browser.close();
        }
        if (f != null) {
            f.close();
        }
    }

    /**
     * The window sizes the tree is laid out at, each with the world view's least width and height in pixels, the tree
     * shown. The editor's column is counted in characters of its font, so the view's size depends on the machine's
     * monospace face: these leave room for one of 0.6em, a 13px character 7.8px wide; with Consolas (0.55em) the view is
     * 714×708, 541×382, 474×250 and 308×282 beside the tree.
     */
    static final int[][] TREE_SIZES = {{1920, 1080, 640, 660}, {1440, 900, 460, 360},
            {1366, 768, 400, 230}, {1200, 800, 240, 240}};

    /**
     * The files' tree: whether it shows, where it is, the page's and the tree's scrollers; the editor's width, and what
     * 80 characters of its code take with its gutter and its scrollbar; the world view's size.
     */
    static final String TREE_LAYOUT = """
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
    /** The files' tree's toggle, at the start of the editor's tabs. */
    static final String TOGGLE = "document.querySelector('.bl-files .bl-tree-toggle')";

    static String row(String path) {
        return "document.querySelector('.bl-tree-row[data-path=\"" + path + "\"]')";
    }

    static String button(String label) {
        return "[...document.querySelectorAll('.bl-tree button')].find(b => b.textContent.trim() === '" + label + "')";
    }

    /** Types {@code name} into the tree's name field, and Enter. */
    void name(String name) throws Exception {
        browser.waitFor("document.querySelector('.bl-tree-input') === document.activeElement");
        browser.type(".bl-tree-input", name);
        browser.eval("document.querySelector('.bl-tree-input').dispatchEvent("
                + "new KeyboardEvent('keydown', {key: 'Enter', bubbles: true}))");
    }

    /** At each of {@link #TREE_SIZES}, the tree beside the editor when {@code shown}, else the editor in its place. */
    void treeLayout(boolean shown, List<String> failures) throws Exception {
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
    static final String SCRIPT = """
            import {onTick as chop, scriptConfig as woodcutter} from "./examples/woodcutter";
            import {counted} from "./lib/count";

            export const scriptConfig = woodcutter;

            export function onTick(): Action {
                return counted() !== "" ? chop() : idle();
            }
            """;
    static final String BROKEN = "export function counted(): string { return 1; }";
    static final String FIXED = "export function counted(): string { return \"1\"; }";
    static final String RUN = "document.querySelector('.bl-bar .bl-primary')";
    /** The tab shown in the editor. */
    static final String SHOWN = "document.querySelector('.bl-tab.on')?.dataset.tab";
    static final String CONFIG = "document.querySelector('[aria-label=\"Run configuration\"]')";
    static final String STEP = "[...document.querySelectorAll('.bl-bar button')].find(b => b.textContent === 'Step')";
    static final String STATUS = "document.querySelector('.bl-status').textContent";

    /** A library file the bot compiler takes and TypeScript does not: a value that may be null used as a number. */
    static final String TYPE_BROKEN = "export function counted(): number | null { return 1; }\n"
            + "export function more(): string { return counted() + 1 > 0 ? \"1\" : \"\"; }";
    static final String TYPE_FIXED = "export function counted(): number | null { return 1; }\n"
            + "export function more(): string { return (counted() ?? 0) + 1 > 0 ? \"1\" : \"\"; }";

    static String tab(String name) {
        return "document.querySelector('.bl-tab[data-tab=\"" + name + "\"]')";
    }

    /** The script Run runs picked: a new run of it, not started. */
    void pick(String script) throws Exception {
        browser.eval("(() => { const s = " + CONFIG + ";"
                + " Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '" + script + "');"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
        browser.waitFor(CONFIG + ".value === '" + script + "'");
    }

    /** The tabs open, in their order, the one shown marked with a {@code *}. */
    static final String TABS_OPEN =
            "[...document.querySelectorAll('.bl-tab')].map(t => t.dataset.tab + (t.classList.contains('on') ? '*' : '')).join()";

    /** F12 on {@code name} in the file shown, and the tab it opens: {@code file}'s. */
    void definitionOf(String name, String file) throws Exception {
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
    static final String KIMCHI_ONLY = """
            export const scriptConfig: ScriptConfig = {
                realms: ["kimchi"],
                lab: {start: {x: 501, y: 456}},
            };

            export function onTick(): Action {
                return idle();
            }
            """;

    /**
     * Into Lumbridge castle and up its stairs: its doors shut, the bot opens them itself, as the route says, and stops
     * upstairs.
     */
    static final String UPSTAIRS = """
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
    static final String STOPPER = """
            import {limit} from "./lib/count";

            export const scriptConfig: ScriptConfig = {};

            let ticks = 0;
            export function onTick(): Action {
                ticks += 1;
                if (ticks >= limit()) return bot.stop("Counted");
                return idle();
            }
            """;

    /** The CPU strip's columns, by their ticks. */
    static final String COLUMNS = "[...document.querySelectorAll('.bl-quota-strip > g')]";
    static final String LOOKED = "document.querySelector('.bl-look-tick')?.textContent";

    /** The pointer's {@code type} event at the middle of the CPU strip's {@code i}th column. */
    void pointAt(int i, String type) throws Exception {
        JsonNode at = browser.eval("(() => { const g = " + COLUMNS + "[" + i + "];"
                + " const m = g.ownerSVGElement.getScreenCTM(); const r = g.ownerSVGElement.getBoundingClientRect();"
                + " return {x: m.a * (g.transform.baseVal[0].matrix.e + 1.5) + m.e, y: r.top + r.height / 2}; })()");
        browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", at.get("x").asDouble(),
                "y", at.get("y").asDouble(), "button", type.equals("mouseMoved") ? "none" : "left", "clickCount", 1));
    }

    /** The script's variable {@code name}'s value as the page shows it. */
    static String variable(String name) {
        return "[...document.querySelectorAll('.bl-vars > div')].find(d => d.querySelector('dt').textContent.endsWith('"
                + name + "'))?.querySelector('dd').textContent";
    }

    /**
     * North out of Lumbridge, killed on the way: walkTo walks on from where the bot comes back, with no warning. The
     * script counts the ticks from its respawn to its route's first walk.
     */
    static final String KILLED = """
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

    /**
     * The bot's menu opened, with an entry starting {@code entry}: a right click on its figure, again where the view
     * had not yet settled under the first.
     */
    void botMenuWith(String entry) throws Exception {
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
    List<String> warnings() throws Exception {
        List<String> out = new ArrayList<>();
        browser.eval("[...document.querySelectorAll('.bl-log li')].map(l => l.textContent).filter(t => t.includes('\u26a0'))")
                .forEach(e -> out.add(e.asString()));
        return out;
    }

    /**
     * At Shilo Village's bank: the banker's options held a while, the bank opened and held, closed, then Obli's shop
     * opened and held, closed.
     */
    static final String WINDOWS = """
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
    static final String SLOTS = "[...document.querySelectorAll('%s .slot')].map(s => s.getAttribute('aria-label'))";

    /** The world view's entries of its menu open, their text. */
    static final String MENU = "[...document.querySelectorAll('.w3d-menu-entry')].map(e => e.textContent)";
    /** The bot's tile as the character's header shows it. */
    static final String TILE = "document.querySelector('.bl-char [aria-label^=\"Tile \"]')?.getAttribute('aria-label')";

    /**
     * A point of the world view at which the view resolves a figure {@code pred} takes: its point, key, kind, game id
     * and whether it is a spawn's ghost; null when none is drawn. Tried at each entity's box on the view (its middle,
     * then partway to each side, where one nearer may cover the middle), nearest {@code near} first when given: a
     * resolve costs a pick, which on a machine without a GPU is slow.
     */
    JsonNode figure(String pred, JsonNode near) throws Exception {
        String from = near == null ? "null" : "{x: " + near.get("x").asDouble() + ", y: " + near.get("y").asDouble() + "}";
        JsonNode p = browser.eval("(() => { const pred = " + pred + ", near = " + from + ";"
                + " const r = document.querySelector('.bl-map').getBoundingClientRect();"
                + " const inside = (x, y) => x >= r.left + 6 && x < r.right - 6 && y >= r.top + 6 && y < r.bottom - 6;"
                + " const boxes = window.__w3dFigures();"
                + " if (near) boxes.sort((a, b) => Math.hypot(a.x - near.x, a.y - near.y) - Math.hypot(b.x - near.x, b.y - near.y));"
                + " for (const b of boxes) for (const [dx, dy] of [[0, 0], [-0.6, 0], [0.6, 0], [0, -0.6], [0, 0.6]]) {"
                + " const x = b.x + dx * b.rx, y = b.y + dy * b.ry; if (!inside(x, y)) continue;"
                + " const t = window.__w3dResolve(x, y); if (t && t.type === 'entity' && pred(t))"
                + " return {x, y, key: t.key, kind: t.kind, npcId: t.npcId ?? null, ghost: !!t.ghost}; } return null; })()");
        return p.isNull() ? null : p;
    }

    /** Waits until {@link #figure} finds one {@code pred} takes, near {@code near} first when given, and answers it. */
    JsonNode awaitFigure(String pred, JsonNode near) throws Exception {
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

    /** Whether {@link #figure} finds one {@code pred} takes within {@code ms}. */
    boolean drawnWithin(String pred, long ms) throws Exception {
        long end = System.nanoTime() + ms * 1_000_000L;
        do {
            if (figure(pred, null) != null) {
                return true;
            }
            Thread.sleep(200);
        } while (System.nanoTime() < end);
        return false;
    }

    /** Waits until {@link #figure} finds none {@code pred} takes. */
    void awaitNoFigure(String pred, JsonNode near) throws Exception {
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
    void press(String button, double x, double y) throws Exception {
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", x, "y", y));
        for (String type : List.of("mousePressed", "mouseReleased")) {
            browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", x, "y", y, "button", button, "clickCount", 1));
        }
    }

    /** The middle of the element {@code selector} names, in the page's pixels. */
    JsonNode middle(String selector) throws Exception {
        return browser.eval("(r => ({x: r.left + r.width / 2, y: r.top + r.height / 2}))(document.querySelector('" + selector
                + "').getBoundingClientRect())");
    }

    /** The world view's menu opened on the figure {@code at}, its entries once shown. */
    List<String> menuAt(JsonNode at) throws Exception {
        return menuAt(at.get("x").asDouble(), at.get("y").asDouble());
    }

    /** The world view's menu opened at ({@code x}, {@code y}), its entries once shown. */
    List<String> menuAt(double x, double y) throws Exception {
        press("right", x, y);
        browser.waitFor(MENU + ".length > 0");
        List<String> entries = new ArrayList<>();
        browser.eval(MENU).forEach(e -> entries.add(e.asString()));
        return entries;
    }

    /** The open menu's entry starting {@code text} chosen. */
    void choose(String text) throws Exception {
        browser.click("[...document.querySelectorAll('.w3d-menu-entry')].find(e => e.textContent.startsWith('" + text
                + "')).click()");
        browser.waitFor(MENU + ".length === 0");
    }

    /** A bot at Seers' Village's bank that does nothing. */
    static final String STILL = """
            export const scriptConfig: ScriptConfig = {lab: {start: {x: 501, y: 456}}};

            export function onTick(): Action {
                return idle();
            }
            """;

    /** The text of the nameplate over the entity {@code key}, empty while it has none. */
    static String plate(String key) {
        return "(document.querySelector('[data-entity-key=\"" + key + "\"]')?.textContent ?? '')";
    }

    /** The respawn ticks a ghost's plate shows, as a script expression. */
    static String ticksOf(String key) {
        return "Number((" + plate(key) + ".match(/ · (\\d+)t$/) ?? [])[1] ?? NaN)";
    }

    int respawnTicks(String key) throws Exception {
        return browser.eval(ticksOf(key)).asInt();
    }

    /** {@code text} typed over lib/count.ts in the editor, as a person would. */
    void typeLibrary(String text) throws Exception {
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

    static void check(List<String> failures, boolean ok, String what) {
        if (!ok) {
            failures.add(what);
        }
    }

    /** Waits until {@code expression} is true in the page, for as long as the lab's world may take to come up. */
    void await(String expression) throws Exception {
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
