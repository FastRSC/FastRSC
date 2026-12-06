package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Users;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Random;
import java.util.SequencedMap;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The play page's tables in a headless Chromium against the website over a real database ({@link WebFixture}), two
 * realms, Radium's two worlds fed by {@code e2e/fakes.py}: the characters by name to start, their headings sorting
 * them (a click by the column, another the other way round, the column lit with its arrow), each row the whole of it a
 * link, gaps between its cells too; the character open kept by the realm switch, the same account's in the other realm;
 * who is online and when each last played moving on without a reload; the world list's headings sorting it, no search
 * and no load; Play in browser bringing the characters to the front with no detail, a row playing its character at
 * once, the client's page titled by the character the client has logged in and the world; another character's map and
 * panels fading out at once and the next one's in over what is left of them: a quick load a crossfade, a slow one
 * through the placeholder, a failed one left on it. At a phone's width the headings give way to a sort control. Run by {@code :web:browserTest}, which needs a Chromium ({@link Chromium}); each step's
 * capture is in {@code web/build/browser/characters/}.
 */
@Tag("browser")
class CharactersBrowserTest {

    private static final Path SHOTS =
            Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("characters");
    /** Wren's accounts, beside Wren, and the level each one's skills are about: by total, Cedar Wren Ash Dove Birch. */
    private static final Map<String, Integer> MINE = Map.of("Ash", 50, "Birch", 10, "Cedar", 80, "Dove", 30, "Wren", 65);
    private static final String NAMES = "[...document.querySelectorAll('.ch-page .ch-row .ch-name')].map(n => n.innerText).join('|')";
    private static final String WORLDS = "[...document.querySelectorAll('.pl-worlds .wl-row:not([aria-hidden]) .wl-n b')]"
            + ".map(n => n.innerText).join('|')";

    /**
     * In the page: the map's floors, which the stand-in bake has none of, and a character's read slowed ({@code
     * __net.slow}, ms) or failed ({@code __net.fail}) at will.
     */
    private static final String NET = "(() => { const real = window.fetch.bind(window); window.__net = {slow: 0, fail: false};"
            + " window.fetch = (input, init) => {"
            + "  const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;"
            + "  if (/\\/api\\/map\\/floors$/.test(url)) return Promise.resolve(new Response("
            + "   JSON.stringify({width: 1008, floorHeight: 944}), {headers: {'Content-Type': 'application/json'}}));"
            + "  if (!url.includes('/api/me/characters/')) return real(input, init);"
            + "  const {slow, fail} = window.__net;"
            + "  const go = () => fail ? Promise.reject(new TypeError('offline')) : real(input, init);"
            + "  return slow > 0 ? new Promise(ok => setTimeout(ok, slow)).then(go) : go(); }; })()";
    /** In the page: each frame's map layers from now on, each layer by an id of its own, its character and opacity. */
    private static final String WATCH = "(() => { const ids = new WeakMap(); let n = 0, on = true; const frames = [];"
            + " const tick = () => { if (!on) return;"
            + "  frames.push([...document.querySelectorAll('.cd-map > .swap > .swap-layer')].map(l => {"
            + "   if (!ids.has(l)) ids.set(l, ++n);"
            + "   return {id: ids.get(l), who: l.dataset.swap, o: Number(getComputedStyle(l).opacity)}; }));"
            + "  requestAnimationFrame(tick); };"
            + " requestAnimationFrame(tick); window.__watched = () => { on = false; return frames; }; })()";
    /**
     * What {@link #WATCH} saw: {@code under}, the most of the placeholder any frame showed (what the layers over it
     * left), and {@code rose}, the character of a layer that grew again after it had begun to fade, if any.
     */
    private static final String WATCHED = "(() => { const frames = window.__watched(); const last = new Map(), fell = new Set();"
            + " let under = 0, rose = '';"
            + " for (const layers of frames) { under = Math.max(under, layers.reduce((u, l) => u * (1 - l.o), 1));"
            + "  for (const l of layers) { const p = last.get(l.id);"
            + "   if (p != null && l.o < p - 1e-3) fell.add(l.id);"
            + "   else if (p != null && l.o > p + 1e-3 && fell.has(l.id)) rose = l.who;"
            + "   last.set(l.id, l.o); } }"
            + " return {frames: frames.length, under, rose}; })()";
    /** In the page: the open link of the character named. */
    private static final String OPEN = "(n => [...document.querySelectorAll('.ch-page .ch-row')]"
            + ".find(r => r.querySelector('.ch-name').innerText === n).querySelector('.ch-open'))";

    @TempDir
    Path dir;

    private WebFixture f;
    private Chromium browser;
    private final List<Process> feeds = new ArrayList<>();

    @AfterEach
    void down() {
        feeds.forEach(Process::destroy);
        if (browser != null) {
            browser.close();
        }
        if (f != null) {
            f.close();
        }
    }

    @Test
    void theTablesSortByTheirHeadingsTheRowsAreLinksAndTheCharactersAreLive() throws Exception {
        Files.createDirectories(dir.resolve("client/teavm"));
        Files.writeString(dir.resolve("client/teavm/classes.js"), "function main() {}\n");
        int busy = feed(1, "radium", 20);
        int quiet = feed(2, "radium", 0);
        SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
        realms.put("radium", List.of(1, 2));
        realms.put("kimchi", List.of(1001));
        f = new WebFixture(dir, realms, "map.play_client = client", "map.link_origin = wss://game.example.org",
                "map.realm.radium.worlds = 1=127.0.0.1:" + busy + ", 2=127.0.0.1:" + quiet,
                "map.realm.kimchi.worlds = 1001=127.0.0.1:9");
        seed();
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        f.signIn(browser, site, "Wren", "/news");

        // The worlds: by players to start, the busiest first; World's heading by number, again the other way round.
        browser.navigate(site + "/worlds/radium");
        browser.eval(NET);
        browser.waitFor("document.querySelectorAll('.ch-row').length === 5 && document.querySelectorAll('.pl-worlds"
                + " .wl-row:not([aria-hidden])').length === 2 && document.querySelector('.pl-worlds .wl-pl .sk') == null");
        assertEquals("WORLD|PLAYERS", browser.eval("[...document.querySelectorAll('.pl-worlds .wl-head .sort-h')]"
                + ".map(b => b.innerText.trim().toUpperCase()).join('|')").asString());
        assertTrue(browser.eval("document.querySelector('.pl-worlds input') == null").asBoolean(), "no search for the worlds");
        assertEquals(3, browser.eval("document.querySelector('.pl-worlds .wl-row:not([aria-hidden])').children.length").asInt(),
                "a world's number, its players and its arrow: no load");
        assertEquals("players desc", browser.eval(sorted(".pl-worlds .wl-head")).asString(), "the busiest first");
        browser.waitFor(WORLDS + " === '1|2'");
        heading(".pl-worlds .wl-head", "World");
        assertEquals("world asc", browser.eval(sorted(".pl-worlds .wl-head")).asString());
        assertEquals("1|2", browser.eval(WORLDS).asString());
        heading(".pl-worlds .wl-head", "World");
        assertEquals("2|1", browser.eval(WORLDS).asString(), "the other way round");
        browser.screenshot(Files.createDirectories(SHOTS).resolve("worlds-by-number.png"));
        heading(".pl-worlds .wl-head", "Players");
        assertEquals("1|2", browser.eval(WORLDS).asString());
        // A world's row is a link from edge to edge.
        assertEquals("A", browser.eval(hit(".pl-worlds .wl-row:not([aria-hidden])", 0, 4)).asString());

        // The characters: by name to start; Total's heading the most first, again the least.
        assertEquals("Ash|Birch|Cedar|Dove|Wren", browser.eval(NAMES).asString());
        assertEquals("name asc", browser.eval(sorted(".ch-page .ch-thead")).asString());
        assertEquals("none", browser.eval("getComputedStyle(document.querySelector('.ch-page .cf-sort')).display").asString(),
                "no sort control beside the headings");
        heading(".ch-page .ch-thead", "Total");
        assertEquals("total desc", browser.eval(sorted(".ch-page .ch-thead")).asString());
        assertEquals("Cedar|Wren|Ash|Dove|Birch", browser.eval(NAMES).asString());
        browser.screenshot(SHOTS.resolve("by-total.png"));
        heading(".ch-page .ch-thead", "Total");
        assertEquals("total asc", browser.eval(sorted(".ch-page .ch-thead")).asString());
        assertEquals("Birch|Dove|Ash|Wren|Cedar", browser.eval(NAMES).asString());
        heading(".ch-page .ch-thead", "Name");
        assertEquals("Ash|Birch|Cedar|Dove|Wren", browser.eval(NAMES).asString());

        // A row is its character's link from edge to edge: a click in its gaps opens it.
        assertEquals("A", browser.eval(hit(".ch-page .ch-row", 1, 4)).asString(), "the row's edge");
        String gap = "(() => { const r = document.querySelectorAll('.ch-page .ch-row')[1];"
                + " const name = r.querySelector('.ch-name').getBoundingClientRect();"
                + " const cb = r.querySelectorAll('.ch-open > *')[1].getBoundingClientRect();"
                + " return [(name.right + cb.left) / 2, (name.top + name.bottom) / 2]; })()";
        var at = browser.eval(gap);
        click(at.get(0).asDouble(), at.get(1).asDouble());
        browser.waitFor("location.search === '?c=Birch' && document.querySelector('.cd .stats-panel .stats-skill') != null");
        assertTrue(browser.eval("document.querySelector('.ch-page .ch-row.on .ch-name').innerText === 'Birch'").asBoolean());

        // Another character: the last one's map fades out at once, the next one's in once decoded, over whatever is left
        // of the last. The fades run at a fifth of their speed here, so a quick load beats them on any machine.
        browser.waitFor(landed("Birch"));
        browser.send("Animation.enable", Map.of());
        browser.send("Animation.setPlaybackRate", Map.of("playbackRate", 0.2));
        browser.eval(WATCH);
        open("Cedar");
        browser.waitFor(landed("Cedar"));
        var quick = browser.eval(WATCHED);
        assertEquals("", quick.path("rose").asString(), "no map faded back in once it began to go: " + quick);
        assertTrue(quick.path("under").asDouble() < 0.95, "a quick load crossfades, the placeholder never whole: " + quick);
        browser.screenshot(SHOTS.resolve("switch-quick.png"));
        // A slow one: the last map out to the placeholder, then the next in.
        browser.eval("window.__net.slow = 1500");
        browser.eval(WATCH);
        open("Ash");
        browser.waitFor("document.querySelectorAll('.cd-map > .swap > .swap-layer').length === 0"
                + " && document.querySelector('.cd-title b').innerText === 'Ash'");
        browser.screenshot(SHOTS.resolve("switch-slow-placeholder.png"));
        browser.waitFor(landed("Ash"));
        var slow = browser.eval(WATCHED);
        assertEquals("", slow.path("rose").asString(), "no map faded back in once it began to go: " + slow);
        assertTrue(slow.path("under").asDouble() > 0.99, "a slow load shows the placeholder between: " + slow);
        // Quick clicks through several: the last one clicked lands, the placeholder never whole on the way.
        browser.eval("window.__net.slow = 0");
        browser.eval(WATCH);
        browser.eval("(async () => { for (const n of ['Dove', 'Wren', 'Cedar', 'Birch']) {"
                + " " + OPEN + "(n).click(); await new Promise(ok => setTimeout(ok, 60)); } })()");
        browser.waitFor(landed("Birch"));
        var rapid = browser.eval(WATCHED);
        assertEquals("", rapid.path("rose").asString(), "no map faded back in once it began to go: " + rapid);
        assertTrue(rapid.path("under").asDouble() < 0.95, "the placeholder never whole: " + rapid);
        assertEquals("Birch", browser.eval("document.querySelector('.cd-title b').innerText").asString());
        browser.waitFor("(ls => ls.length === 1 && ls[0].dataset.swap === 'Birch:radium')"
                + "(document.querySelectorAll('.cd-panes > .swap-layer'))");
        // A read that fails: the last character's map and panels go, the placeholder stays; never the last one's.
        browser.eval("window.__net.fail = true");
        open("Dove");
        browser.waitFor("document.querySelector('.cd-title b').innerText === 'Dove'"
                + " && document.querySelectorAll('.cd .swap-layer').length === 0");
        assertTrue(browser.eval("document.querySelector('.cd-map .sk-fill') != null").asBoolean(), "the map's placeholder");
        browser.screenshot(SHOTS.resolve("switch-failed.png"));
        browser.eval("window.__net.fail = false");
        browser.send("Animation.setPlaybackRate", Map.of("playbackRate", 1));
        open("Birch");
        browser.waitFor(landed("Birch") + " && document.querySelector('.cd .stats-panel .stats-skill') != null");

        // The realm switch keeps the character: the same account's in the other realm.
        assertEquals("/worlds/kimchi?c=Birch", browser.eval("[...document.querySelectorAll('.pl-head .realm-switch a')]"
                + ".find(a => a.innerText === 'Kimchi').getAttribute('href')").asString());
        browser.eval("[...document.querySelectorAll('.pl-head .realm-switch a')].find(a => a.innerText === 'Kimchi').click()");
        browser.waitFor("location.pathname === '/worlds/kimchi' && location.search === '?c=Birch'"
                + " && (ls => ls.length === 1 && ls[0].dataset.swap === 'Birch:kimchi' && getComputedStyle(ls[0]).opacity === '1'"
                + " && ls[0].querySelector('.stats-panel .stats-skill') != null)(document.querySelectorAll('.cd-panes > .swap-layer'))"
                + " && document.querySelector('.cd-title .realm-tag').innerText === 'Kimchi'");
        assertEquals("Birch", browser.eval("document.querySelector('.cd-title b').innerText").asString());
        // The panes, wholly in, hide their placeholder: what is drawn over its first block is theirs (the placeholder,
        // inert, is hit-tested for the look alone).
        assertTrue(browser.eval("(() => { const under = document.querySelector('.cd-panes > .swap-under'); under.inert = false;"
                + " const r = under.querySelector('.stats-panel .sk').getBoundingClientRect();"
                + " const e = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); under.inert = true;"
                + " return e != null && e.closest('.swap-under') == null; })()").asBoolean(), "no placeholder through the panes");
        browser.screenshot(SHOTS.resolve("kept-across-realms.png"));

        // Live: Dove comes online on Kimchi's world, then leaves, with no reload.
        browser.eval("window.__stayed = true");
        String dove = characterOf("Dove", "kimchi");
        f.query("UPDATE characters SET holder = 1 WHERE id = " + dove + " RETURNING id");
        f.query("INSERT INTO game_sessions (account_id, realm, world, instance, claimed_at) SELECT account_id, realm, 1001, 1, now()"
                + " FROM characters WHERE id = " + dove + " ON CONFLICT (account_id, realm) DO UPDATE SET world = 1001, instance = 1"
                + " RETURNING account_id");
        String doveRow = "[...document.querySelectorAll('.ch-page .ch-row')].find(r => r.querySelector('.ch-name').innerText === 'Dove')";
        browser.waitFor(doveRow + ".querySelector('.online')?.innerText.trim() === 'W1001'");
        browser.screenshot(SHOTS.resolve("live-online.png"));
        f.query("DELETE FROM game_sessions WHERE account_id = (SELECT id FROM accounts WHERE username = 'Dove') RETURNING account_id");
        f.query("UPDATE game_session_log SET logout_ms = (extract(epoch FROM now()) * 1000)::bigint WHERE character_id = " + dove
                + " RETURNING character_id");
        browser.waitFor(doveRow + ".querySelector('.online') == null && " + doveRow + ".innerText.includes('now')");
        assertTrue(browser.eval("window.__stayed === true").asBoolean(), "the page never reloaded");
        browser.screenshot(SHOTS.resolve("live-played-now.png"));

        // Play in browser: the characters at the front, no detail, a row's link the client as its character.
        browser.navigate(site + "/worlds/radium?c=Birch");
        browser.waitFor("document.querySelector('a.pl-big.primary') != null && document.querySelector('.ch-panel') != null");
        browser.eval("document.querySelector('a.pl-big.primary').click()");
        browser.waitFor("document.querySelector('#characters.front') != null"
                + " && document.getElementById('characters').getAnimations().length === 0");
        assertTrue(browser.eval("document.querySelector('.ch-panel') == null && document.querySelector('#characters.open') == null")
                .asBoolean(), "no character's detail at the front");
        assertEquals("/play/web?world=1&character=Ash", browser.eval("document.querySelector('#characters .ch-open')"
                + ".getAttribute('href')").asString());
        assertTrue(browser.eval("[...document.querySelectorAll('#characters .ch-row')].every(r => r.querySelector('a.ch-play') != null)")
                .asBoolean(), "every row keeps its Play");
        browser.screenshot(SHOTS.resolve("front.png"));
        var row = browser.eval(hitPoint("#characters .ch-row", 0));
        click(row.get(0).asDouble(), row.get(1).asDouble());
        browser.waitFor("location.pathname === '/play/web' && location.search === '?world=1&character=Ash'");

        // The client's page is titled by the world, and by the character too while the client has it logged in, as its
        // frame tells the page; a message from anything but the frame is not heard.
        browser.waitFor("document.querySelector('.cl-stage iframe') != null && document.title === 'World 1'");
        String tell = "(n, from) => window.dispatchEvent(new MessageEvent('message', {data: {rscPlaying: n},"
                + " origin: location.origin, source: from}))";
        browser.eval("(" + tell + ")('Ash', window)");
        assertEquals("World 1", browser.eval("document.title").asString(), "only the frame says who plays");
        browser.eval("(" + tell + ")('Ash', document.querySelector('.cl-stage iframe').contentWindow)");
        browser.waitFor("document.title === 'Ash - World 1'");
        browser.eval("(" + tell + ")('', document.querySelector('.cl-stage iframe').contentWindow)");
        browser.waitFor("document.title === 'World 1'");

        // A phone: the headings hidden, a sort control in their place.
        browser.viewport(390, 844, true);
        browser.navigate(site + "/worlds/radium");
        browser.waitFor("document.querySelectorAll('.ch-row').length === 5"
                + " && getComputedStyle(document.querySelector('.hm-tabs')).display === 'grid'");
        assertEquals("none", browser.eval("getComputedStyle(document.querySelector('.ch-page .ch-thead')).display").asString());
        assertEquals("flex", browser.eval("getComputedStyle(document.querySelector('.ch-page .cf-sort')).display").asString());
        assertEquals("Ash|Birch|Cedar|Dove|Wren", browser.eval(NAMES).asString());
        browser.eval("(() => { const s = document.querySelector('.ch-page .cf-sort select'); s.value = 'total';"
                + " s.dispatchEvent(new Event('change', {bubbles: true})); })()");
        browser.waitFor(NAMES + " === 'Cedar|Wren|Ash|Dove|Birch'");
        browser.eval("document.querySelector('.ch-page .cf-way').click()");
        browser.waitFor(NAMES + " === 'Birch|Dove|Ash|Wren|Cedar'");
        assertTrue(browser.eval("document.documentElement.scrollWidth <= innerWidth").asBoolean(), "no sideways scroll");
        browser.eval("document.querySelector('.ch-page .cf').scrollIntoView({block: 'start'})");
        browser.screenshot(SHOTS.resolve("phone-characters.png"));
        browser.eval("scrollTo(0, 0)");
        assertEquals("WORLD|PLAYERS", browser.eval("[...document.querySelectorAll('.pl-worlds .wl-head .sort-h')]"
                + ".map(b => b.innerText.trim().toUpperCase()).join('|')").asString(), "the worlds' headings fit a phone");
        browser.screenshot(SHOTS.resolve("phone-worlds.png"));
    }

    /** Opens Radium's character of {@code name}'s account, as a click on its row does. */
    private void open(String name) throws Exception {
        browser.eval(OPEN + "('" + name + "').click()");
    }

    /** True in the page once Radium's {@code name}'s map is the only one and wholly in. */
    private static String landed(String name) {
        return "(ls => ls.length === 1 && ls[0].dataset.swap === '" + name + ":radium'"
                + " && getComputedStyle(ls[0]).opacity === '1')(document.querySelectorAll('.cd-map > .swap > .swap-layer'))";
    }

    /** The column a head is sorted by and which way, from its lit heading: "total desc". */
    private static String sorted(String head) {
        return "(() => { const b = document.querySelector('" + head + " .sort-h.on');"
                + " return b.innerText.trim().toLowerCase().replace('cb', 'combat').replace('last played', 'seen') + ' ' + b.dataset.sort; })()";
    }

    /** Clicks the heading of {@code head} that reads {@code label}. */
    private void heading(String head, String label) throws Exception {
        browser.eval("[...document.querySelectorAll('" + head + " .sort-h')].find(b => b.innerText.trim().toLowerCase() === '"
                + label.toLowerCase() + "').click()");
    }

    /** The tag of the link under the point {@code dx} in from the left edge of row {@code i} of {@code rows}, half way down. */
    private static String hit(String rows, int i, int dx) {
        return "(() => { const r = document.querySelectorAll('" + rows + "')[" + i + "].getBoundingClientRect();"
                + " return document.elementFromPoint(r.left + " + dx + ", (r.top + r.bottom) / 2)?.closest('a')?.tagName ?? ''; })()";
    }

    /** A point in row {@code i} of {@code rows} off its text: a little in from its left edge, half way down. */
    private static String hitPoint(String rows, int i) {
        return "(() => { const r = document.querySelectorAll('" + rows + "')[" + i + "].getBoundingClientRect();"
                + " return [r.left + 4, (r.top + r.bottom) / 2]; })()";
    }

    /** A mouse's click at the page's point, as a person's lands: on whatever is drawn there. */
    private void click(double x, double y) throws Exception {
        for (String type : List.of("mousePressed", "mouseReleased")) {
            browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", x, "y", y, "button", "left", "clickCount", 1));
        }
    }

    private String characterOf(String account, String realm) throws Exception {
        return f.query("SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm"
                + " WHERE a.username = '" + account + "' AND r.name = '" + realm + "'").getFirst();
    }

    /** A world's fake feed ({@code e2e/fakes.py}), {@code crowd} more players about Lumbridge; its port once it listens. */
    private int feed(int world, String realm, int crowd) throws Exception {
        int port;
        try (ServerSocket s = new ServerSocket(0)) {
            port = s.getLocalPort();
        }
        feeds.add(new ProcessBuilder("python3", "-I", Path.of("frontend/e2e/fakes.py").toAbsolutePath().toString(),
                String.valueOf(port), String.valueOf(world), realm, "640", "--crowd", String.valueOf(crowd))
                .redirectOutput(ProcessBuilder.Redirect.DISCARD)
                .redirectError(ProcessBuilder.Redirect.DISCARD)
                .start());
        int p = port;
        WebFixture.eventually(() -> {
            try (Socket _ = new Socket("127.0.0.1", p)) {
                return true;
            } catch (Exception e) {
                return false;
            }
        }, 15_000, "the feed of world " + world + " up");
        return port;
    }

    /**
     * Wren's user holding {@link #MINE}'s accounts, each with a character in each realm, all offline; worlds 1 and 1001
     * up and linked for the browser client.
     */
    private void seed() throws Exception {
        Accounts accounts = f.operator.accounts();
        Users users = accounts.users();
        long user = Long.parseLong(f.query("SELECT user_id FROM accounts WHERE username = 'Wren'").getFirst());
        for (String name : MINE.keySet()) {
            if (!name.equals("Wren")) {
                accounts.create(name, WebFixture.PASSWORD, "0.0.0.0");
                users.give(name, user);
            }
        }
        Random rng = new Random(7);
        long now = System.currentTimeMillis();
        try (Connection c = f.operator.deployment().db().connection()) {
            Map<String, Integer> realmIds = new LinkedHashMap<>();
            Map<String, Integer> firstWorld = Map.of("radium", 1, "kimchi", 1001);
            for (String r : List.of("radium", "kimchi")) {
                realmIds.put(r, (int) HomeDemoHost.one(c, "SELECT id FROM realms WHERE name = '" + r + "'"));
                try (Statement s = c.createStatement()) {
                    s.execute("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at, link) VALUES ("
                            + firstWorld.get(r) + ", " + realmIds.get(r) + ", '" + firstWorld.get(r) + "', 1, true,"
                            + " now() + interval '1 hour', now(), '" + r + "-1') ON CONFLICT (number) DO UPDATE SET up = true,"
                            + " instance = 1, heartbeat = excluded.heartbeat, link = excluded.link");
                }
            }
            int seq = 0;
            for (Map.Entry<String, Integer> m : MINE.entrySet()) {
                for (String r : realmIds.keySet()) {
                    seq = HomeDemoHost.character(c, m.getKey(), r, realmIds.get(r), 18, m.getValue(), rng,
                            firstWorld.get(r), false, now - 3_600_000L * (1 + seq), user, seq);
                }
            }
            c.commit();
        }
    }
}
