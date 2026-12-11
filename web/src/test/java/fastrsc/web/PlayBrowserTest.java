package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.feed.TapWorld;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * Play from the map (docs/2026-11-24-world-map.md §7.8) in a headless Chromium against the website over a real database
 * ({@link WebFixture}): the signed-in owner of a character in an in-process world ({@link TapWorld}, as {@link
 * StockGuiBrowserTest} has it) presses Play. The map link's CONTROL and COMMAND are the page's fake world's: a shim
 * round the page's WebSocket keeps them from the endpoint, records them and answers CONTROL with CONTROLLED, while every
 * other frame goes to the endpoint and back. Granted, the GUI plays (the chat strip); a click on the inventory's lobster
 * sends its Eat; the right-click menu's Drop on the coins sends the drop of the stack; F1 turns the client's interlace on
 * and off; the world's end of the control by the link's rules gives the page back to watching, in a word. The fixture
 * serves no map, so no view and no collision: walks are play/walk.test.ts's and controller.test.ts's, the interlace's
 * mask rsc-map-renderer's. Run by {@code :web:browserTest}; each step's capture is in {@code web/build/browser/play/}.
 */
@Tag("browser")
class PlayBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("play");
    private static final String GUI = "document.querySelector('.r-stock canvas[data-control=stock-gui]')";
    private static final String PLAYING = "document.querySelector('[data-control=playing]')";

    /**
     * The page's WebSocket, its CONTROL and COMMAND frames kept back and recorded in {@code window.__play}: a CONTROL is
     * answered with CONTROLLED {@code __play.answer}, and {@code __play.tell} sends the page another. A frame's head is
     * its type doubled and one added (live/mapWire.ts): CONTROL 45, COMMAND 47, CONTROLLED 49. Each message the endpoint
     * sends is a whole frame, so one more between them reads as the endpoint's own.
     */
    private static final String SHIM = """
            (() => {
              const Real = window.WebSocket;
              const uv = (b, at) => {
                let v = 0, s = 1;
                for (;;) { const c = b[at.i++]; v += (c & 127) * s; if (c < 128) return v; s *= 128; }
              };
              const P = window.__play = {controls: [], commands: [], answer: [0, 0], link: null,
                tell(id, state, code) {
                  P.link.onmessage?.(new MessageEvent('message', {data: new Uint8Array([49, 3, id, state, code]).buffer}));
                }};
              class Link extends Real {
                send(data) {
                  const b = data instanceof Uint8Array ? data : new Uint8Array(data);
                  const at = {i: 0};
                  const head = b.length > 0 && b[0] !== 0x46 ? uv(b, at) : -1;
                  if (head !== 45 && head !== 47) return super.send(data);
                  uv(b, at);
                  const id = uv(b, at);
                  P.link = this;
                  if (head === 47) {
                    P.commands.push(Array.from(b.subarray(at.i)));
                    return;
                  }
                  const world = uv(b, at), n = uv(b, at);
                  P.controls.push([id, world, new TextDecoder().decode(b.subarray(at.i, at.i + n))]);
                  const [state, code] = P.answer;
                  setTimeout(() => P.tell(id, state, code), 0);
                }
              }
              window.WebSocket = Link;
            })();
            """;

    @TempDir
    Path dir;

    private WebFixture f;
    private Chromium browser;
    private @Nullable FakeWorlds worlds;
    private StockGuiBrowserTest.Game game;

    @AfterEach
    void down() {
        if (browser != null) {
            browser.close();
        }
        if (game != null) {
            game.close();
        }
        if (worlds != null) {
            worlds.close();
        }
        if (f != null) {
            f.close();
        }
    }

    @Test
    void playedFromTheMapItsClicksAreTheClientsPackets() throws Exception {
        worlds = new FakeWorlds(() -> f);
        game = new StockGuiBrowserTest.Game(worlds.endpoint("radium-1", "radium"));
        f = WebFixture.gameData(dir, "map.link_origin = " + worlds.origin());
        f.query("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at, link) SELECT 1, id, '1', 1, true,"
                + " now() + interval '1 hour', now(), 'radium-1' FROM realms WHERE name = 'radium' ON CONFLICT (number) DO UPDATE"
                + " SET up = true, instance = 1, heartbeat = excluded.heartbeat, link = excluded.link RETURNING number");
        f.start();
        String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
        browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
        browser.viewport(1440, 900, false);
        f.signIn(browser, site, StockGuiBrowserTest.NAME, "/news");
        browser.send("Page.enable", Map.of());
        browser.send("Page.addScriptToEvaluateOnNewDocument", Map.of("source", SHIM));
        browser.navigate(site + "/map?world=1&pl=" + StockGuiBrowserTest.INDEX + "&follow=1");
        until(GUI + "?.dataset.scale != null");
        assertTrue(browser.eval("window.__play != null").asBoolean(), "the shim round the page's WebSocket");

        // Play: CONTROL for the character on the watched world, granted.
        until("document.querySelector('[data-control=play]') != null");
        browser.click("document.querySelector('[data-control=play]').click()");
        until(PLAYING + "?.dataset.state === 'granted'");
        JsonNode controls = browser.eval("window.__play.controls");
        assertEquals(1, controls.size(), "one CONTROL: " + controls);
        assertEquals(1, controls.get(0).get(1).asInt(), "the watched world");
        assertEquals(StockGuiBrowserTest.NAME, controls.get(0).get(2).asString());

        // The GUI plays: the chat box's strip under it.
        until("getComputedStyle(" + GUI + ".closest('.r-stock').parentElement).getPropertyValue('--stock-chat-h') !== ''");
        shot("granted");

        // The inventory's lobster, slot 2: Eat, its first command (ITEM_COMMAND 90, the slot, one, command 0).
        hover("w - 19", "19");
        until(GUI + ".dataset.tab === 'inventory'");
        press("left", slot(2));
        command(0, 8, 90, 0, 2, 0, 0, 0, 1, 0);

        // The coins' menu, slot 0: Drop drops the stack (246, the slot, 1,000).
        press("right", slot(0));
        until("JSON.parse(" + GUI + ".dataset.menu).some(e => e.label === 'Drop')");
        shot("menu");
        JsonNode drop = browser.eval("JSON.parse(" + GUI + ".dataset.menu).find(e => e.label === 'Drop')");
        press("left", point(drop.get("x").asInt() + "", drop.get("y").asInt() + ""));
        command(0, 7, 246, 0, 0, 0, 0, 3, 232);

        // F1: the client's interlace, which the 3D view's mask takes (data-interlace on the page's grid), and off again.
        String interlaced = "document.querySelector('.ov-grid[data-interlace]') != null";
        assertTrue(!browser.eval(interlaced).asBoolean(), "no interlace before F1");
        key("F1", 112);
        until(interlaced);
        key("F1", 112);
        until("!(" + interlaced + ")");

        // Ended by the link's rules: watching again, in a word.
        int id = controls.get(0).get(0).asInt();
        browser.eval("window.__play.tell(" + id + ", 2, 3)");
        until(PLAYING + " == null");
        until("document.body.innerText.includes('Control ended')");
        shot("ended");
        game.checked();
    }

    /** Waits until {@code bytes} were sent in a COMMAND. */
    private void command(int... bytes) throws Exception {
        StringBuilder b = new StringBuilder();
        for (int v : bytes) {
            b.append(b.isEmpty() ? "" : ",").append(v);
        }
        until("window.__play.commands.some(c => c.join() === '" + b + "')");
    }

    /** Waits for {@code expression} in the page, with the world's failure, if it failed, beside a timeout. */
    private void until(String expression) throws Exception {
        try {
            browser.waitFor(expression);
        } catch (AssertionError e) {
            Throwable t = game.failed.get();
            if (t != null) {
                e.addSuppressed(t);
            }
            e.addSuppressed(new AssertionError("COMMANDs: " + browser.eval("JSON.stringify(window.__play?.commands)")
                    + "; the login: " + browser.eval("fetch('/api/auth/status').then(r => r.text())")));
            throw e;
        }
    }

    /** The middle of inventory slot {@code i} (equipment.ts inventorySlotAt). */
    private double[] slot(int i) throws Exception {
        return point("w - 248 + " + (i % 5 * 49 + 24), "36 + " + (i / 5 * 34 + 17));
    }

    /** The page's point of the GUI's client pixel at ({@code x}, {@code y}), each in terms of its width {@code w} and height {@code h}. */
    private double[] point(String x, String y) throws Exception {
        JsonNode p = browser.eval("(c => { const w = c.width, h = c.height, r = c.getBoundingClientRect(),"
                + " k = r.width / w; return [r.left + ((" + x + ") + 0.5) * k, r.top + ((" + y + ") + 0.5) * k]; })(" + GUI + ")");
        return new double[] {p.get(0).asDouble(), p.get(1).asDouble()};
    }

    private void hover(String x, String y) throws Exception {
        double[] p = point(x, y);
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", p[0], "y", p[1]));
    }

    /** A mouse button pressed and let go at {@code at}. */
    private void press(String button, double[] at) throws Exception {
        browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", at[0], "y", at[1]));
        for (String type : List.of("mousePressed", "mouseReleased")) {
            browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", at[0], "y", at[1], "button", button,
                    "clickCount", 1));
        }
    }

    /** A function key pressed and let go, as a keyboard does. */
    private void key(String key, int code) throws Exception {
        for (String type : List.of("keyDown", "keyUp")) {
            browser.send("Input.dispatchKeyEvent", Map.of("type", type, "key", key, "code", key, "windowsVirtualKeyCode", code));
        }
    }

    private void shot(String name) throws Exception {
        browser.screenshot(SHOTS.resolve(name + ".png"));
    }
}
