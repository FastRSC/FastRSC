package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.testing.LiveRoot;
import fastrsc.server.GameServer;
import fastrsc.server.GameServers;
import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Player;
import java.io.Reader;
import java.net.ServerSocket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Properties;
import java.util.concurrent.CopyOnWriteArrayList;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.JsonNode;

/**
 * The map's Walk to (docs/2026-11-24-world-map.md §7.8) in a headless Chromium, end to end: the website over a real
 * database and radium's real bake ({@link WebFixture#realBake}), and a world of the realm booted in this JVM on that
 * database as a deployment boots one ({@link Worlds}), with its content, its map links on the JVM's WebSocket endpoint.
 * Kestrel's character, offline in Varrock, its ghost on the map, is played by the map's address ({@code play=}): the
 * world logs it in for the page's CONTROL, and the page's COMMANDs are what it plays.
 * {@link ThroughADoor}: Walk to a room of a house in Varrock, three regions away, whose shortest way in is a closed door:
 * the route drawn, the walk's legs sent, the door's Open once the walk reached it, and the world's character through the
 * door's tile into the room and on to the tile, the walk's bar gone on arrival. {@link Cancel}: from that room, Walk to a
 * tile far off, then Cancel: the bar gone, the walk to the character's own tile sent, and the character still, short of
 * the tile.
 * The page's WebSocket is the browser's own; a recorder beside it keeps a copy of each COMMAND it sends. Run by
 * {@code :web:browserTest}; each step's capture is in {@code web/build/browser/walk-to/}.
 */
class WalkToBrowserTest {

    private static final Path SHOTS = Path.of(System.getProperty("fastrsc.browserShots", "build/browser")).resolve("walk-to");
    private static final String NAME = StockGuiBrowserTest.NAME;
    private static final String GUI = "document.querySelector('.r-stock canvas[data-control=stock-gui]')";
    private static final String BAR = "document.querySelector('[data-control=walk-to]')";
    /** The walk's route still to walk on the 2D map, in its colour (play/WalkToUi.tsx PATH_STYLE). */
    private static final String ROUTE = "document.querySelector('#map path[stroke=\"#4da3ff\"]')";

    private record Tile(int x, int z) {
        int distance(Tile o) {
            return Math.max(Math.abs(x - o.x), Math.abs(z - o.z));
        }
    }

    /** Where the walk through the door starts: region (3, 11), 48 tiles a side. */
    private static final Tile START = new Tile(145, 541);
    /** A room's tile, in region (2, 10). */
    private static final Tile TARGET = new Tile(111, 522);
    /** The door's tile: a closed Door (boundary 2) on its edge to the room, the walk's way in from {@link #START}. */
    private static final Tile DOOR = new Tile(114, 523);
    private static final int DOOR_DIR = 1;
    /** The room's tile through the door. */
    private static final Tile INSIDE = new Tile(113, 523);
    /** Where the walk Cancel stops is to, from {@link #TARGET}: back out of the door and on, in region (2, 11). */
    private static final Tile AWAY = new Tile(100, 540);
    /** Level 40's experience, 37,224, in the quarter points a character's skill_xp counts. */
    private static final long XP_40 = 37_224L * 4;

    /**
     * The custom client's ops (play/encode.ts): a walk to a tile, a walk to what is on one (a boundary's, say), and a
     * boundary's first command.
     */
    private static final int WALK = 187;
    private static final int WALK_TO_ENTITY = 16;
    private static final int BOUNDARY_COMMAND1 = 14;

    /**
     * A recorder beside the page's WebSocket: each COMMAND's packets kept in {@code window.__sent}, every frame sent on as
     * it was. A frame's head is its type doubled and one added (live/mapWire.ts): COMMAND 47, then its length and the
     * control's id before the packets.
     */
    private static final String RECORDER = """
            (() => {
              const Real = window.WebSocket;
              const uv = (b, at) => {
                let v = 0, s = 1;
                for (;;) { const c = b[at.i++]; v += (c & 127) * s; if (c < 128) return v; s *= 128; }
              };
              const sent = window.__sent = [];
              class Link extends Real {
                send(data) {
                  const b = data instanceof Uint8Array ? data : new Uint8Array(data);
                  const at = {i: 0};
                  if (b.length > 0 && b[0] !== 0x46 && uv(b, at) === 47) {
                    uv(b, at);
                    uv(b, at);
                    sent.push(Array.from(b.subarray(at.i)));
                  }
                  return super.send(data);
                }
              }
              window.WebSocket = Link;
            })();
            """;

    /** A class of its own, so a test JVM runs it beside the other: the walk through the door. */
    static final class ThroughADoor extends Played {

        ThroughADoor() {
            super("door");
        }

        @Test
        void aWalkToCrossesRegionsThroughADoor() throws Exception {
            play(START);
            walkTo(TARGET);
            until(ROUTE + "?.getAttribute('d')?.length > 20");
            shot("walking");
            eventually(() -> TARGET.equals(at()), 90_000, "Kestrel at " + TARGET);
            until(BAR + " == null");
            shot("arrived");
            List<Tile> path = List.copyOf(walked);
            int door = path.indexOf(DOOR);
            int inside = path.indexOf(INSIDE);
            assertTrue(door > 0 && inside > door && path.indexOf(TARGET) > inside,
                    "through the door's tile " + DOOR + " into the room's " + INSIDE + " and on to " + TARGET + ": " + path);
            List<int[]> sent = sent();
            int open = -1;
            for (int i = 0; i < sent.size(); i++) {
                int[] c = sent.get(i);
                if (c[0] == BOUNDARY_COMMAND1 && c[1] == DOOR.x() && c[2] == DOOR.z() && c[3] == DOOR_DIR) {
                    open = i;
                    break;
                }
            }
            assertTrue(open > 1, "the door's Open sent after the walk's legs: " + ops(sent));
            assertTrue(sent.subList(0, open).stream().filter(c -> walk(c[0])).count() >= 2,
                    "the legs to the door: " + ops(sent));
            assertTrue(walk(sent.get(open - 1)[0]), "the walk to the door just before its Open: " + ops(sent));
        }
    }

    /** A class of its own, so a test JVM runs it beside the other: Cancel. */
    static final class Cancel extends Played {

        Cancel() {
            super("cancel");
        }

        @Test
        void cancelStopsAWalkTo() throws Exception {
            play(TARGET);
            walkTo(AWAY);
            eventually(() -> {
                Tile now = at();
                return now != null && now.distance(TARGET) >= 3;
            }, 30_000, "Kestrel under way");
            int before = sent().size();
            browser.click(BAR + ".querySelector('[data-control=walk-to-cancel]').click()");
            until(BAR + " == null");
            Tile stopped = still();
            shot("cancelled");
            assertTrue(stopped.distance(AWAY) > 10, "stopped short of " + AWAY + ", at " + stopped);
            List<int[]> all = sent();
            List<int[]> after = all.subList(before, all.size());
            assertTrue(after.stream().anyMatch(c -> c[0] == WALK && c.length == 3 && new Tile(c[1], c[2]).distance(stopped) <= 2),
                    "the walk to the character's own tile: " + ops(after));
        }
    }

    /** Kestrel played from the map on a world of radium's, and what a test of it reads and does. */
    @Tag("browser")
    abstract static class Played {

        @TempDir
        Path dir;

        /** The folder of this class's captures, under {@link #SHOTS}. */
        private final String shots;
        private WebFixture f;
        Chromium browser;
        private @Nullable Worlds worlds;
        /** The character's tiles in the world, each as it moved onto it. */
        final List<Tile> walked = new CopyOnWriteArrayList<>();
        private volatile boolean watching = true;

        Played(String shots) {
            this.shots = shots;
        }

        @AfterEach
        void down() {
            watching = false;
            if (browser != null) {
                browser.close();
            }
            if (worlds != null) {
                worlds.close();
            }
            if (f != null) {
                f.close();
            }
        }

        /** The world up, Kestrel's character saved at {@code start}, and played from the map once the world has it there. */
        void play(Tile start) throws Exception {
            int endpoint;
            try (ServerSocket s = new ServerSocket(0)) {
                endpoint = s.getLocalPort();
            }
            f = WebFixture.realBake(dir, "map.link_origin = ws://127.0.0.1:" + endpoint);
            worlds = Worlds.boot(DeploymentConfig.of(world(endpoint), dir));
            GameServer server = worlds.worlds().getFirst().server();
            // The boot made the realm's character of each account; Kestrel's saved where the test starts, logged in before
            // (one never logged in starts on the realm's new tile, its look still to pick). Its attack, defence, strength
            // and hits at 40, combat level 46: an aggressive NPC attacks a character under twice its level and one
            // (NpcAi.aggressiveCheck), and the mugger of level 10 that wanders by (105, 528), beside both walks, would a
            // new character's 3 as its wander met it.
            assertEquals(1, f.query("UPDATE characters ch SET x = " + start.x() + ", y = " + start.z() + ","
                    + " skill_cur[1:4] = ARRAY[40, 40, 40, 40], skill_max[1:4] = ARRAY[40, 40, 40, 40],"
                    + " skill_xp[1:4] = ARRAY[" + XP_40 + ", " + XP_40 + ", " + XP_40 + ", " + XP_40 + "]::bigint[],"
                    + " last_login_ws = extract(epoch from now())::bigint - 86400 FROM accounts a"
                    + " WHERE a.id = ch.account_id AND a.username = '" + NAME + "' RETURNING ch.id").size(),
                    "Kestrel's character");
            f.start();
            String site = "http://127.0.0.1:" + Objects.requireNonNull(f.web).port();
            browser = Chromium.launch(Files.createDirectories(dir.resolve("profile")));
            browser.viewport(1920, 1080, false);
            f.signIn(browser, site, NAME, "/news");
            browser.send("Page.enable", Map.of());
            browser.send("Page.addScriptToEvaluateOnNewDocument", Map.of("source", RECORDER));

            // The 2D map over the walks' ends, Kestrel's ghost where its save stands; then played.
            browser.navigate(site + "/map?world=1&tab=map&x=128&z=532&zoom=60");
            until("window.__mapTilePoint != null && (window.__mapGhosts?.() ?? []).some(g => g.name === '" + NAME + "')");
            shot("ghost");
            browser.navigate(site + "/map?world=1&tab=map&play=" + NAME + "&x=128&z=532&zoom=60");
            until("document.querySelector('[data-control=playing]')?.dataset.state === 'granted'");
            until(GUI + "?.dataset.scale != null");
            Thread.ofVirtual().start(() -> watch(server));
            eventually(() -> start.equals(at()), 30_000, "Kestrel in the world at " + start);
            shot("playing");
        }

        /**
         * The deployment of the fixture's database with its world 1 on the game's data root, live ({@link LiveRoot}), its
         * map links on the JVM's WebSocket endpoint {@code radium-1} at {@code endpoint}, as the fixture's website names
         * them.
         */
        private Properties world(int endpoint) throws Exception {
            Properties p = new Properties();
            try (Reader r = Files.newBufferedReader(f.operatorProperties)) {
                p.load(r);
            }
            p.setProperty("database.pool", "8");
            p.setProperty("world.1.data_root", LiveRoot.of(fastrsc.testing.TestInputs.dataRoot()).toString());
            p.setProperty("world.1.log_dir", Files.createDirectories(dir.resolve("logs")).toString());
            p.setProperty("world.1.overrides", "server_port=0, stop_countdown_seconds=0, fastrsc_websocket=true,"
                    + " upstream_websocket=false, fastrsc_websocket_port=" + endpoint + ", fastrsc_websocket_name=radium-1,"
                    + " enforce_custom_client_version=false");
            return p;
        }

        /** Keeps {@link #walked} as the world moves the character, until the test ends. */
        private void watch(GameServer server) {
            while (watching) {
                try {
                    Tile t = server.call(() -> {
                        Player p = GameServers.world(server).onlinePlayer.apply(Logins.usernameToHash(NAME));
                        return p != null && p.loggedIn ? new Tile(p.x, p.y) : null;
                    }, 5_000);
                    if (t != null && (walked.isEmpty() || !walked.getLast().equals(t))) {
                        walked.add(t);
                    }
                    Thread.sleep(50);
                } catch (Exception e) {
                    return;
                }
            }
        }

        @Nullable Tile at() {
            return walked.isEmpty() ? null : walked.getLast();
        }

        /** Where the character stands once it has not moved for three ticks. */
        Tile still() throws Exception {
            long end = System.currentTimeMillis() + 15_000;
            Tile last = at();
            int size = walked.size();
            long since = System.currentTimeMillis();
            while (System.currentTimeMillis() < end) {
                Thread.sleep(100);
                if (walked.size() != size) {
                    size = walked.size();
                    last = at();
                    since = System.currentTimeMillis();
                } else if (System.currentTimeMillis() - since >= 3 * 640) {
                    return Objects.requireNonNull(last);
                }
            }
            throw new AssertionError("Kestrel never stood still: " + walked);
        }

        /** Walk to {@code t} from the world's menu: a right click on the tile, then its Walk to, until the walk's bar shows. */
        void walkTo(Tile t) throws Exception {
            String menu = "";
            String under = "";
            for (int i = 0; i < 20; i++) {
                double[] p = tilePoint(t);
                browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", p[0], "y", p[1]));
                browser.eval("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))");
                under = browser.eval("(e => e ? e.tagName + '.' + e.className : 'nothing')(document.elementFromPoint("
                        + p[0] + ", " + p[1] + "))").asString();
                press("right", p);
                browser.eval("new Promise(r => setTimeout(r, 200))");
                menu = browser.eval(GUI + "?.dataset.menu ?? ''").asString();
                if (menu.contains("\"Walk to\"")) {
                    JsonNode entry = browser.eval("JSON.parse(" + GUI + ".dataset.menu).find(e => e.label === 'Walk to')");
                    press("left", guiPoint(entry.get("x").asInt(), entry.get("y").asInt()));
                    for (int j = 0; j < 20; j++) {
                        if (browser.eval(BAR + " != null").asBoolean()) {
                            return;
                        }
                        browser.eval("new Promise(r => setTimeout(r, 150))");
                    }
                }
                browser.eval("new Promise(r => setTimeout(r, 500))");
            }
            shot("failed");
            throw new AssertionError("no Walk to " + t + " at " + java.util.Arrays.toString(tilePoint(t)) + ", over " + under
                    + "; the menu " + menu + "; the screen " + browser.eval(GUI + "?.dataset.screen ?? 'none'") + "; sent "
                    + ops(sent()));
        }

        /** The page's point of the GUI's client pixel at ({@code x}, {@code y}). */
        private double[] guiPoint(int x, int y) throws Exception {
            JsonNode p = browser.eval("(c => { const r = c.getBoundingClientRect(), k = r.width / c.width;"
                    + " return [r.left + (" + x + " + 0.5) * k, r.top + (" + y + " + 0.5) * k]; })(" + GUI + ")");
            return new double[] {p.get(0).asDouble(), p.get(1).asDouble()};
        }

        private double[] tilePoint(Tile t) throws Exception {
            JsonNode p = browser.eval("window.__mapTilePoint(" + t.x() + ", " + t.z() + ")");
            return new double[] {p.get(0).asDouble(), p.get(1).asDouble()};
        }

        /** A mouse button pressed and let go at {@code at}. */
        private void press(String button, double[] at) throws Exception {
            browser.send("Input.dispatchMouseEvent", Map.of("type", "mouseMoved", "x", at[0], "y", at[1]));
            for (String type : List.of("mousePressed", "mouseReleased")) {
                browser.send("Input.dispatchMouseEvent", Map.of("type", type, "x", at[0], "y", at[1], "button", button,
                        "clickCount", 1));
            }
        }

        /**
         * Each packet the page sent in a COMMAND, by its op and then its fields: a walk's tile ({@code x}, {@code z}), a
         * boundary command's tile and side; a walk with turns has their count after its tile.
         */
        List<int[]> sent() throws Exception {
            List<int[]> out = new ArrayList<>();
            for (JsonNode command : browser.eval("window.__sent")) {
                int[] b = new int[command.size()];
                for (int i = 0; i < b.length; i++) {
                    b[i] = command.get(i).asInt();
                }
                for (int at = 0; at + 3 <= b.length; ) {
                    int length = b[at] << 8 | b[at + 1];
                    int op = b[at + 2];
                    int end = at + 2 + length;
                    if (walk(op)) {
                        int turns = (length - 5) / 2;
                        out.add(turns == 0 ? new int[] {op, u16(b, at + 3), u16(b, at + 5)}
                                : new int[] {op, u16(b, at + 3), u16(b, at + 5), turns});
                    } else if (op == BOUNDARY_COMMAND1) {
                        out.add(new int[] {op, u16(b, at + 3), u16(b, at + 5), b[at + 7]});
                    } else {
                        out.add(new int[] {op});
                    }
                    at = end;
                }
            }
            return out;
        }

        /** Waits for {@code expression} in the page, with where the character went and what the page sent beside a timeout. */
        void until(String expression) throws Exception {
            try {
                browser.waitFor(expression);
            } catch (AssertionError e) {
                shot("failed");
                e.addSuppressed(new AssertionError("walked " + walked + "; the bar: "
                        + browser.eval("(" + BAR + ")?.innerText ?? 'none'") + "; sent " + ops(sent())));
                throw e;
            }
        }

        void eventually(java.util.function.BooleanSupplier done, long ms, String what) throws Exception {
            long end = System.currentTimeMillis() + ms;
            while (!done.getAsBoolean()) {
                if (System.currentTimeMillis() > end) {
                    shot("failed");
                    throw new AssertionError(what + ": walked " + walked + "; the bar: "
                            + browser.eval("(" + BAR + ")?.innerText ?? 'none'") + "; sent " + ops(sent()));
                }
                Thread.sleep(100);
            }
        }

        void shot(String name) throws Exception {
            browser.screenshot(SHOTS.resolve(shots).resolve(name + ".png"));
        }
    }

    private static boolean walk(int op) {
        return op == WALK || op == WALK_TO_ENTITY;
    }

    private static int u16(int[] b, int at) {
        return b[at] << 8 | b[at + 1];
    }

    private static String ops(List<int[]> sent) {
        List<String> out = new ArrayList<>();
        for (int[] c : sent) {
            out.add(java.util.Arrays.toString(c));
        }
        return String.join(" ", out);
    }
}
