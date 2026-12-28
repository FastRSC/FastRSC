package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * The page the bot engine on a player's machine serves (web/frontend/src/local, docs/self-hosted-bots.md §5), in a
 * headless Chromium, on a stand-in of the engine's port ({@link LocalEnginePort}) whose answers and events are those of
 * {@code bot-lang-rs/engine/tests/vectors/local-source-shapes.json}, which the engine is held to: opened from the
 * launcher with the secret in its fragment, the page keeps it for the tab and takes it off the address, and sends it on
 * every call; a bot that waits to log in again shows Parked on the list; a bot's page shows the CPU its turns take and
 * its tick, with no turn, nor bucket; the lab, opened at {@code /lab} as the launcher's Edit scripts opens it, runs the
 * script of the scripts folder on a character with Run on my machine, the engine's {@code /bots/run}, says the folder's
 * sync with the account as {@code GET /bots} gives it (a conflict's copy the account's, kept until deleted; a file kept
 * on the machine alone), and offers Update file on a file of an earlier bot API, saying why the engine could not. Opened
 * with no secret, it says where to open it from.
 * Run by {@code :web:browserTest}, which needs a Chromium ({@link Chromium}).
 */
@Tag("browser")
class LocalPageBrowserTest {

    private static final Path VECTORS = Path.of("..", "bot-lang-rs", "engine", "tests", "vectors", "local-source-shapes.json");
    /** The port's secret: as the engine draws one, 16 random bytes in hex. */
    private static final String SECRET = drawn();
    private static final Path SHOTS =
            Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("local");
    private static String drawn() {
        byte[] b = new byte[16];
        new SecureRandom().nextBytes(b);
        return HexFormat.of().formatHex(b);
    }

    /** In the page: the strip's values, by their names. */
    private static final String STRIP = "Object.fromEntries([...document.querySelectorAll('.bt-facts > div')]"
            + ".map(d => [d.querySelector('dt').textContent.trim(), d.querySelector('dd').textContent.trim()]))";

    @TempDir
    Path dir;

    private LocalEnginePort port;
    private Chromium browser;

    @AfterEach
    void down() throws Exception {
        if (browser != null) {
            browser.close();
        }
        if (port != null) {
            port.close();
        }
    }

    @Test
    void thePageShowsTheEnginesBotsParkedAndTheirCpuAndRunsTheLabsScriptOnTheMachine() throws Exception {
        JsonNode v = WebFixture.MAPPER.readTree(Files.readString(VECTORS));
        ObjectNode bot = ((ObjectNode) v.get("hostedBot").deepCopy())
                .put("realm", "radium").put("character", "Wren").put("entry", "main.ts")
                .put("state", "parked").put("reason", "Waiting to log in again");
        bot.putObject("files");
        String hosted = "{\"bots\":[" + bot + "],\"running\":1}";
        ObjectNode file = ((ObjectNode) v.get("scriptFile").deepCopy()).put("path", "main.ts");
        ObjectNode scripts = (ObjectNode) v.get("scripts").deepCopy();
        scripts.putArray("files").add(file);
        String text = "export const scriptConfig: ScriptConfig = {};\nexport function onTick(): Action { return idle(); }\n";

        port = new LocalEnginePort(Path.of(System.getProperty("fastrsc.web.localPage")).toAbsolutePath(), SECRET);
        port.answers.put("GET /api/me", ME);
        port.answers.put("GET /api/site", "{\"providers\":[],\"onlineLimit\":0,\"realms\":[]}");
        port.answers.put("GET /api/realms", "[{\"key\":\"radium\",\"name\":\"Radium\",\"root\":\"\",\"baked\":false,\"worlds\":[1]}]");
        port.answers.put("GET /api/me/hosted", hosted);
        port.answers.put("GET /api/me/scripts", scripts.toString());
        port.answers.put("GET /api/folder/files", "{\"files\":[{\"path\":\"main.ts\",\"rev\":\"1\"}],\"dirs\":[],\"open\":null}");
        port.answers.put("GET /api/folder/files/main.ts", text);
        port.answers.put("POST /bots/run", "{}");
        port.answers.put("GET /bots", "{\"version\":\"0\",\"outdated\":false,\"bots\":[],\"sync\":{\"state\":\"on\","
                + "\"conflicts\":[{\"path\":\"main.ts\",\"copy\":\"main (account).ts\"}],"
                + "\"local\":[{\"path\":\"big.ts\",\"why\":\"past 128 KiB\"}]}}");
        port.answers.put("GET /api/folder/apis", "{\"api\":5,\"earlier\":{\"main.ts\":0}}");
        port.answers.put("POST /api/folder/update", "bot.wallAt not called");
        port.statuses.put("POST /api/folder/update", 422);
        // A status of one template line, as a script's bot.setStatus makes it.
        JsonNode said = WebFixture.MAPPER.readTree("{\"md\":false,\"lines\":[{\"t\":0,\"v\":[\"willows\"]}]}");
        JsonNode templates = WebFixture.MAPPER.readTree("[[\"Chopping \",\"\"]]");
        ObjectNode status = ((ObjectNode) v.get("botStatus").deepCopy()).put("name", "Wren");
        status.set("status", said);
        status.set("templates", templates);
        port.opening = List.of(event("hosted", hosted), event("botStatus", status.toString()));
        CountDownLatch watched = new CountDownLatch(1);
        port.heard = live -> {
            if (live.message().contains("\"watch\"")) {
                ObjectNode whole = ((ObjectNode) v.get("bot").deepCopy()).put("name", "Wren").put("state", "parked")
                        .put("tick", 0);
                whole.set("status", said);
                whole.set("templates", templates);
                for (String k : List.of("cpu", "lines", "vars", "why")) {
                    whole.remove(k);
                }
                live.send().accept(event("bot", whole.toString()));
                watched.countDown();
            }
        };

        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        Files.createDirectories(SHOTS);

        browser.navigate(port.origin() + "/bots/radium");
        browser.waitFor("document.querySelector('.bl-none') != null");
        assertEquals("Open this page from the launcher's Bots panel.",
                browser.eval("document.querySelector('.bl-none').textContent").asString());
        assertTrue(port.calls.isEmpty(), "no call without the secret: " + port.calls);

        browser.navigate(port.origin() + "/#" + SECRET);
        browser.waitFor("location.pathname === '/bots'");
        assertEquals("", browser.eval("location.hash").asString(), "the secret taken off the address");
        browser.navigate(port.origin() + "/bots/radium");
        browser.waitFor("document.querySelector('.bt-state.parked') != null");
        assertEquals("Parked", browser.eval("document.querySelector('.bt-state.parked').textContent.trim()").asString());
        assertTrue(browser.eval("document.querySelector('.bt-state.parked').getBoundingClientRect().left > 400").asBoolean(),
                "the list laid out in its columns, as the website's");
        browser.waitFor("[...document.querySelectorAll('.bt-reason')].some(e => e.innerText.trim() === 'Waiting to log in again')");
        shot("list");

        browser.navigate(port.origin() + "/bots/radium/Wren");
        browser.waitFor("document.querySelector('.bt-facts') != null");
        assertTrue(watched.await(20, TimeUnit.SECONDS), "the page watches the bot");
        port.send(event("bot", "{\"name\":\"Wren\",\"world\":1,\"tick\":1000,\"state\":\"running\",\"why\":\"\"}"));
        for (int tick = 1; tick <= 3; tick++) {
            port.send(event("bot", "{\"name\":\"Wren\",\"world\":1,\"tick\":" + (1000 + tick)
                    + ",\"cpu\":{\"turn\":\"ran\",\"taken\":" + (12340 + tick) + "}}"));
        }
        browser.waitFor("(s => s.CPU === '12,343' && s.Tick === '1,003')(" + STRIP + ")");
        browser.waitFor("document.querySelector('.bt-note-card')?.innerText.includes('Chopping willows')");
        String strip = browser.eval("JSON.stringify(" + STRIP + ")").asString();
        for (String gone : List.of("Turn", "Taken", "Bucket")) {
            assertTrue(!browser.eval("(" + STRIP + ")['" + gone + "'] != null").asBoolean(), gone + " not shown: " + strip);
        }
        shot("bot");

        browser.navigate(port.origin() + "/lab?script=main.ts");
        browser.waitFor("location.pathname === '/lab/bots' && location.search === '?script=main.ts'");
        String run = "[...document.querySelectorAll('.bl-use')].find(b => b.textContent.trim() === 'Run on my machine')";
        browser.waitFor("(" + run + ")?.disabled === false");
        assertEquals(0, browser.eval("document.querySelectorAll('.bl-world, .bl-char, .bl-primary, .bl-diag').length").asInt(),
                "no world in the page: the engine's");
        clickOn(run);
        clickOn("[...document.querySelectorAll('.pk-pop .pk-row')].find(r => r.textContent.includes('Wren'))");
        clickOn("[...document.querySelectorAll('.bl-use-pop button')].find(b => b.textContent.trim() === 'Run on Wren')");
        browser.waitFor("document.querySelector('.bl-use-done') != null");
        assertEquals(List.of("{\"character\":\"Wren\",\"realm\":\"radium\",\"world\":1,\"script\":\"main.ts\"}"),
                port.bodies("POST", "/bots/run"));

        browser.waitFor("document.querySelector('.bl-tree-note')?.innerText.includes("
                + "\"main.ts changed elsewhere: the account's is main (account).ts\")");
        assertEquals(0, browser.eval("document.querySelectorAll('.bl-tree-note .bl-tree-x').length").asInt(),
                "the account's copy stays until it is deleted");
        assertEquals("Not saved", browser.eval("document.querySelector('.bl-sync').innerText.trim()").asString());
        String update = "[...document.querySelectorAll('.bl-upgrade button')].find(b => b.textContent.trim() === 'Update file')";
        browser.waitFor("(" + update + ")?.disabled === false");
        assertTrue(browser.eval("document.querySelector('.bl-upgrade').innerText.includes('Written for an earlier bot API')")
                .asBoolean());
        clickOn(update);
        browser.waitFor("document.querySelector('.bl-upgrade-stuck')?.innerText === 'Not updated: bot.wallAt not called'");
        assertEquals(List.of("{\"path\":\"main.ts\"}"), port.bodies("POST", "/api/folder/update"));
        shot("lab");
        assertEquals(List.of(), port.refused, "every call carried the secret");
        assertTrue(port.calls.stream().noneMatch(c -> c.contains(" /api/lab/")), "no world asked for: " + port.calls);
    }

    /** The user Wren, with the character Wren on radium, as the engine's {@code /api/me} answers. */
    private static final String ME = "{\"user\":{\"label\":\"Wren\",\"rank\":0,\"groupName\":\"\",\"bannedUntil\":0,"
            + "\"banReason\":null,\"muteExpires\":0,\"globalMute\":0,\"createdMs\":0,"
            + "\"onlineLimit\":{\"online\":{},\"limit\":0,\"override\":null},\"nextCreateMs\":0,\"logins\":[],"
            + "\"accounts\":[{\"name\":\"Wren\",\"createdMs\":0,\"characters\":[{\"realm\":\"radium\",\"totalLevel\":30,"
            + "\"combatLevel\":3,\"questPoints\":0,\"online\":null,\"lastSeenMs\":0,\"lastWorld\":null}]}]},"
            + "\"needsFirstCharacter\":false,\"session\":{\"via\":\"engine\",\"staff\":false,\"capabilities\":[],\"expiresMs\":0}}";

    private static String event(String name, String data) {
        return "{\"event\":\"" + name + "\",\"data\":" + data + "}";
    }

    /** A mouse's click on the middle of the element {@code expression} names. */
    private void clickOn(String expression) throws Exception {
        browser.waitFor("(" + expression + ") instanceof Element");
        String at = browser.eval("(e => { e.scrollIntoView({block: 'nearest'}); const r = e.getBoundingClientRect();"
                + " return [r.x + r.width / 2, r.y + r.height / 2].join(','); })(" + expression + ")").asString();
        double x = Double.parseDouble(at.split(",")[0]);
        double y = Double.parseDouble(at.split(",")[1]);
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", x, "y", y));
        for (String type : List.of("mousePressed", "mouseReleased")) {
            browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", x, "y", y, "button", "left", "clickCount", 1));
        }
    }

    private void shot(String name) throws Exception {
        browser.screenshot(SHOTS.resolve(name + ".png"));
    }
}
