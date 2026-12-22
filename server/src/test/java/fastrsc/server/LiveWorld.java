package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.Logins;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.Callable;

/**
 * A live world of the data root's conf on its own Postgres, ticking on the wall clock, for the tests that drive one
 * through sockets as the custom client and look at it on its game thread. Needs {@code -Dfastrsc.dataRoot}.
 */
final class LiveWorld implements AutoCloseable {

    /** A character to make before the boot: its name, group and tile. */
    record Character(String name, int group, int x, int y) {}

    final GameServer server;
    private final RsaKeys keys;
    /** The world's database, for a test that looks at what is stored or stands in the store's way. */
    final Database.Config database;

    private LiveWorld(GameServer server, RsaKeys keys, Database.Config database) {
        this.server = server;
        this.keys = keys;
        this.database = database;
    }

    /** A connection of the test's own to the world's database. */
    java.sql.Connection sql() throws java.sql.SQLException {
        return java.sql.DriverManager.getConnection(database.url(), database.user(), database.password());
    }

    /** The first column of the first row of {@code sql}, as a long. */
    long one(String sql) throws java.sql.SQLException {
        try (java.sql.Connection c = sql(); java.sql.Statement s = c.createStatement(); java.sql.ResultSet rs = s.executeQuery(sql)) {
            rs.next();
            return rs.getLong(1);
        }
    }

    void exec(String sql) throws java.sql.SQLException {
        try (java.sql.Connection c = sql(); java.sql.Statement s = c.createStatement()) {
            s.execute(sql);
        }
    }

    static LiveWorld boot(Path dir, String conf, Map<String, String> overrides, Character... characters) throws IOException {
        return boot(dir, conf, overrides, store -> {}, characters);
    }

    /** {@code before} runs on the store once the characters are made, before the world boots. */
    static LiveWorld boot(Path dir, String conf, Map<String, String> overrides,
            java.util.function.Consumer<fastrsc.server.persist.CharacterStore> before, Character... characters) throws IOException {
        Path dataRoot = TestWorld.dataRoot();
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("live");
        String hash = BCrypt.hashpw(LiveLoadTest.PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (Character c : characters) {
                store.create(new NewCharacter(c.name(), hash, "127.0.0.1", "127.0.0.1", c.group(), c.x(), c.y(), 0, 1,
                        skills.minLevels().clone(), skills.newXp())).join();
            }
            before.accept(store);
        }
        Map<String, String> all = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "live", "session_id_sender_timer", "0"));
        all.putAll(overrides);
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, all, dir.resolve("logs"));
        LiveWorld live = new LiveWorld(server, RsaKeys.load(dataRoot), database);
        server.exit = status -> live.exitStatus = status;
        server.startLiveTicks();
        return live;
    }

    /** The highest item id the next logins' clients say they know (LoginPacketHandler.java:509-534). */
    int maxItemId = 1289;

    /** A connection whose session id has been read. */
    Socket connect() throws IOException {
        Socket s = new Socket("127.0.0.1", server.port());
        s.setTcpNoDelay(true);
        s.setSoTimeout(15_000);
        new DataInputStream(s.getInputStream()).readFully(new byte[4]);
        return s;
    }

    /**
     * The custom client's login frame for {@code name} (LoginPacketHandler.java:476-535), with the limits the bot's client
     * sends on Uranium (LoginPacketHandler.java:509-534), so an item it is given reaches its inventory.
     */
    byte[] loginFrame(String name) throws IOException {
        byte[] login = LiveLoadTest.loginFrame(name, keys);
        java.io.ByteArrayOutputStream b = new java.io.ByteArrayOutputStream();
        java.io.DataOutputStream d = new java.io.DataOutputStream(b);
        d.write(login, 3, login.length - 3);
        d.writeShort(228);
        d.writeInt(maxItemId);
        d.writeInt(793);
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
        return LiveLoadTest.frame(login[2], b.toByteArray());
    }

    /** A player logged in, its world joined, everything the world sends it kept. */
    Client logIn(String name) throws Exception {
        return logIn(name, name);
    }

    /** A login by {@code name} that joins the world as {@code joinsAs}. */
    Client logIn(String name, String joinsAs) throws Exception {
        Socket s = connect();
        s.getOutputStream().write(loginFrame(name));
        s.getOutputStream().flush();
        int answer = s.getInputStream().read();
        assertTrue((answer & 0x40) != 0, name + " logged in: " + answer);
        s.setSoTimeout(0);
        Client c = new Client(s);
        waitFor(() -> online(joinsAs) != null, joinsAs + " in the world");
        return c;
    }

    /** {@code work} on the game thread. */
    <T> T call(Callable<T> work) throws Exception {
        return server.call(work, 10_000);
    }

    /** The logged-in player of that name, null for none. */
    Player online(String name) throws Exception {
        return call(() -> player(name));
    }

    /** What {@code read} makes of the logged-in player of that name, on the game thread; null for none. */
    <T> T of(String name, java.util.function.Function<Player, T> read) throws Exception {
        return call(() -> {
            Player p = player(name);
            return p == null ? null : read.apply(p);
        });
    }

    /** On the game thread. */
    private Player player(String name) {
        Player p = server.world().onlinePlayer.apply(Logins.usernameToHash(name));
        return p != null && p.loggedIn ? p : null;
    }

    long tick() throws Exception {
        return call(() -> server.world().tick());
    }

    /** The game thread held between two ticks, at {@code tick}, until {@code release} is counted down. */
    record Hold(long tick, java.util.concurrent.CountDownLatch release) {}

    /** Holds the game thread until the returned hold's latch is counted down; returns once it is held. */
    Hold hold() throws InterruptedException {
        java.util.concurrent.CountDownLatch held = new java.util.concurrent.CountDownLatch(1);
        java.util.concurrent.CountDownLatch release = new java.util.concurrent.CountDownLatch(1);
        long[] at = {0};
        Thread.ofPlatform().daemon().start(() -> {
            try {
                server.call(() -> {
                    at[0] = server.world().tick();
                    held.countDown();
                    release.await();
                    return null;
                }, 120_000);
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        });
        held.await();
        return new Hold(at[0], release);
    }

    /** How many reads from {@code c} wait for the game thread. */
    long readsWaiting(Client c) {
        int port = c.socket.getLocalPort();
        return server.waiting(e -> e instanceof fastrsc.server.net.NetEvent.Read r && r.connection().clientPort() == port);
    }

    /** Waits until {@code n} more ticks have run. */
    void ticks(int n) throws Exception {
        long until = tick() + n;
        waitFor(() -> tick() >= until, n + " ticks");
    }

    /** The server's log so far. */
    String log() throws IOException {
        return Files.readString(Path.of(server.logFile()), StandardCharsets.ISO_8859_1);
    }

    /** The status the world exited with when it failed fast ({@code GameServer.failFast}); 0 while it has not. */
    volatile int exitStatus;

    /** What the world's membership checks found at each tick's end: none while every structure agrees. */
    java.util.List<String> membershipFailures() throws Exception {
        return call(() -> java.util.List.copyOf(server.membershipFailures));
    }

    @Override
    public void close() {
        java.util.List<String> wrong;
        try {
            wrong = server.failedFast() ? java.util.List.copyOf(server.membershipFailures) : membershipFailures();
        } catch (Exception e) {
            wrong = java.util.List.of();
        }
        server.close();
        assertTrue(wrong.isEmpty(), "the world's structures disagreed on who was in it: " + wrong);
    }

    interface Check {
        boolean holds() throws Exception;
    }

    static void waitFor(Check check, String what) throws Exception {
        long deadline = System.nanoTime() + 20_000_000_000L;
        while (!check.holds()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what);
            Thread.sleep(50);
        }
    }

    /** A connection whose bytes from the world are read on a thread of its own and kept. */
    static final class Client implements AutoCloseable {
        final Socket socket;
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

        /** A custom client's frame: its u16 length, its opcode, its payload. */
        void send(int opcode, byte... payload) throws IOException {
            socket.getOutputStream().write(LiveLoadTest.frame(opcode, payload));
            socket.getOutputStream().flush();
        }

        /** A command, {@code ::} not included. */
        void command(String text) throws IOException {
            send(38, (text + "\n").getBytes(StandardCharsets.ISO_8859_1));
        }

        /** Everything the world has sent so far, each byte a character. */
        String text() {
            synchronized (seen) {
                return seen.toString(StandardCharsets.ISO_8859_1);
            }
        }

        /** Whether the world has closed the connection. */
        boolean closed() {
            return closed;
        }

        @Override
        public void close() throws IOException {
            socket.close();
        }
    }
}
