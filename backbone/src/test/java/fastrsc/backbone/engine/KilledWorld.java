package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.server.action.Reach;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.Pathing;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.SceneryLoc;
import java.io.BufferedReader;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * A world (Uranium unless {@link #of} names another) in a JVM of its own on the test's Postgres, for the tests of what a
 * world's death leaves stored (docs/item-integrity.md): characters are made and given their tiles, levels and items in the database before the
 * boot, players are driven over real sockets as the custom client, the JVM is killed ({@code SIGKILL}), and the stored
 * characters are counted. Needs {@code -Dfastrsc.dataRoot} and, for the content's plugins, the jar of
 * {@code :backbone:fatJar}.
 */
final class KilledWorld implements AutoCloseable {

    static final int COINS = 10;
    static final int BRONZE_PICKAXE = 156;
    static final int ATTACK = 0;
    static final int STRENGTH = 2;
    static final int DEFENSE = 1;
    static final int HITS = 3;
    static final int MAGIC = 6;

    /** Which world is booted: its conf, its realm, and what of its conf the packets depend on. */
    record Kind(String conf, String realm, boolean dropX, boolean notes) {}

    static final Kind URANIUM = new Kind(Deployed.CONF, Fixtures.RADIUM, false, false);
    /** Parties, drop-X and bank notes ({@code want_parties}, {@code want_drop_x}, {@code want_bank_notes}). */
    static final Kind COLESLAW = new Kind("rsccoleslaw.conf", Fixtures.KIMCHI, true, true);
    /** Cabbage: the auction house too ({@code spawn_auction_npcs}). */
    static final Kind CABBAGE = new Kind("rsccabbage.conf", Fixtures.KIMCHI, true, true);
    /**
     * An auction clerk, in Varrock's east bank by its bankers (NpcLocsAuction.json), and the options packet's kind for the
     * auction house (InterfaceOptions.java).
     */
    static final int AUCTION_CLERK = 795;
    static final int BANKER = 95;
    private static final int INTERFACE_OPTIONS = 199;
    private static final int AUCTION_OPTION = 10;
    /** Outbound: the auction list's clear (SEND_AUCTION_PROGRESS), a message box. */
    static final int AUCTION_LIST = 132;
    static final int BOX = 89;

    private static final int SERVER_INDEX = 25;
    private static final int DROP = 246;
    private static final int TAKE = 247;
    private static final int WALK = 187;
    private static final int TALK = 153;
    private static final int MENU_ANSWER = 116;
    private static final int COMMAND = 38;
    private static final int USE_ON_PLAYER = 113;
    private static final int USE_ON_SCENERY = 115;
    private static final int CAST_ON_GROUND_ITEM = 249;
    private static final int USE_ON_GROUND_ITEM = 53;
    private static final int ATTACK_NPC = 190;
    private static final int SHOP_BUY = 236;
    private static final int SHOP_SELL = 221;
    /** Outbound: a menu, a shop. */
    static final int MENU = 245;
    static final int SHOP = 101;
    private static final Pattern LISTENING = Pattern.compile("world (\\d+) \\(.*\\) listening on (\\d+)");

    final String url;
    /** What the world reaches the database through, once {@link #proxied}; else null. */
    fastrsc.backbone.TcpProxy proxy;
    private final Kind kind;
    private final Path dir;
    private final Path root;
    private final RsaKeys keys;
    /** The world's number in the realm: 1 unless {@link #on} names another. */
    private final int number;
    /** The port on this host the world reaches its database through, a proxy the test cuts, once {@link #through}; else 0. */
    private int through;
    /** Conf settings past the deployment's own, from {@link #overriding}. */
    private String overrides = "";
    /** The world's JVM's heap, {@code -Xmx}. */
    private String heap = "512m";
    private Process world;
    /** Whether {@link #kill} has come since the last boot: game time no longer passes. */
    private volatile boolean killed;
    /** Where the world's logs go: the test's directory unless {@link #logsIn} names another. */
    private Path logs;
    private int port;
    /** Read by a wait on one thread while another boots the world again: a soak's. */
    private final List<Client> clients = new java.util.concurrent.CopyOnWriteArrayList<>();
    private final Map<Client, Integer> index = new java.util.concurrent.ConcurrentHashMap<>();
    /** The last lines of the world's standard output. */
    private final List<String> said = new ArrayList<>();
    /** The world's map as a client holds it, for a route; built when one is first asked for. */
    private GameWorld map;

    private KilledWorld(String url, Kind kind, Path dir, Path root, RsaKeys keys, int number) {
        this.url = url;
        this.kind = kind;
        this.dir = dir;
        this.root = root;
        this.keys = keys;
        this.number = number;
        this.logs = dir;
    }

    /** The characters made, the world not yet booted: what they start with is written first, then {@link #boot}. */
    static KilledWorld with(Path dir, String... names) throws IOException {
        return of(dir, URANIUM, names);
    }

    /** As {@link #with}, on a world of {@code kind}. */
    static KilledWorld of(Path dir, Kind kind, String... names) throws IOException {
        Files.createDirectories(dir);
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accountsOf(url, root, kind.conf(), kind.realm(), names);
        return new KilledWorld(url, kind, dir, root, RsaKeys.load(root), 1);
    }

    /**
     * World {@code number} of {@code kind} on the database at {@code url}, whose characters {@link Deployed#accountsOf}
     * made: two worlds of one realm on one database, a player hopping between them.
     */
    static KilledWorld on(String url, int number, Path dir, Kind kind) throws IOException {
        Files.createDirectories(dir);
        Path root = Deployed.dataRoot();
        return new KilledWorld(url, kind, dir, root, RsaKeys.load(root), number);
    }

    /** The world to reach its database through {@code port} on this host from its next boot: a proxy the test cuts. */
    KilledWorld through(int port) {
        this.through = port;
        return this;
    }

    /** {@code settings}, comma-separated conf settings, on top of the deployment's own from the next boot. */
    KilledWorld overriding(String settings) {
        this.overrides = settings;
        return this;
    }

    /** The world's JVM's {@code -Xmx} from its next boot. */
    KilledWorld heap(String xmx) {
        this.heap = xmx;
        return this;
    }

    /** Where the world's audit log is written (GameServer: {@code audit} beside its log). */
    Path audit() {
        return logs.resolve("audit");
    }

    private static String character(String name) {
        return "(SELECT c.id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = '" + name + "')";
    }

    /** {@code amount} of the item in the next free slot of the stored inventory. */
    KilledWorld give(String name, int id, int amount) {
        Pg.exec(url, "UPDATE characters SET inv_item = inv_item || " + id + ", inv_amount = inv_amount || " + amount
                + ", inv_noted = inv_noted || false, inv_worn = inv_worn || false WHERE id = " + character(name));
        return this;
    }

    KilledWorld at(String name, int x, int y) {
        Pg.exec(url, "UPDATE characters SET x = " + x + ", y = " + y + " WHERE id = " + character(name));
        return this;
    }

    /**
     * The skill at {@code level} of {@code max}, with the experience {@code max} starts at: experience gained in a fight
     * sets the level from it.
     */
    KilledWorld skill(String name, int skill, int level, int max) {
        Pg.exec(url, "UPDATE characters SET skill_cur[" + (skill + 1) + "] = " + level + ", skill_max[" + (skill + 1) + "] = " + max
                + ", skill_xp[" + (skill + 1) + "] = " + fastrsc.server.login.SkillTable.experienceForLevel(max) + " WHERE id = "
                + character(name));
        return this;
    }

    /** The account's staff group ({@code Group}: 7 runs the event commands). */
    KilledWorld group(String name, int group) {
        Pg.exec(url, "UPDATE users SET rank = " + group + " WHERE id = (SELECT a.user_id FROM characters c JOIN accounts a ON a.id = c.account_id"
                + " WHERE c.id = " + character(name) + ")");
        return this;
    }

    /** The character's iron man mode ({@code IronmanMode}: 1 is an iron man). */
    KilledWorld ironMan(String name, int mode) {
        Pg.exec(url, "UPDATE characters SET iron_mode = " + mode + ", iron_restriction = coalesce(iron_restriction, 0),"
                + " iron_hc_death = coalesce(iron_hc_death, 0) WHERE id = " + character(name));
        return this;
    }

    /** The world to reach the database through a proxy of this JVM's, which the test may cut. */
    KilledWorld proxied() throws IOException {
        proxy = new fastrsc.backbone.TcpProxy(Pg.server().getPort());
        return this;
    }

    /** The world's logs in {@code logs} from its next boot. */
    KilledWorld logsIn(Path logs) throws IOException {
        Files.createDirectories(logs);
        this.logs = logs;
        return this;
    }

    /**
     * The world booted; after a {@link #kill}, booted again in place of the dead instance, which it reaps, its clients
     * gone with it. Its metrics endpoint is off, so worlds of tests run at once do not share its port.
     */
    KilledWorld boot() throws Exception {
        Path props = dir.resolve("one.properties");
        String database = url.substring(url.lastIndexOf('/') + 1);
        String reach = through != 0 ? Pg.url(through, database) : proxy == null ? url : Pg.url(proxy.port(), database);
        boolean again = world != null;
        if (again) {
            for (Client c : clients) {
                c.close();
            }
            clients.clear();
            index.clear();
            synchronized (said) {
                said.clear();
            }
        }
        java.util.Properties p = Deployed.propertiesOf(reach, root, logs, number, kind.conf(), kind.realm());
        String at = "world." + number + ".";
        p.setProperty("metrics.listen", "off");
        p.setProperty(at + "take_over", String.valueOf(again));
        if (!overrides.isEmpty()) {
            p.setProperty(at + "overrides", p.getProperty(at + "overrides") + ", " + overrides);
        }
        try (Writer w = Files.newBufferedWriter(props)) {
            p.store(w, "world " + number + " in a JVM of its own, to be killed");
        }
        killed = false;
        // The content is not on the tests' class path: it and its libraries come from the deployment's jar, behind the
        // tests' own classes. Its scripts run on jdk.internal.vm.Continuation.
        Path jar = Path.of("build/libs/fastrsc-deployment.jar").toAbsolutePath();
        if (!Files.isRegularFile(jar)) {
            throw new IllegalStateException("no " + jar + ": the build makes :backbone:fatJar before the tests");
        }
        List<String> command = new ArrayList<>(List.of(ProcessHandle.current().info().command().orElse("java"), "-Xmx" + heap));
        // The test JVM's own extra options (the build's fastrsc.testJvmArgs), its compiler's among them.
        for (String o : System.getProperty("fastrsc.childJvmArgs", "").split(" ")) {
            if (!o.isEmpty()) {
                command.add(o);
            }
        }
        command.addAll(List.of("--enable-native-access=ALL-UNNAMED", "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED", "-cp",
                System.getProperty("java.class.path") + java.io.File.pathSeparator + jar, "fastrsc.backbone.Main", props.toString()));
        world = new ProcessBuilder(command).redirectError(dir.resolve("one.err").toFile()).start();
        CompletableFuture<Integer> listening = new CompletableFuture<>();
        Process child = world;
        Thread.ofVirtual().start(() -> {
            try (BufferedReader r = new BufferedReader(new InputStreamReader(child.getInputStream()))) {
                String line;
                while ((line = r.readLine()) != null) {
                    synchronized (said) {
                        said.add(line);
                        if (said.size() > 60) {
                            said.removeFirst();
                        }
                    }
                    Matcher m = LISTENING.matcher(line);
                    if (m.find()) {
                        listening.complete(Integer.parseInt(m.group(2)));
                    }
                }
                listening.completeExceptionally(new IllegalStateException("the world ended before it listened"));
            } catch (IOException e) {
                listening.completeExceptionally(e);
            }
        });
        port = listening.get(120, TimeUnit.SECONDS);
        return this;
    }

    /** {@code name} logged in from {@code from}, a loopback address, its server index read. */
    Client logIn(String name, String from) throws Exception {
        Client c = Client.connectFrom(port, name, from);
        c.seen = new Client.Seen(kind.notes());
        c.write(Client.loginFrame(name, Deployed.PASSWORD, keys));
        assertEquals(0x40, c.answer() & 0x40, name + " logged in");
        Client.Frame f = c.await(fr -> fr.opcode() == SERVER_INDEX, Duration.ofSeconds(15));
        assertTrue(f != null, name + " was told its index");
        index.put(c, (f.payload()[0] & 0xFF) << 8 | f.payload()[1] & 0xFF);
        clients.add(c);
        return c;
    }

    Client logIn(String name) throws Exception {
        return logIn(name, "127.0.0.1");
    }

    int index(Client c) {
        return index.get(c);
    }

    /** Game time passing, every connection kept alive. */
    void pass(Duration time) throws IOException, InterruptedException {
        long deadline = System.nanoTime() + time.toNanos();
        while (System.nanoTime() < deadline) {
            if (killed) {
                throw new Killed();
            }
            for (Client c : clients) {
                if (!c.ended()) {
                    c.await(f -> false, Duration.ofMillis(300));
                }
            }
        }
    }

    /** The drop of a slot: of one on a drop-X world, else with the padding the custom client sends. */
    void drop(Client c, int slot) throws IOException {
        c.send(DROP, kind.dropX() ? shorts(slot, 0, 1) : shorts(slot, 0));
    }

    /** A walk of one leg, which the server takes in a straight line as far as it goes. */
    void walk(Client c, int x, int y) throws IOException {
        c.send(WALK, shorts(x, y));
    }

    /**
     * Walks to the tile as a client does, by a route round what stands in the way with each of its steps sent: a walk
     * to the tile alone goes straight at it and stops at the first thing in the way (Walking.addStep).
     */
    void walkTo(Client c, int x, int y) throws IOException {
        List<int[]> route = route(c.seen.x(), c.seen.y(), x, y);
        int[] first = route.isEmpty() ? new int[] {x, y} : route.get(0);
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeShort(first[0]);
        d.writeShort(first[1]);
        for (int[] step : route.subList(Math.min(1, route.size()), route.size())) {
            d.writeByte(step[0] - first[0]);
            d.writeByte(step[1] - first[1]);
        }
        c.send(WALK, b.toByteArray());
    }

    /** Scenery a command put up in the world, put on the map too, so that a route goes round it. */
    void scenery(int id, int x, int y) throws IOException {
        map().sceneryChanges.register(new SceneryLoc(id, x, y, 0, 0));
    }

    private GameWorld map() throws IOException {
        if (map == null) {
            map = map(root, kind);
        }
        return map;
    }

    /** The world of the kind on the data root, its map and its scenery, for routes; no tick runs on it. */
    static GameWorld map(Path root, Kind kind) throws IOException {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(root.resolve("connections.conf"))
                .read(root.resolve(kind.conf())), root, kind.conf());
        return new GameWorld(config, WorldImage.build(root, config), Streams.seeded(1), 0, config.game().gameTick());
    }

    /**
     * The tiles from one to the other, the first excluded, each a step north, south, east or west that a player's walk
     * takes (Pathing.checkAdjacentForPlayer), within the view around the first.
     */
    private List<int[]> route(int fromX, int fromY, int toX, int toY) throws IOException {
        List<int[]> route = route(map(), fromX, fromY, (x, y) -> x == toX && y == toY);
        if (route == null) {
            throw new AssertionError("no route from " + fromX + ", " + fromY + " to " + toX + ", " + toY);
        }
        return route;
    }

    /** A tile a route may end on. */
    private interface Goal {
        boolean at(int x, int y);
    }

    /** As {@link #route(int, int, int, int)} on {@code m}, to the nearest tile that is a goal; empty when the first is; null for none. */
    private static List<int[]> route(GameWorld m, int fromX, int fromY, Goal goal) {
        Pathing pathing = new Pathing(m);
        Player walker = new Player("route", 0, SkillTable.of(m.config).count(), 0);
        int reach = 16;
        int side = 2 * reach + 1;
        int[] cameFrom = new int[side * side];
        Arrays.fill(cameFrom, -1);
        ArrayDeque<int[]> open = new ArrayDeque<>();
        cameFrom[reach * side + reach] = reach * side + reach;
        open.add(new int[] {fromX, fromY});
        int[][] moves = {{0, -1}, {0, 1}, {-1, 0}, {1, 0}};
        while (!open.isEmpty()) {
            int[] at = open.poll();
            if (goal.at(at[0], at[1])) {
                List<int[]> route = new ArrayList<>();
                for (int[] t = at; t[0] != fromX || t[1] != fromY; ) {
                    route.add(0, t);
                    int from = cameFrom[(t[1] - fromY + reach) * side + t[0] - fromX + reach];
                    t = new int[] {fromX - reach + from % side, fromY - reach + from / side};
                }
                return route;
            }
            for (int[] move : moves) {
                int x = at[0] + move[0];
                int y = at[1] + move[1];
                if (Math.abs(x - fromX) > reach || Math.abs(y - fromY) > reach) {
                    continue;
                }
                int cell = (y - fromY + reach) * side + x - fromX + reach;
                walker.x = at[0];
                walker.y = at[1];
                if (cameFrom[cell] == -1 && pathing.checkAdjacentForPlayer(walker, at[0], at[1], x, y)) {
                    cameFrom[cell] = (at[1] - fromY + reach) * side + at[0] - fromX + reach;
                    open.add(new int[] {x, y});
                }
            }
        }
        return null;
    }

    /** The server index of an NPC of the id, once one is in the client's view. */
    int npc(Client c, int id) throws Exception {
        until(() -> c.seen.npc(id) != -1, c, "sees NPC " + id);
        return c.seen.npc(id);
    }

    /** Where an item of the id lies, once one is in the client's view. */
    Client.Lying lying(Client c, int id) throws Exception {
        until(() -> c.seen.lying(id) != null, c, "sees item " + id + " on the ground");
        return c.seen.lying(id);
    }

    void died(Client c) throws Exception {
        until(() -> c.seen.died(), c, "dies");
    }

    void heard(Client c, String text) throws Exception {
        until(() -> c.seen.heard(text) != null, c, "is told \"" + text + "\"");
    }

    /**
     * The next frame of {@code c}'s that matches, within {@code within}, while every other client of the world heartbeats
     * as {@link #pass} keeps them: a client that sends nothing for 30 s is logged out (GameStateUpdater.java:116-118).
     */
    private Client.Frame await(Client c, java.util.function.Predicate<Client.Frame> match, Duration within)
            throws IOException, InterruptedException {
        long deadline = System.nanoTime() + within.toNanos();
        while (true) {
            long left = deadline - System.nanoTime();
            if (left <= 0) {
                return null;
            }
            Client.Frame f = c.await(match, Duration.ofNanos(Math.min(left, TimeUnit.SECONDS.toNanos(1))));
            if (f != null || c.ended()) {
                return f;
            }
            for (Client o : clients) {
                if (o != c && !o.ended()) {
                    try {
                        o.heartbeat();
                    } catch (IOException e) {
                        // the server closed it: what that client waits for next says so
                    }
                }
            }
        }
    }

    /**
     * Talks to the NPC until its menu comes, answers it, and waits for {@code then}, a frame's opcode; -1 for none. Each try
     * first walks, as a client does, to a tile the NPC can be talked to from ({@link #approach}): the talk alone has the
     * server follow it in a straight line (Mob.walkToEntity, Mob.java:715-721), which stops at the first thing in the way,
     * and an NPC that wanders may stand where no straight line from the client reaches it.
     */
    void talk(Client c, int npcId, int answer, int then) throws Exception {
        npc(c, npcId);
        for (int i = 0; i < 10; i++) {
            int index = approach(c, npcId);
            c.send(TALK, shorts(index));
            if (await(c, f -> f.opcode() == MENU, Duration.ofSeconds(6)) != null) {
                c.send(MENU_ANSWER, (byte) answer);
                if (then < 0) {
                    return;
                }
                assertTrue(await(c, f -> f.opcode() == then, Duration.ofSeconds(15)) != null,
                        c.name + " got frame " + then + " after its answer; " + c.seen.describe());
                return;
            }
        }
        throw new AssertionError(c.name + " never got NPC " + npcId + "'s menu; " + c.seen.describe() + said());
    }

    /**
     * The NPC of the id in view with the shortest route to a tile it can be talked to from ({@link #talkRoute}), once the
     * client stands there; the nearest NPC of the id, where it stands now, when none can be reached.
     */
    private int approach(Client c, int id) throws Exception {
        int index = -1;
        List<int[]> best = null;
        for (Client.Npc n : c.seen.npcs(id)) {
            List<int[]> route = talkRoute(map(), c.seen.x(), c.seen.y(), n.x(), n.y());
            if (route != null && (best == null || route.size() < best.size())) {
                best = route;
                index = n.index();
            }
        }
        if (best == null) {
            return c.seen.npc(id);
        }
        if (!best.isEmpty()) {
            int[] spot = best.getLast();
            walkTo(c, spot[0], spot[1]);
            until(() -> c.seen.x() == spot[0] && c.seen.y() == spot[1], c, "stands at " + spot[0] + ", " + spot[1] + " to talk to NPC " + id);
        }
        return index;
    }

    /**
     * The route from a tile to the nearest one an NPC standing at {@code npcX, npcY} can be talked to from: within one tile
     * of it, not under it, with nothing between that stops a projectile (NpcTalkTo.java:40-41, WalkToMobAction.java:44-45);
     * empty when the first tile is one, null for none.
     */
    static List<int[]> talkRoute(GameWorld m, int fromX, int fromY, int npcX, int npcY) {
        Reach reach = new Reach(m);
        return route(m, fromX, fromY, (x, y) -> (x != npcX || y != npcY) && Math.max(Math.abs(x - npcX), Math.abs(y - npcY)) <= 1
                && reach.adjacentDistance(x, y, npcX, npcY, true, false));
    }

    void attackNpc(Client c, int index) throws IOException {
        c.send(ATTACK_NPC, shorts(index));
    }

    /** The auction house opened by an auction clerk's menu (Auctioneers.java:35-60): its list comes. */
    void openAuction(Client c) throws Exception {
        talk(c, AUCTION_CLERK, 0, AUCTION_LIST);
    }

    /**
     * A collection asked of a banker, its menu's last answer where the auction house and bank PINs are on
     * (Bankers.java:46-51, Bank.java:725-726): what it sends comes once its operation answers.
     */
    void collect(Client c) throws Exception {
        talk(c, BANKER, 3, -1);
    }

    /** The auction house's option {@code action} with its ints (InterfaceOptionHandler.java:259-354). */
    void auction(Client c, int action, int... ints) throws IOException {
        c.write(auctionFrame(action, ints));
    }

    /** The frame of {@link #auction}, for a write that carries another frame with it, so both come in one tick. */
    static byte[] auctionFrame(int action, int... ints) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(AUCTION_OPTION);
        d.writeByte(action);
        for (int v : ints) {
            d.writeInt(v);
        }
        return Client.frame(INTERFACE_OPTIONS, b.toByteArray());
    }

    /** A {@code ::} command, without its colons. */
    void command(Client c, String line) throws IOException {
        c.send(COMMAND, (line + "\n").getBytes(java.nio.charset.StandardCharsets.ISO_8859_1));
    }

    void useOnPlayer(Client c, Client on, int slot) throws IOException {
        c.send(USE_ON_PLAYER, shorts(index(on), slot));
    }

    void useOnScenery(Client c, int x, int y, int slot) throws IOException {
        c.send(USE_ON_SCENERY, shorts(x, y, slot));
    }

    void useOnGroundItem(Client c, int x, int y, int slot, int id) throws IOException {
        c.send(USE_ON_GROUND_ITEM, shorts(x, y, slot, id));
    }

    void castOnGroundItem(Client c, int spell, int x, int y, int id) throws IOException {
        c.send(CAST_ON_GROUND_ITEM, shorts(spell, x, y, id));
    }

    /** One of the item sold to the open shop; the middle field, the stock the client saw, goes unread. */
    void sell(Client c, int id) throws IOException {
        c.send(SHOP_SELL, shorts(id, 0, 1));
    }

    void buy(Client c, int id) throws IOException {
        c.send(SHOP_BUY, shorts(id, 0, 1));
    }

    interface Act {
        void run() throws Exception;
    }

    /** Does {@code act} until the world tells the client its inventory changed (53, 90, 123). */
    void untilPackChanges(Client c, String what, Act act) throws Exception {
        int before = c.seen.packChanges();
        for (int i = 0; i < 15; i++) {
            act.run();
            for (int wait = 0; wait < 10; wait++) {
                if (c.seen.packChanges() > before) {
                    return;
                }
                pass(Duration.ofMillis(300));
            }
        }
        throw new AssertionError(c.name + "'s inventory never changed: " + what + "; " + c.seen.describe() + said());
    }

    /** Walks to the item where it lies and asks for it, until it is in the client's pack. */
    void fetch(Client c, int id) throws Exception {
        Client.Lying l = lying(c, id);
        fetch(c, id, l.x(), l.y());
    }

    /** The item of the id on that tile, once {@code c} sees it there. */
    void fetch(Client c, int id, int x, int y) throws Exception {
        until(() -> c.seen.lying(id, x, y), c, "sees item " + id + " on the ground at " + x + ", " + y);
        untilPackChanges(c, "taking item " + id + " at " + x + ", " + y, () -> {
            walkTo(c, x, y);
            pass(Duration.ofSeconds(2));
            take(c, x, y, id);
        });
    }

    void take(Client c, int x, int y, int id) throws IOException {
        c.send(TAKE, shorts(x, y, id));
    }

    /** Asks for the item until the world tells the client its inventory changed (53, 90): the item is in its pack. */
    void takeUntilTaken(Client c, int x, int y, int id) throws Exception {
        for (int i = 0; i < 15; i++) {
            take(c, x, y, id);
            if (c.await(f -> f.opcode() == 90 || f.opcode() == 53, Duration.ofSeconds(2)) != null) {
                return;
            }
            pass(Duration.ofMillis(300));
        }
        throw new AssertionError(c.name + " never took the item at " + x + ", " + y + "; " + c.seen.describe() + said());
    }

    /** Logs out and waits for the final save: the character's session free. */
    void logOut(Client c, String name) throws Exception {
        assertTrue(c.logOut(Duration.ofSeconds(30)), name + " logged out");
        clients.remove(c);
        until(() -> {
            try {
                return Pg.one(url, "SELECT count(*) FROM game_sessions s JOIN characters c ON c.account_id = s.account_id WHERE c.id = "
                        + character(name) + " AND s.world IS NULL") == 1;
            } catch (IllegalStateException e) {
                // The database down a moment (a restart the test makes): not yet.
                return false;
            }
        }, name + "'s final save");
    }

    interface Check {
        boolean holds() throws Exception;
    }

    /** The end of what the world wrote, for a failure's message. */
    String said() {
        StringBuilder b = new StringBuilder("\nthe world's last lines:");
        synchronized (said) {
            for (String line : said) {
                b.append('\n').append(line);
            }
        }
        try {
            List<String> err = Files.readAllLines(dir.resolve("one.err"));
            for (String line : err.subList(Math.max(0, err.size() - 60), err.size())) {
                b.append('\n').append(line);
            }
        } catch (IOException e) {
            b.append("\n(its standard error could not be read: ").append(e).append(')');
        }
        return b.toString();
    }

    void until(Check check, String what) throws Exception {
        until(check, () -> what);
    }

    /** As {@link #until(Check, String)}, with what the client has seen by then in the failure's message. */
    private void until(Check check, Client c, String what) throws Exception {
        until(check, () -> c.name + " " + what + "; " + c.seen.describe());
    }

    private void until(Check check, java.util.function.Supplier<String> what) throws Exception {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
        while (!check.holds()) {
            assertTrue(System.nanoTime() < deadline, () -> "timed out waiting: " + what.get() + said());
            pass(Duration.ofMillis(300));
        }
    }

    /** {@code kill -9}: no tick more, nothing more written. Safe from another thread than the one driving the clients. */
    void kill() throws InterruptedException {
        killed = true;
        if (world != null) {
            world.destroyForcibly().waitFor(30, TimeUnit.SECONDS);
        }
    }

    boolean killed() {
        return killed;
    }

    /** What a wait for game time throws once the world is killed, so a script driving it ends at once. */
    static final class Killed extends RuntimeException {
        Killed() {
            super("the world was killed");
        }
    }

    /**
     * Until no connection but the test's own is open on the database: what the killed world had sent is done, committed
     * or rolled back, before anything is counted.
     */
    void quiet() throws InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
        while (Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND pid <> pg_backend_pid()") > 0) {
            assertTrue(System.nanoTime() < deadline, "the killed world's connections still open after 30 s");
            Thread.sleep(100);
        }
    }

    /** The SQL sum of the item's amounts in every container of the characters {@code and} narrows. */
    private static String items(int id, String and) {
        return "(SELECT coalesce(sum(u.a), 0) FROM characters c, unnest(c.inv_item, c.inv_amount) u (i, a) WHERE u.i = " + id + and + ")"
                + " + (SELECT coalesce(sum(u.a), 0) FROM characters c, unnest(c.eq_item, c.eq_amount) u (i, a) WHERE u.i = " + id + and + ")"
                + " + (SELECT coalesce(sum(u.a), 0) FROM characters c JOIN character_banks b ON b.character_id = c.id,"
                + " unnest(b.item, b.amount) u (i, a) WHERE u.i = " + id + and + ")";
    }

    /** How many of the item the character is stored with, in every container. */
    long stored(String name, int id) {
        return Pg.one(url, "SELECT " + items(id, " AND c.id = " + character(name)));
    }

    /** How many of the item the realm is stored with: every character's, and the auction house's listings and claims. */
    long stored(int id) {
        return Pg.one(url, "SELECT " + items(id, "")
                + " + (SELECT coalesce(sum(amount_left), 0) FROM auctions WHERE item_id = " + id + " AND NOT sold_out)"
                + " + (SELECT coalesce(sum(amount), 0) FROM auction_claims WHERE item_id = " + id + " AND NOT claimed)");
    }

    /** The transaction that last wrote the character's head row. */
    long writer(String name) {
        return Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + character(name));
    }

    static byte[] shorts(int... values) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        for (int v : values) {
            d.writeShort(v);
        }
        return b.toByteArray();
    }

    /** A trade's or a duel's offer of one item: the count, then the id, the amount and the note flag. */
    static byte[] offer(int id, int amount) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(1);
        d.writeShort(id);
        d.writeInt(amount);
        d.writeShort(0);
        return b.toByteArray();
    }

    @Override
    public void close() throws IOException {
        for (Client c : clients) {
            c.close();
        }
        if (world != null) {
            world.destroyForcibly();
        }
        if (proxy != null) {
            proxy.close();
        }
    }
}
