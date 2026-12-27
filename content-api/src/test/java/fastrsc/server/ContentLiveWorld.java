package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.Logins;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.testing.TestInputs;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.math.BigInteger;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.Callable;
import java.util.function.Function;

/**
 * A live world of the data root's conf with its content, on its own Postgres, ticking on the wall clock, for the tests of
 * content that drive it through sockets as the custom client. The test capability is on, so a plugin that throws is logged
 * ({@code content: plugin threw}, Failures), and a "not built" refusal is contained. The world logs to standard error
 * ({@code GameWorld.log}), which is kept while it runs. In this package for the server's game-thread hooks. Needs
 * {@code -Dfastrsc.dataRoot}.
 */
public final class ContentLiveWorld implements AutoCloseable {

    private static final String PASSWORD = "password1";
    private static final int CUSTOM_CLIENT = 10010;
    /** The highest NPC id the late authentic clients hold, the limit {@link #loginFrame} declares on an authentic world. */
    private static final int AUTHENTIC_MAX_NPC_ID = 793;

    /** A character to make before the boot: its name, group, tile, and the address it was made and last logged in from. */
    public record Character(String name, int group, int x, int y, String ip) {
        public Character(String name, int group, int x, int y) {
            this(name, group, x, y, "127.0.0.1");
        }
    }

    /**
     * The overrides of a live world: no test capability, so the store answers on its lanes while the tick goes on, as a
     * deployment's does ({@code Handoff.queued}), and no seed, which needs it. Its plugins' failures are not logged.
     */
    public static final Map<String, String> LIVE = Map.of("test_capability", "false", "boot_seed", "");

    /**
     * Ticks of 40 ms, the world's durations ({@code GameWorld.scaledGameMs}) as many ticks as at Jagex's 640, for a test
     * that waits on the world and counts no ticks: a content script's own waits, in ms, run more ticks than at 640.
     */
    public static final Map<String, String> FAST = Map.of("game_tick", "40", "duration_tick", "640");

    /** Ticks of 160 ms, otherwise as {@link #FAST}, for a test that acts in a window a loaded machine's 40 ms could miss. */
    public static final Map<String, String> QUICK = Map.of("game_tick", "160", "duration_tick", "640");

    /** {@link #QUICK} for Cabbage's conf, whose durations are on its own 430 ms tick. */
    public static final Map<String, String> QUICK_CABBAGE = Map.of("game_tick", "160", "duration_tick", "430");

    /** The overrides {@code ticks} and {@code more} together. */
    public static Map<String, String> with(Map<String, String> ticks, Map<String, String> more) {
        Map<String, String> all = new TreeMap<>(ticks);
        all.putAll(more);
        return all;
    }

    private final GameServer server;
    private final RsaKeys keys;
    private final PrintStream savedErr;
    private final ByteArrayOutputStream err;
    private final Database.Config database;
    /** The highest NPC id this world's clients declare: a client of a world with custom NPCs holds them (design §2, U260). */
    private final int maxNpcId;

    private ContentLiveWorld(GameServer server, RsaKeys keys, PrintStream savedErr, ByteArrayOutputStream err, Database.Config database) {
        this.server = server;
        this.keys = keys;
        this.savedErr = savedErr;
        this.err = err;
        this.database = database;
        this.maxNpcId = Math.max(AUTHENTIC_MAX_NPC_ID, server.world().image.definitions().npcs().size() - 1);
    }

    public static ContentLiveWorld boot(Path dir, String conf, Map<String, String> overrides, Character... characters) throws IOException {
        return bootOn(dataRoot(), dir, conf, overrides, characters);
    }

    /** The data root the tests run against, {@code -Dfastrsc.dataRoot}. */
    public static Path dataRoot() {
        return TestInputs.dataRoot();
    }

    /**
     * A world on a data root of the test's own, a copy of {@link #dataRoot} with files added; an override of {@code ""}
     * leaves its key unset.
     */
    public static ContentLiveWorld bootOn(Path dataRoot, Path dir, String conf, Map<String, String> overrides, Character... characters)
            throws IOException {
        return bootOn(dataRoot, dir, conf, overrides, java.util.List.of(), characters);
    }

    /** {@link #boot}, {@code statements} run on the store once the characters are made, before the world boots. */
    public static ContentLiveWorld bootAfter(Path dir, String conf, Map<String, String> overrides, java.util.List<String> statements,
            Character... characters) throws IOException {
        return bootOn(dataRoot(), dir, conf, overrides, statements, characters);
    }

    private static ContentLiveWorld bootOn(Path dataRoot, Path dir, String conf, Map<String, String> overrides, java.util.List<String> statements,
            Character... characters) throws IOException {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("content");
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            for (Character c : characters) {
                offline.store().create(new NewCharacter(c.name(), hash, c.ip(), c.ip(), c.group(), c.x(), c.y(), 0, 1,
                        skills.minLevels().clone(), skills.newXp())).join();
            }
        }
        if (!statements.isEmpty()) {
            try (Database db = Database.open(database)) {
                db.idempotent(c -> {
                    try (java.sql.Statement st = c.createStatement()) {
                        for (String sql : statements) {
                            st.execute(sql);
                        }
                    }
                    return null;
                });
            }
        }
        Map<String, String> all = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "content", "session_id_sender_timer", "0", "test_capability", "true",
                "not_built", "contain", "boot_seed", "1"));
        all.putAll(overrides);
        all.values().removeIf(String::isEmpty);
        PrintStream savedErr = System.err;
        ByteArrayOutputStream err = new ByteArrayOutputStream();
        System.setErr(new PrintStream(new OutputStream() {
            @Override
            public void write(int b) {
                savedErr.write(b);
                synchronized (err) {
                    err.write(b);
                }
            }

            @Override
            public void write(byte[] b, int off, int len) {
                savedErr.write(b, off, len);
                synchronized (err) {
                    err.write(b, off, len);
                }
            }
        }, true, StandardCharsets.ISO_8859_1));
        try {
            GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, all, dir.resolve("logs"));
            server.startLiveTicks();
            return new ContentLiveWorld(server, RsaKeys.load(dataRoot), savedErr, err, database);
        } catch (IOException | RuntimeException e) {
            System.setErr(savedErr);
            throw e;
        }
    }

    /** A player logged in, its world joined, everything the world sends it kept. */
    public Client logIn(String name) throws Exception {
        return logInFrom(name, "127.0.0.1");
    }

    /** {@link #logIn} from the loopback address {@code host}, which the world sees as the player's. */
    public Client logInFrom(String name, String host) throws Exception {
        Client c = taken(connect(host), keys, name, maxNpcId);
        waitFor(() -> of(name, p -> true) != null, name + " in the world");
        return c;
    }

    /** A connection to the world on {@code port} whose login as {@code name} was taken. */
    static Client connect(int port, RsaKeys keys, String name) throws IOException {
        Socket s = new Socket("127.0.0.1", port);
        s.setTcpNoDelay(true);
        s.setSoTimeout(15_000);
        return taken(s, keys, name, AUTHENTIC_MAX_NPC_ID);
    }

    /** {@link #connect} from the loopback address {@code host}, which the world sees as the player's. */
    static Client connectFrom(int port, RsaKeys keys, String name, String host) throws IOException {
        return taken(socketFrom(port, host), keys, name, AUTHENTIC_MAX_NPC_ID);
    }

    /** The answer of the world on {@code port} to a login from the loopback address {@code host}, the connection then closed. */
    static int loginAnswerOn(int port, RsaKeys keys, String name, String host) throws IOException {
        try (Socket s = socketFrom(port, host)) {
            return loginAnswer(s, keys, name, AUTHENTIC_MAX_NPC_ID);
        }
    }

    private static Socket socketFrom(int port, String host) throws IOException {
        Socket s = new Socket();
        s.bind(new java.net.InetSocketAddress(host, 0));
        s.connect(new java.net.InetSocketAddress("127.0.0.1", port));
        s.setTcpNoDelay(true);
        s.setSoTimeout(15_000);
        return s;
    }

    private static Client taken(Socket s, RsaKeys keys, String name, int maxNpcId) throws IOException {
        int answer = loginAnswer(s, keys, name, maxNpcId);
        assertTrue((answer & 0x40) != 0, name + " logged in: " + answer);
        s.setSoTimeout(0);
        return new Client(s);
    }

    /** The world's answer to a login from the loopback address {@code host}, the connection then closed. */
    public int loginAnswerFrom(String name, String host) throws Exception {
        try (Socket s = connect(host)) {
            return loginAnswer(s, keys, name, maxNpcId);
        }
    }

    private Socket connect(String host) throws IOException {
        return socketFrom(server.port(), host);
    }

    private static int loginAnswer(Socket s, RsaKeys keys, String name, int maxNpcId) throws IOException {
        new DataInputStream(s.getInputStream()).readFully(new byte[4]);
        s.getOutputStream().write(loginFrame(name, keys, maxNpcId));
        s.getOutputStream().flush();
        return s.getInputStream().read();
    }

    /**
     * The custom client's login (LoginPacketHandler.java:476-535): the password in an RSA block, the details block, the
     * uid, and the limits the bot's client sends on Uranium (:509-534), but for the highest NPC id, {@code maxNpcId}.
     */
    private static byte[] loginFrame(String name, RsaKeys keys, int maxNpcId) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(0);
        d.writeInt(CUSTOM_CLIENT);
        d.write((name + "\n").getBytes(StandardCharsets.ISO_8859_1));
        d.writeByte(1);
        byte[] padded = String.format("%-20s", PASSWORD).getBytes(StandardCharsets.ISO_8859_1);
        byte[] block = new BigInteger(1, padded).modPow(keys.exponent(), keys.modulus()).toByteArray();
        d.writeShort(block.length);
        d.write(block);
        byte[] details = new BigInteger(1, "test client".getBytes(StandardCharsets.ISO_8859_1)).modPow(keys.exponent(), keys.modulus())
                .toByteArray();
        d.writeShort(details.length);
        d.write(details);
        d.writeLong(0);
        d.writeShort(228);
        d.writeInt(1289);
        d.writeInt(maxNpcId);
        d.writeInt(1188);
        d.writeShort(13);
        d.writeShort(47);
        d.writeByte(17);
        d.writeShort(5);
        d.writeShort(54);
        d.writeShort(24);
        d.writeInt(213);
        d.writeByte(1);
        d.writeShort(6);
        d.writeInt(4);
        d.writeInt(9);
        d.writeInt(14);
        d.writeShort(49);
        d.writeInt(37);
        d.writeByte(0);
        d.writeByte(5);
        d.writeInt(192);
        d.write("63\n".getBytes(StandardCharsets.ISO_8859_1));
        return frame(0, b.toByteArray());
    }

    public static byte[] frame(int opcode, byte... payload) {
        byte[] out = new byte[3 + payload.length];
        int length = payload.length + 1;
        out[0] = (byte) (length >> 8);
        out[1] = (byte) length;
        out[2] = (byte) opcode;
        System.arraycopy(payload, 0, out, 3, payload.length);
        return out;
    }

    /** The world feed; the world boots with one where its overrides set {@code world_feed: on}. */
    public fastrsc.server.feed.WorldFeed worldFeed() {
        return server.worldFeed();
    }

    /** The world's Postgres. */
    public Database.Config database() {
        return database;
    }

    /** {@code work} on the game thread, with the world. */
    public <T> T call(Function<GameWorld, T> work) throws Exception {
        return server.call(() -> work.apply(server.world()), 10_000);
    }

    /** {@code work} on the game thread, with the content API's view of the world, the registry's. */
    public <T> T content(Function<fastrsc.content.api.model.world.World, T> work) throws Exception {
        return server.call(() -> work.apply(((fastrsc.content.runtime.Registry) server.triggersForTest()).world()), 10_000);
    }

    /** What {@code read} makes of the logged-in player of that name, on the game thread; null for none. */
    public <T> T of(String name, Function<Player, T> read) throws Exception {
        return call(world -> {
            Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
            return p == null || !p.loggedIn ? null : read.apply(p);
        });
    }

    /**
     * Puts the named player on the first free tile beside the first NPC of that id, on the game thread, or, where none of
     * them has one, on the nearest free tile within three of the first, from which an action's walk reaches it: the NPC's
     * index and the tile, or null for none. The NPC's walk is stopped and its next put off for 20 ticks, so an action the
     * test sends finds it there: an idle NPC may start a walk on any tick (U193).
     */
    public int[] besideNpc(String name, int npcId) throws Exception {
        return call(world -> {
            Npc first = null;
            for (Npc n : world.npcs) {
                if (n != null && n.id == npcId) {
                    first = first == null ? n : first;
                    int[] tile = beside(world, name, n.x, n.y);
                    if (tile != null) {
                        return hold(world, n, tile);
                    }
                }
            }
            int[] tile = first == null ? null : near(world, name, first.x, first.y);
            return tile == null ? null : hold(world, first, tile);
        });
    }

    private static int[] hold(GameWorld world, Npc n, int[] tile) {
        n.resetPath();
        n.lastMovement = world.gameTime() + 15L * world.gameTick;
        return new int[] {n.index, tile[0], tile[1]};
    }

    /**
     * Puts the named player on the first free tile near that one, on the game thread: one of its four neighbours, else
     * the nearest within three tiles, from which an action's walk reaches it. The tile, or null for none.
     */
    public int[] besideTile(String name, int x, int y) throws Exception {
        return call(world -> near(world, name, x, y));
    }

    private static int[] near(GameWorld world, String name, int x, int y) {
        int[] tile = beside(world, name, x, y);
        for (int r = 1; tile == null && r <= 3; r++) {
            for (int dx = -r; tile == null && dx <= r; dx++) {
                for (int dy = -r; tile == null && dy <= r; dy++) {
                    if (Math.max(Math.abs(dx), Math.abs(dy)) == r && world.traversalMask(x + dx, y + dy) == 0) {
                        tile = place(world, name, x + dx, y + dy);
                    }
                }
            }
        }
        return tile;
    }

    private static int[] beside(GameWorld world, String name, int x, int y) {
        for (int[] d : new int[][] {{0, 1}, {0, -1}, {1, 0}, {-1, 0}}) {
            if (world.traversalMask(x + d[0], y + d[1]) == 0) {
                return place(world, name, x + d[0], y + d[1]);
            }
        }
        return null;
    }

    private static int[] place(GameWorld world, String name, int x, int y) {
        Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
        p.x = x;
        p.y = y;
        world.regions.moved(p);
        return new int[] {x, y};
    }

    /** Waits until {@code n} more ticks have run. */
    public void ticks(int n) throws Exception {
        long until = call(GameWorld::tick) + n;
        waitFor(() -> call(GameWorld::tick) >= until, n + " ticks");
    }

    /** The server's log so far, then the world's lines on standard error. */
    public String log() throws IOException {
        String world;
        synchronized (err) {
            world = err.toString(StandardCharsets.ISO_8859_1);
        }
        return Files.readString(Path.of(server.logFile()), StandardCharsets.ISO_8859_1) + world;
    }

    @Override
    public void close() {
        try {
            server.close();
        } finally {
            System.setErr(savedErr);
        }
    }

    public interface Check {
        boolean holds() throws Exception;
    }

    public static void waitFor(Check check, String what) throws Exception {
        long deadline = System.nanoTime() + 30_000_000_000L;
        while (!check.holds()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what);
            Thread.sleep(50);
        }
    }

    /** A connection whose bytes from the world are read on a thread of its own and kept. */
    public static final class Client implements AutoCloseable {
        private final Socket socket;
        private final ByteArrayOutputStream seen = new ByteArrayOutputStream();
        private volatile boolean closed;

        Client(Socket socket) {
            this.socket = socket;
            Thread.ofVirtual().start(() -> {
                byte[] buf = new byte[4096];
                try {
                    InputStream in = socket.getInputStream();
                    for (int n; (n = in.read(buf)) >= 0; ) {
                        synchronized (seen) {
                            seen.write(buf, 0, n);
                        }
                    }
                } catch (IOException e) {
                    // closed
                }
                closed = true;
            });
        }

        /** Whether the world has closed the connection: everything it sent is in {@link #text}. */
        public boolean closed() {
            return closed;
        }

        /** A custom client's frame: its u16 length, its opcode, its payload. */
        public void send(int opcode, byte... payload) throws IOException {
            socket.getOutputStream().write(frame(opcode, payload));
            socket.getOutputStream().flush();
        }

        /**
         * Frames ({@link #frame}) in one write, which the world reads at once and hands on together: two sends can fall
         * either side of a tick while this thread waits for a core.
         */
        public void sendTogether(byte[]... frames) throws IOException {
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            for (byte[] f : frames) {
                all.write(f);
            }
            socket.getOutputStream().write(all.toByteArray());
            socket.getOutputStream().flush();
        }

        /** A command, {@code ::} not included (custom opcode 38). */
        public void command(String text) throws IOException {
            send(38, (text + "\n").getBytes(StandardCharsets.ISO_8859_1));
        }

        /** Everything the world has sent so far, each byte a character. */
        public String text() {
            synchronized (seen) {
                return seen.toString(StandardCharsets.ISO_8859_1);
            }
        }

        @Override
        public void close() throws IOException {
            socket.close();
        }
    }
}
