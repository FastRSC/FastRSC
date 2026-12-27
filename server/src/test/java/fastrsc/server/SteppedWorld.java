package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.Logins;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.EngineFrames;
import fastrsc.server.ops.InboundLog;
import fastrsc.server.ops.InboundRecords;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedGenerator;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * A world of the data root's {@code uranium.conf} stepped tick by tick in lockstep, its players either custom clients on
 * sockets or seats of one hosted engine link (docs/hosted-engine.md), in memory or on the Unix socket of
 * {@code hosted_engine_socket} by its {@link Carrier}, each kind sending the same commands
 * through its own path. Each step keeps what the world did: the PID order the tick ran under, the players whose packets
 * it handled in the order it handled them (the world's inbound log, read as the game thread wrote it), its digest, and
 * each socket's bytes of the tick. Needs {@code -Dfastrsc.dataRoot}.
 */
final class SteppedWorld implements AutoCloseable {

    static final long CLOCK_ORIGIN = 1_794_618_000_000L;
    /** The world's {@code client_version}, a custom client's, which its seats log in as too. */
    static final int CLIENT_VERSION = 10009;
    static final String PASSWORD = "password1";
    private static final long TIMEOUT_MS = 30_000;
    private static final int INBOUND_RING = 4 << 20;
    private static volatile String passwordHash;

    /** A character to make before the boot. */
    record Character(String name, int x, int y) {}

    /**
     * What carries the engine's link: memory, as the recorder and the replay host it, or the world's
     * {@code hosted_engine_socket}, as an engine in a process of its own reaches it. Both carry the same bytes.
     */
    enum Carrier {
        MEMORY, SOCKET
    }

    /** A packet the world handled: its player's name, opcode, inbound-log flags and payload as the log keeps it. */
    record Handled(String name, int opcode, int flags, byte[] payload) {}

    /** One tick as the world ran it. */
    record Tick(long tick, List<String> pidOrder, List<Handled> handled, byte[] digest) {}

    final GameServer server;
    final Database.Config database;
    final Carrier carrier;
    private int link;
    /** On the socket: the link's connection, what it read, the bytes written to it, and its TICK frames read. */
    private java.nio.channels.SocketChannel channel;
    private final ByteArrayOutputStream socketIn = new ByteArrayOutputStream();
    private long socketWritten;
    private long socketBase;
    private int socketTicks;
    private final Path socketDir;
    private final Map<String, Client> clients = new LinkedHashMap<>();
    private final EngineFrames.Out entries = new EngineFrames.Out();
    private int entryCount;
    private int seats;
    /** The PID order the next tick runs under, as the last step left it. */
    private int[] nextOrder;
    final List<Tick> ticks = new ArrayList<>();
    /** The sessions attached and let go of, {@code "attach 3"} or {@code "detach 3"} with the connection's ordinal, oldest first. */
    final List<String> sessions = new ArrayList<>();
    /** Each step's bytes the link wrote, as they came, whole frames or not. */
    final List<byte[]> linkBytes = new ArrayList<>();
    /** The controls the link wrote, {@code kind seat code} each, oldest first, until {@link #controls} takes them. */
    private final List<String> controls = new ArrayList<>();

    private SteppedWorld(GameServer server, Database.Config database, Carrier carrier, Path socketDir) throws Exception {
        this.server = server;
        this.database = database;
        this.carrier = carrier;
        this.socketDir = socketDir;
        server.call(() -> {
            server.world().inbound = new InboundLog(INBOUND_RING, null);
            return null;
        }, TIMEOUT_MS);
        nextOrder = server.call(() -> server.world().pid.order().clone(), TIMEOUT_MS);
        // The link opens first and says HELLO, whatever kinds the players are, so every player's connection has the
        // same accept ordinal in every run of a scenario. A link on the socket takes none: the one it would have is taken
        // and let go, so that the players' are the same on either carrier.
        if (carrier == Carrier.SOCKET) {
            server.engineClose(server.engineOpen());
        }
        openLink();
    }

    /** The engine's link opened on the carrier and greeted. */
    private void openLink() throws IOException {
        wire = new fastrsc.server.net.HostedWire.EngineEnd();
        if (carrier == Carrier.MEMORY) {
            link = server.engineOpen();
        } else {
            channel = java.nio.channels.SocketChannel.open(java.net.StandardProtocolFamily.UNIX);
            channel.connect(java.net.UnixDomainSocketAddress.of(socketDir.resolve(SOCKET)));
            java.nio.channels.SocketChannel ch = channel;
            synchronized (socketIn) {
                socketIn.reset();
                socketTicks = 0;
                socketBase = server.engineLinksRead();
                socketWritten = 0;
            }
            Thread.ofVirtual().start(() -> {
                java.nio.ByteBuffer buf = java.nio.ByteBuffer.allocate(1 << 16);
                try {
                    while (ch.read(buf.clear()) >= 0) {
                        synchronized (socketIn) {
                            socketIn.write(buf.array(), 0, buf.position());
                            socketIn.notifyAll();
                        }
                    }
                } catch (IOException e) {
                    // closed
                }
            });
        }
        linkWrite(wire.write(EngineFrames.frame(EngineFrames.HELLO, new EngineFrames.Out().u16(EngineFrames.PROTOCOL).toByteArray())));
    }

    /** The socket's file in the world's socket directory. */
    private static final String SOCKET = "engine.sock";

    /** The engine's bytes on the link. */
    private void linkWrite(byte[] b) {
        if (carrier == Carrier.MEMORY) {
            server.engineWrite(link, b);
            return;
        }
        try {
            java.nio.ByteBuffer bb = java.nio.ByteBuffer.wrap(b);
            while (bb.hasRemaining()) {
                channel.write(bb);
            }
        } catch (IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
        socketWritten += b.length;
    }

    /**
     * What the link wrote in the tick just run, fed to the wire: in memory all of it at once; on the socket, until its
     * TICK frame of the tick came.
     */
    private byte[] linkRead() throws InterruptedException {
        ByteArrayOutputStream read = new ByteArrayOutputStream();
        java.util.function.Consumer<EngineFrames.Frame> take = f -> fromEngine.writeBytes(EngineFrames.frame(f.type(), f.body()));
        if (carrier == Carrier.MEMORY) {
            byte[] engine;
            while ((engine = server.engineRead(link)) != null && engine.length > 0) {
                wire.feed(engine, 0, engine.length, take);
                read.writeBytes(engine);
            }
            return read.toByteArray();
        }
        int want = ++socketTicks;
        int[] ticks = {want - 1};
        long deadline = System.nanoTime() + TIMEOUT_MS * 1_000_000;
        synchronized (socketIn) {
            while (ticks[0] < want) {
                byte[] b = socketIn.toByteArray();
                socketIn.reset();
                read.writeBytes(b);
                wire.feed(b, 0, b.length, f -> {
                    take.accept(f);
                    if (f.type() == EngineFrames.TICK) {
                        ticks[0]++;
                    }
                });
                if (ticks[0] < want) {
                    long left = (deadline - System.nanoTime()) / 1_000_000;
                    assertTrue(left > 0, "the link's TICK frame of the tick on the socket within " + TIMEOUT_MS + " ms");
                    socketIn.wait(left);
                }
            }
        }
        return read.toByteArray();
    }

    /** On the socket, every byte written to the link read by the world: what a stepped host waits for before a tick. */
    private void linkDelivered() throws InterruptedException {
        if (carrier == Carrier.MEMORY) {
            return;
        }
        long deadline = System.nanoTime() + TIMEOUT_MS * 1_000_000;
        while (server.engineLinksRead() - socketBase < socketWritten) {
            assertTrue(System.nanoTime() < deadline, "the world read the link's " + socketWritten + " bytes within " + TIMEOUT_MS + " ms");
            Thread.sleep(1);
        }
    }

    /**
     * Boots {@code uranium.conf} in lockstep under {@code seed} with {@code overrides} on top, on a scratch database holding
     * {@code characters}, each with a hosted token kept.
     */
    static SteppedWorld boot(Path dir, long seed, Map<String, String> overrides, List<Character> characters) throws Exception {
        return boot(dir, seed, overrides, characters, Carrier.MEMORY);
    }

    /** {@link #boot}, the engine's link on {@code carrier}. */
    static SteppedWorld boot(Path dir, long seed, Map<String, String> overrides, List<Character> characters, Carrier carrier)
            throws Exception {
        Path dataRoot = TestWorld.dataRoot();
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("stepped");
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (Character c : characters) {
                store.create(new NewCharacter(c.name(), hash(), "127.0.0.1", "127.0.0.1", 10, c.x(), c.y(), 0, 1,
                        skills.minLevels().clone(), skills.newXp())).join();
            }
        }
        return boot(dir, seed, overrides, characters, database, true, carrier);
    }

    /** {@link #boot}, on {@code database}, which holds the characters and tokens of a world that stopped: a restart. */
    static SteppedWorld restart(Path dir, long seed, Map<String, String> overrides, Database.Config database) throws Exception {
        return boot(dir, seed, overrides, List.of(), database, false, Carrier.MEMORY);
    }

    private static SteppedWorld boot(Path dir, long seed, Map<String, String> overrides, List<Character> characters, Database.Config database,
            boolean tokens, Carrier carrier) throws Exception {
        Path dataRoot = TestWorld.dataRoot();
        String conf = "uranium.conf";
        Map<String, String> all = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database),
                "server_port", "0", "server_name", "stepped", "test_capability", "true", "lockstep", "true",
                "boot_seed", Long.toString(seed), "clock_origin", Long.toString(CLOCK_ORIGIN), "max_players_per_ip", "2000"));
        // A run outlasts the idle alert's five minutes of game time: nobody is logged out for standing still.
        all.put("idle_timer", "0");
        // A Unix socket's path is held to about a hundred bytes: the socket's directory is a short one of its own.
        Path socketDir = carrier == Carrier.SOCKET ? java.nio.file.Files.createTempDirectory("sw") : null;
        if (socketDir != null) {
            all.put("hosted_engine_socket", socketDir.resolve(SOCKET).toString());
        }
        all.putAll(overrides);
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, all, dir.resolve("logs"));
        SteppedWorld w;
        try {
            w = new SteppedWorld(server, database, carrier, socketDir);
            for (Character c : tokens ? characters : List.<Character>of()) {
                assertTrue(server.hostedToken(c.name(), token(c.name())), "a token for " + c.name());
            }
        } catch (Exception | Error e) {
            server.close();
            throw e;
        }
        return w;
    }

    private static String hash() {
        String h = passwordHash;
        if (h == null) {
            h = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
            passwordHash = h;
        }
        return h;
    }

    /** {@code name}'s hosted token: 20 letters and digits, as every login token is ({@code SessionTokens.shaped}). */
    static String token(String name) {
        String t = "Hosted" + name;
        if (!t.matches("[A-Za-z0-9]{1,20}")) {
            throw new IllegalArgumentException("no token for " + name);
        }
        return t + "x".repeat(20 - t.length());
    }

    /** A player's connection: a socket's or a seat's, by its own name, of its character. */
    abstract static sealed class Client permits SocketClient, Seat {
        final String name;
        final String character;

        Client(String name, String character) {
            this.name = name;
            this.character = character;
        }

        abstract boolean hosted();
    }

    /** A custom client on a socket, everything the world sends it kept, hashed tick by tick. */
    static final class SocketClient extends Client {
        final Socket socket;
        final int ordinal;
        private final ByteArrayOutputStream seen = new ByteArrayOutputStream();
        private long written;
        private long delivered;
        private long hashedTo;
        /** Each tick's bytes, from the last tick's end fence to this one's: its SHA-256's first eight bytes and its length. */
        final List<String> segments = new ArrayList<>();
        /** And the bytes themselves. */
        final List<byte[]> raw = new ArrayList<>();

        SocketClient(String name, String character, Socket socket, int ordinal) {
            super(name, character);
            this.socket = socket;
            this.ordinal = ordinal;
            Thread.ofVirtual().start(() -> {
                byte[] buf = new byte[8192];
                try {
                    InputStream in = socket.getInputStream();
                    for (int n; (n = in.read(buf)) >= 0; ) {
                        synchronized (seen) {
                            seen.write(buf, 0, n);
                            seen.notifyAll();
                        }
                    }
                } catch (IOException e) {
                    // closed
                }
                synchronized (seen) {
                    ended = true;
                    seen.notifyAll();
                }
            });
        }

        @Override
        boolean hosted() {
            return false;
        }

        private boolean ended;

        /** Whether the world closed the connection, waiting up to {@code ms} for it. */
        boolean closedWithin(long ms) throws InterruptedException {
            long deadline = System.nanoTime() + ms * 1_000_000;
            synchronized (seen) {
                while (!ended) {
                    long left = (deadline - System.nanoTime()) / 1_000_000;
                    if (left <= 0) {
                        return false;
                    }
                    seen.wait(left);
                }
                return true;
            }
        }

        /** Everything the world sent it so far. */
        byte[] all() {
            synchronized (seen) {
                return seen.toByteArray();
            }
        }

        void send(byte[] frame) throws IOException {
            socket.getOutputStream().write(frame);
            socket.getOutputStream().flush();
            written += frame.length;
        }

        byte[] awaitBytes(long n) throws InterruptedException {
            long deadline = System.nanoTime() + TIMEOUT_MS * 1_000_000;
            synchronized (seen) {
                while (seen.size() < n) {
                    long left = (deadline - System.nanoTime()) / 1_000_000;
                    assertTrue(left > 0, name + ": " + seen.size() + " of " + n + " bytes");
                    seen.wait(left);
                }
                return seen.toByteArray();
            }
        }

        void segment(long end) throws InterruptedException {
            if (end <= hashedTo) {
                segments.add("-");
                raw.add(new byte[0]);
                return;
            }
            byte[] all = awaitBytes(end);
            raw.add(java.util.Arrays.copyOfRange(all, (int) hashedTo, (int) end));
            try {
                MessageDigest d = MessageDigest.getInstance("SHA-256");
                d.update(all, (int) hashedTo, (int) (end - hashedTo));
                segments.add(java.util.HexFormat.of().formatHex(d.digest(), 0, 8) + "/" + (end - hashedTo));
            } catch (NoSuchAlgorithmException e) {
                throw new IllegalStateException(e);
            }
            hashedTo = end;
        }
    }

    /** A seat on the world's engine link. */
    static final class Seat extends Client {
        final int id;
        /** Each tick's records, from its TICK frame; empty where it had none. */
        final List<byte[]> records = new ArrayList<>();

        Seat(String name, String character, int id) {
            super(name, character);
            this.id = id;
        }

        @Override
        boolean hosted() {
            return true;
        }
    }

    Client client(String name) {
        Client c = clients.get(name);
        if (c == null) {
            throw new IllegalArgumentException("no client " + name);
        }
        return c;
    }

    List<SocketClient> sockets() {
        return clients.values().stream().filter(c -> c instanceof SocketClient).map(c -> (SocketClient) c).toList();
    }

    /**
     * {@code name}'s login, between ticks: a seat's OPEN with its hosted token, or a socket's connection and the custom
     * client's login with the password. Either takes the next accept ordinal before this returns.
     */
    void login(String name, boolean hosted) throws Exception {
        login(name, hosted, HostedGenerator.ALL);
    }

    /** {@link #login(String, boolean)}, a seat's bot caring about {@code interests}. */
    void login(String name, boolean hosted, int interests) throws Exception {
        login(name, hosted, interests, "");
    }

    /** {@link #login(String, boolean, int)}, a seat's OPEN carrying its user's {@code address}. */
    void login(String name, boolean hosted, int interests, String address) throws Exception {
        login(name, name, hosted, interests, address);
    }

    /**
     * A second connection of {@code character}, named {@code name} here, logging in as {@link #login(String, boolean)}
     * does: a session that attaches to the character where it is in the world.
     */
    void attach(String name, String character, boolean hosted) throws Exception {
        login(name, character, hosted, HostedGenerator.ALL, "");
    }

    /**
     * A 235 client's connection of {@code character}, named {@code name} here, logging in with the password
     * ({@link WebSocketLoginTest#login235}): a login, or one of a character in the world, which is refused.
     */
    void login235(String name, String character) throws Exception {
        if (clients.containsKey(name)) {
            throw new IllegalArgumentException(name + " has a connection");
        }
        Socket s = new Socket("127.0.0.1", server.port());
        s.setTcpNoDelay(true);
        int ordinal = server.awaitAccepted(s.getLocalPort(), TIMEOUT_MS);
        assertTrue(ordinal >= 0, name + " accepted");
        SocketClient c = new SocketClient(name, character, s, ordinal);
        clients.put(name, c);
        c.send(WebSocketLoginTest.frame235(0, WebSocketLoginTest.login235(fastrsc.server.login.RsaKeys.load(TestWorld.dataRoot()), character)));
    }

    private void login(String name, String character, boolean hosted, int interests, String address) throws Exception {
        if (clients.containsKey(name)) {
            throw new IllegalArgumentException(name + " has a connection");
        }
        if (hosted) {
            int id = ++seats;
            EngineFrames.Out body = new EngineFrames.Out().str(character).str(token(character)).str(address).u16(interests);
            byte[] b = body.toByteArray();
            byte[] entry = new EngineFrames.Out().u8(EngineFrames.OPEN).u32(id).u16(b.length).bytes(b, 0, b.length).toByteArray();
            writeCommands(entry, 1);
            clients.put(name, new Seat(name, character, id));
            return;
        }
        Socket s = new Socket("127.0.0.1", server.port());
        s.setTcpNoDelay(true);
        int ordinal = server.awaitAccepted(s.getLocalPort(), TIMEOUT_MS);
        assertTrue(ordinal >= 0, name + " accepted");
        SocketClient c = new SocketClient(name, character, s, ordinal);
        clients.put(name, c);
        // Read before the tick start that would send the session id, the login leaves it unsent, as a client that does
        // not wait for it does.
        c.send(loginFrame(character));
    }

    /**
     * The custom client's login of the world's version (LoginPacketHandler.java:476-535), which carries its password as a
     * line (:478-479), then the limitations a client built on the world's own definitions sends: a seat's login packet,
     * the password in the token's place.
     */
    private byte[] loginFrame(String name) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(0);
        d.writeInt(CLIENT_VERSION);
        d.write((name + "\n" + PASSWORD + "\n").getBytes(StandardCharsets.ISO_8859_1));
        d.writeLong(0);
        d.write(server.loginLimits());
        return LiveLoadTest.frame(0, b.toByteArray());
    }

    /** Seat {@code name}'s views are checked from its next tick in the world on (CHECK_VIEWS), between ticks. */
    void checkViews(String name) {
        Seat s = (Seat) client(name);
        writeCommands(new EngineFrames.Out().u8(EngineFrames.CHECK_VIEWS).u32(s.id).u16(0).toByteArray(), 1);
    }

    /** Seat {@code name}'s bot cares about {@code interests} from its next tick on (INTEREST), between ticks. */
    void interests(String name, int interests) {
        Seat s = (Seat) client(name);
        writeCommands(new EngineFrames.Out().u8(EngineFrames.INTEREST).u32(s.id).u16(2).u16(interests).toByteArray(), 1);
    }

    /** The seat's id on the link. */
    int seat(String name) {
        return ((Seat) client(name)).id;
    }

    /** Client {@code name} no longer followed here, as one the world closed. */
    void forget(String name) {
        clients.remove(name);
    }

    /** Socket {@code name} closed by its client, between ticks, as a client's connection is lost: its client gone here. */
    void drop(String name) throws IOException {
        SocketClient c = (SocketClient) clients.remove(name);
        c.socket.close();
    }

    /** Seat {@code name} closed by its engine (CLOSE), between ticks, as a client closes its socket: its client gone here. */
    void closeSeat(String name) {
        Seat s = (Seat) clients.remove(name);
        writeCommands(new EngineFrames.Out().u8(EngineFrames.CLOSE).u32(s.id).u16(0).toByteArray(), 1);
    }

    /** Seat {@code name} let go of (DETACH), between ticks: its client gone here, its player held in the world. */
    void detach(String name) {
        Seat s = (Seat) clients.remove(name);
        writeCommands(new EngineFrames.Out().u8(EngineFrames.DETACH).u32(s.id).u16(0).toByteArray(), 1);
    }

    /**
     * Part {@code part} of store {@code store} of seat {@code name}'s bot's memory, one chunk, its last or not, with what
     * the store takes once the part stands, {@code kept}, as its engine sends a change (MEMORY), with the next step's
     * commands.
     */
    void memory(String name, int store, int part, boolean last, long kept, byte[] bytes) {
        Seat s = (Seat) client(name);
        entries.u8(EngineFrames.MEMORY).u32(s.id).u16(11 + bytes.length).u8(store).u8(part).u8(last ? 1 : 0).u64(kept)
                .bytes(bytes, 0, bytes.length);
        entryCount++;
    }

    /** A command of {@code kind} with {@code fields}, as written, whether the world reads it or not. */
    void command(String name, int kind, byte[] fields) {
        command((Seat) client(name), kind, new EngineFrames.Out().bytes(fields, 0, fields.length));
    }

    /**
     * The engine's link lost, as an engine killed loses it, and a new one opened and greeted, between ticks: the seats'
     * clients gone here, their players left in the world as the lost link left them.
     */
    void loseLink() throws Exception {
        if (carrier == Carrier.MEMORY) {
            server.engineClose(link);
        } else {
            channel.close();
        }
        clients.values().removeIf(Client::hosted);
        entries.reset();
        entryCount = 0;
        fromEngine.reset();
        openLink();
    }

    /** The controls the link wrote since the last call, {@code "OPENED 3 64"} each: kind, seat, code. */
    List<String> controls() {
        List<String> out = List.copyOf(controls);
        controls.clear();
        return out;
    }

    private void writeCommands(byte[] entry, int count) {
        byte[] frame = EngineFrames.frame(EngineFrames.COMMANDS, new EngineFrames.Out().u16(1).u32(1).u32(count).bytes(entry, 0, entry.length)
                .toByteArray());
        linkWrite(wire.write(frame));
    }

    private void command(Seat s, int kind, EngineFrames.Out fields) {
        byte[] f = fields.toByteArray();
        byte[] body = new byte[f.length + 1];
        body[0] = (byte) kind;
        System.arraycopy(f, 0, body, 1, f.length);
        entries.u8(EngineFrames.COMMAND).u32(s.id).u16(body.length).bytes(body, 0, body.length);
        entryCount++;
    }

    /** The client's keepalive: the custom client's packet 67, or the seat's HEARTBEAT. */
    void heartbeat(String name) throws IOException {
        switch (client(name)) {
            case SocketClient c -> c.send(LiveLoadTest.frame(67));
            case Seat s -> command(s, HostedDecoder.HEARTBEAT, new EngineFrames.Out());
        }
    }

    /** A walk to ({@code x}, {@code y}) in one step: the custom client's packet 187, or the seat's WALK. */
    void walk(String name, int x, int y) throws IOException {
        switch (client(name)) {
            case SocketClient c -> c.send(LiveLoadTest.frame(187, new EngineFrames.Out().u16(x).u16(y).toByteArray()));
            case Seat s -> command(s, HostedDecoder.WALK, new EngineFrames.Out().u16(x).u16(y).u8(0));
        }
    }

    /** A take of the ground item {@code item} at ({@code x}, {@code y}): the custom client's packet 247, or the seat's TAKE. */
    void take(String name, int x, int y, int item) throws IOException {
        switch (client(name)) {
            case SocketClient c -> c.send(LiveLoadTest.frame(247, new EngineFrames.Out().u16(x).u16(y).u16(item).toByteArray()));
            case Seat s -> command(s, HostedDecoder.TAKE, new EngineFrames.Out().u16(x).u16(y).u16(item));
        }
    }

    /** A command and the custom client's packet of the same fields: the packet on a socket, or the command on a seat. */
    void send(String name, int kind, byte[] fields, int opcode, byte[] payload) throws IOException {
        switch (client(name)) {
            case SocketClient c -> c.send(LiveLoadTest.frame(opcode, payload));
            case Seat s -> command(s, kind, new EngineFrames.Out().bytes(fields, 0, fields.length));
        }
    }

    /** The names of the logged-in players among the clients, by server index; null where none. */
    Map<Integer, String> online() throws Exception {
        return server.call(() -> slots(), TIMEOUT_MS);
    }

    /** On the game thread: each character's first client by its name. */
    private Map<Integer, String> slots() {
        Map<Integer, String> out = new TreeMap<>();
        for (Client c : clients.values()) {
            Player p = server.world().onlinePlayer.apply(Logins.usernameToHash(c.character));
            if (p != null && p.loggedIn) {
                out.putIfAbsent(p.index, c.name);
            }
        }
        return out;
    }

    /** The streams keyed again from {@code seed} and the PID order drawn again from them, between ticks. */
    void reseed(long seed) throws Exception {
        server.seed(seed);
        nextOrder = server.call(() -> server.world().pid.order().clone(), TIMEOUT_MS);
    }

    /** {@code work} on the game thread, between ticks. */
    <T> T call(java.util.concurrent.Callable<T> work) throws Exception {
        return server.call(work, TIMEOUT_MS);
    }

    /** The world's tick read between ticks: the next to run. */
    long tick() throws Exception {
        return call(() -> server.world().tick());
    }

    /** Steps until {@code holds}, read on the game thread between ticks, at most {@code most} times; the {@link #tick} then. */
    long stepUntil(java.util.concurrent.Callable<Boolean> holds, int most, String what) throws Exception {
        for (int i = 0; i < most; i++) {
            step();
            if (call(holds)) {
                return tick();
            }
        }
        throw new AssertionError("not within " + most + " ticks: " + what);
    }

    /** Everything the world has sent socket client {@code name}, each tick's bytes in by its end, each byte a character. */
    String text(String name) {
        return new String(((SocketClient) client(name)).all(), StandardCharsets.ISO_8859_1);
    }

    private record After(int[] order, Map<Integer, String> slots, byte[] inbound) {}

    /** The engine's end of the link's wire: its frames written, the world's read back. */
    private fastrsc.server.net.HostedWire.EngineEnd wire;

    /** The frames the link wrote, read off its wire, that the tick's records have not taken. */
    private final ByteArrayOutputStream fromEngine = new ByteArrayOutputStream();

    /** Each seat's records of the TICK frames the link wrote in the tick. */
    private void seatRecords() {
        Map<Integer, ByteArrayOutputStream> of = new TreeMap<>();
        byte[] all = fromEngine.toByteArray();
        java.nio.ByteBuffer b = java.nio.ByteBuffer.wrap(all);
        while (b.remaining() >= 4 && b.remaining() >= 4 + b.getInt(b.position())) {
            int length = b.getInt();
            int end = b.position() + length;
            if (b.get() == EngineFrames.TICK) {
                b.getShort();
                b.getInt();
                for (int n = b.getShort() & 0xFFFF; n > 0; n--) {
                    int seat = b.getInt();
                    b.position(b.position() + 7);
                    byte[] r = new byte[b.getInt()];
                    b.get(r);
                    of.computeIfAbsent(seat, k -> new ByteArrayOutputStream()).writeBytes(r);
                }
                for (int n = b.getShort() & 0xFFFF; n > 0; n--) {
                    int kind = b.get();
                    int seat = b.getInt();
                    int code = b.get() & 0xFF;
                    controls.add((kind == EngineFrames.OPENED ? "OPENED" : kind == EngineFrames.REFUSED ? "REFUSED" : "CLOSED") + " "
                            + seat + " " + code);
                }
            }
            b.position(end);
        }
        fromEngine.reset();
        fromEngine.write(all, b.position(), b.remaining());
        for (Client c : clients.values()) {
            if (c instanceof Seat s) {
                ByteArrayOutputStream r = of.get(s.id);
                s.records.add(r == null ? new byte[0] : r.toByteArray());
            }
        }
    }

    /**
     * One tick: the seats' commands go as one COMMANDS frame, each socket's bytes are handed over, the world ticks, and
     * then the tick's record is kept.
     */
    Tick step() throws Exception {
        if (entryCount > 0) {
            byte[] e = entries.toByteArray();
            writeCommands(e, entryCount);
            entries.reset();
            entryCount = 0;
        }
        for (SocketClient c : sockets()) {
            if (c.written > c.delivered) {
                server.wroteOn(c.socket.getLocalPort(), c.written);
                c.delivered = c.written;
            }
        }
        linkDelivered();
        int[] order = nextOrder;
        assertTrue(server.tickOnce(TIMEOUT_MS), "the tick ran");
        for (SocketClient c : sockets()) {
            long[] f = server.fences(c.socket.getLocalPort());
            c.segment(f[1]);
        }
        linkBytes.add(linkRead());
        seatRecords();
        After after = server.call(() -> {
            byte[] in = server.world().inbound.ringBytes();
            server.world().inbound = new InboundLog(INBOUND_RING, null);
            return new After(server.world().pid.order().clone(), slots(), in);
        }, TIMEOUT_MS);
        nextOrder = after.order();
        long[] tick = {-1};
        List<Handled> handled = new ArrayList<>();
        InboundRecords.read(new ByteArrayInputStream(after.inbound()), r -> {
            if (r instanceof InboundRecords.Session a) {
                sessions.add((a.attached() ? "attach " : "detach ") + a.ordinal());
            }
            if (r instanceof InboundRecords.Packet p) {
                tick[0] = p.tick();
                String name = after.slots().get(p.index());
                handled.add(new Handled(name == null ? "#" + p.index() : name, p.opcode(), p.flags(), p.payload()));
            }
        });
        List<String> pidOrder = new ArrayList<>();
        for (int slot : order) {
            String name = after.slots().get(slot);
            if (name != null) {
                pidOrder.add(name);
            }
        }
        byte[] digest = server.settings().digest() ? server.digest() : null;
        Tick t = new Tick(tick[0], List.copyOf(pidOrder), List.copyOf(handled), digest == null ? null : digest.clone());
        ticks.add(t);
        return t;
    }

    /**
     * A digest as a list to compare: its tick, its clock, its categories' hashes but the streams' ({@code Digest.RNG}),
     * then each stream drawn in the tick with its counter but the {@code session-id} ones. A socket's admission draws its
     * session id from a stream of its own ordinal, which no other draw shares, and a seat's draws none.
     */
    static List<String> digestOf(byte[] digest) {
        java.nio.ByteBuffer b = java.nio.ByteBuffer.wrap(digest);
        List<String> out = new ArrayList<>();
        out.add("version " + (b.get() & 0xFF));
        out.add("tick " + varint(b));
        out.add("now " + varint(b));
        int n = b.get() & 0xFF;
        for (int i = 0; i < n; i++) {
            long h = b.getLong();
            if (i != fastrsc.server.digest.Digest.RNG) {
                out.add(fastrsc.server.digest.Digest.NAMES[i] + " " + Long.toHexString(h));
            }
        }
        long groups = varint(b);
        for (long g = 0; g < groups; g++) {
            byte[] purpose = new byte[(int) varint(b)];
            b.get(purpose);
            String name = new String(purpose, StandardCharsets.UTF_8);
            long rows = varint(b);
            long owner = 0;
            for (long j = 0; j < rows; j++) {
                long z = varint(b);
                owner += (z >>> 1) ^ -(z & 1);
                long counter = varint(b);
                if (!name.equals(fastrsc.server.rng.Purpose.SESSION_ID)) {
                    out.add(name + "/" + owner + " " + counter);
                }
            }
        }
        if (b.hasRemaining()) {
            throw new IllegalStateException(b.remaining() + " bytes past a digest");
        }
        return out;
    }

    private static long varint(java.nio.ByteBuffer b) {
        long v = 0;
        for (int shift = 0; ; shift += 7) {
            int x = b.get() & 0xFF;
            v |= (long) (x & 0x7F) << shift;
            if (x < 0x80) {
                return v;
            }
        }
    }

    /** The names in {@code t.handled()}, in the order the world handled their packets. */
    static List<String> handledNames(Tick t) {
        return t.handled().stream().map(Handled::name).toList();
    }

    /** Steps until every client is logged in, within {@code most} ticks, each logged-in one heartbeating every tick. */
    void loginAll(int most) throws Exception {
        for (int i = 0; i < most; i++) {
            Map<Integer, String> in = online();
            if (in.size() == characters()) {
                return;
            }
            for (String name : in.values()) {
                heartbeat(name);
            }
            step();
        }
        assertEquals(characters(), online().size(), "every client logged in within " + most + " ticks");
    }

    private int characters() {
        return (int) clients.values().stream().map(c -> c.character).distinct().count();
    }

    /** The world's log so far. */
    String log() throws IOException {
        return java.nio.file.Files.readString(Path.of(server.logFile()), StandardCharsets.ISO_8859_1);
    }

    @Override
    public void close() throws IOException {
        for (SocketClient c : sockets()) {
            c.socket.close();
        }
        if (channel != null) {
            channel.close();
        }
        server.close();
        if (socketDir != null) {
            java.nio.file.Files.deleteIfExists(socketDir.resolve(SOCKET));
            java.nio.file.Files.deleteIfExists(socketDir);
        }
    }
}
