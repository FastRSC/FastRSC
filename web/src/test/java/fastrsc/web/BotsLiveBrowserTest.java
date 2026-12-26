package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.admin.HostedBots;
import fastrsc.server.net.FakeBots;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.SequencedMap;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The bots pages kept live by the realm's JVM (docs/hosted-engine.md §13), in a headless Chromium: a staff member's bot
 * whose row changes in the database shows its new state and reason on the open list at once, with no read of the bots
 * again; the list's status column shows its script's status as it changes; a bot whose owner's latest version does not
 * compile says so on the list and its page, which offer no Update: a bot follows its files of itself (§12.4); its page's
 * strip shows the turn, CPU taken, bucket and tick of each of its ticks as the engine hub posts them, and its Status and
 * Log panels its script's notes, put together from their templates, as they change (§13.1).
 * Run by {@code :web:browserTest}, which needs a Chromium ({@link Chromium}).
 * A deliberate deviation (design §2, D-hosted-engine).
 */
@Tag("browser")
class BotsLiveBrowserTest {

    /** In the page: the map's floors, which the stand-in bake has none of; and how many times the bots were read. */
    private static final String NET = "(() => { const real = window.fetch.bind(window); window.__asked = 0;"
            + " window.fetch = (input, init) => {"
            + "  const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;"
            + "  if (/\\/api\\/map\\/floors$/.test(url)) return Promise.resolve(new Response("
            + "   JSON.stringify({width: 1008, floorHeight: 944}), {headers: {'Content-Type': 'application/json'}}));"
            + "  if (/\\/api\\/me\\/hosted$/.test(url)) window.__asked++;"
            + "  return real(input, init); }; })()";
    /** In the page: the strip's values, by their names. */
    private static final String STRIP = "Object.fromEntries([...document.querySelectorAll('.bt-facts > div')]"
            + ".map(d => [d.querySelector('dt').textContent.trim(), d.querySelector('dd').textContent.trim()]))";

    /** In the page: how many buttons say Update. */
    private static final String UPDATES = "[...document.querySelectorAll('button')].filter(b => b.textContent.trim() === 'Update').length";

    private static final Path SHOTS =
            Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("bots");

    @TempDir
    Path dir;

    private WebFixture f;
    private Chromium browser;
    private @Nullable FakeWorlds worlds;

    @AfterEach
    void down() {
        if (worlds != null) {
            worlds.close();
        }
        if (browser != null) {
            browser.close();
        }
        if (f != null) {
            f.close();
        }
    }

    @Test
    void aStaffMembersBotChangesOnTheOpenListAtOnceAndItsPageShowsEachTicksCpu() throws Exception {
        worlds = new FakeWorlds(() -> f);
        worlds.feed("radium-1", "radium", 1, "--crowd", "0");
        SequencedMap<String, List<Integer>> realms = new LinkedHashMap<>();
        realms.put("radium", List.of(1));
        f = new WebFixture(dir, realms, "map.link_origin = " + worlds.origin());
        f.start();
        f.linked(1, "radium", "radium-1");
        long character = PlayTokenTest.character(f, "Kestrel", "radium");
        long user = Long.parseLong(f.query("SELECT user_id FROM accounts WHERE username = 'Kestrel'").getFirst());
        long version = f.operator.accounts().scripts().write(user, "main.ts", "export function onTick(): Action { return idle(); }\n", 0,
                HostedBots.API).version();
        f.operator.accounts().hosted().assign(user, "radium", "Kestrel", 1, "main.ts",
                new HostedBots.Compiled("{}", new byte[32], 0, Map.of("main.ts", version), Map.of()), "");
        f.query("UPDATE hosted_bots SET desired = 'running', state = 'starting', reason = 'Engine unavailable' RETURNING character_id");

        short realm = Short.parseShort(f.query("SELECT id FROM realms WHERE name = 'radium'").getFirst());
        worlds.owners("radium-1", "radium", realm, f.operator.deployment().db());
        worlds.bots("radium-1", "radium", List.of(new FakeBots.Bot("Kestrel", 1, "running", "", character)));

        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        f.signIn(browser, site, "Kestrel", "/news");

        browser.navigate(site + "/bots/radium");
        browser.eval(NET);
        browser.waitFor("document.querySelector('.bt-state.starting') != null");
        browser.waitFor("/^Killed \\d+ Goblins$/.test(document.querySelector('.bt-status-cell')?.innerText ?? '')");
        String listed = browser.eval("document.querySelector('.bt-status-cell').innerText").asString();
        assertEquals("STRONG", browser.eval("document.querySelector('.bt-status-cell strong')?.tagName").asString(),
                "the template's markdown: " + listed);
        browser.waitFor("document.querySelector('.bt-status-cell').innerText !== " + WebFixture.MAPPER.writeValueAsString(listed));
        shot(browser, "list");
        browser.viewport(390, 844, true);
        browser.waitFor("/^Killed \\d+ Goblins$/.test(document.querySelector('.bt-status-cell')?.innerText ?? '')");
        shot(browser, "list-phone");
        browser.viewport(1440, 900, false);
        browser.eval("window.__asked = 0");
        long t0 = System.nanoTime();
        f.query("UPDATE hosted_bots SET state = 'faulted', reason = 'Script error: boom', desired = 'stopped' RETURNING character_id");
        browser.waitFor("document.querySelector('.bt-state.faulted') != null"
                + " && document.querySelector('.bt-reason')?.innerText === 'Script error: boom'");
        long ms = (System.nanoTime() - t0) / 1_000_000;
        assertEquals(0, browser.eval("window.__asked").asInt(), "no read of the bots again: the change came pushed, in " + ms + " ms");
        String late = "Your latest version of main.ts does not compile, so it runs the one before: main.ts: nope is not defined";
        f.query("UPDATE hosted_bots SET state = 'running', reason = '', desired = 'running', update_error = '" + late
                + "' RETURNING character_id");
        browser.waitFor("document.querySelector('.bt-reason')?.innerText === " + WebFixture.MAPPER.writeValueAsString(late));
        assertEquals(0, browser.eval(UPDATES).asInt(), "no Update on the list");

        browser.navigate(site + "/bots/radium/Kestrel");
        browser.eval(NET);
        browser.waitFor("[...document.querySelectorAll('.bt-fault.warn')].some(e => e.innerText.trim() === "
                + WebFixture.MAPPER.writeValueAsString(late) + ")");
        assertEquals(0, browser.eval(UPDATES).asInt(), "no Update on its page");
        browser.waitFor("(s => ['Turn', 'Taken', 'Bucket', 'Tick'].every(k => s[k] != null && s[k] !== '—'))(" + STRIP + ")");
        String first = browser.eval("JSON.stringify(" + STRIP + ")").asString();
        browser.waitFor("JSON.stringify(" + STRIP + ") !== " + WebFixture.MAPPER.writeValueAsString(first));
        assertEquals(true, browser.eval("Number(" + STRIP + ".Tick.replace(/[^0-9]/g, '')) > 0").asBoolean(), first);

        browser.waitFor("/^Killed \\d+ Goblins$/.test(document.querySelector('.bt-note-card .nt-status')?.innerText ?? '')");
        browser.waitFor("document.querySelectorAll('.bt-log-card .nt-entry').length >= 2");
        String newest = browser.eval("document.querySelector('.bt-log-card .nt-entry').innerText").asString();
        assertEquals(true, newest.matches("(?s)[\\d,]+\\s+Banked [\\d,]+ lobsters"), newest);
        assertEquals("CODE EM", browser.eval("[...document.querySelector('.bt-log-card .nt-entry-text').children]"
                + ".map(e => e.tagName).join(' ')").asString(), "the entry's markdown");
        browser.waitFor("document.querySelector('.bt-log-card .nt-entry').innerText !== " + WebFixture.MAPPER.writeValueAsString(newest));
        shot(browser, "page");
        browser.viewport(390, 844, true);
        shot(browser, "page-phone");
        browser.eval("document.querySelector('.bt-note-card').scrollIntoView({block: 'center'})");
        shot(browser, "page-phone-status");
        browser.eval("document.querySelector('.bt-log-card').scrollIntoView({block: 'center'})");
        shot(browser, "page-phone-log");
    }

    /** A screenshot of the page as it stands, into {@link #SHOTS}. */
    private static void shot(Chromium browser, String name) throws Exception {
        browser.screenshot(Files.createDirectories(SHOTS).resolve(name + ".png"));
    }
}
