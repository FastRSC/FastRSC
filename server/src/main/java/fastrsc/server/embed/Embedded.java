package fastrsc.server.embed;

import fastrsc.server.GameServer;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * The server contract a test host drives (record/replay §4.4 and §10.8): one world booted in this
 * JVM, stepped tick by tick. Only {@code java.*} types cross. Embedding turns the test capability on.
 */
public final class Embedded implements AutoCloseable {

    private static final Object INIT_LOCK = new Object();
    private static final AtomicInteger SEQUENCE = new AtomicInteger();
    private static Path dataRoot;
    private static Path logDir;

    private final GameServer server;

    private Embedded(GameServer server) {
        this.server = server;
    }

    /** The contract over a world a host booted itself, under the test capability: a world of a deployment, say. */
    public static Embedded of(GameServer server) {
        if (!server.settings().testCapability()) {
            throw new IllegalArgumentException("a world a host drives runs with test_capability");
        }
        return new Embedded(server);
    }

    /** The world under the contract. */
    public GameServer server() {
        return server;
    }

    /** Points every data path at {@code dataRoot}, upstream's working directory, and the logs at {@code logDir}. */
    public static void init(String root, String logs) {
        synchronized (INIT_LOCK) {
            Path r = Path.of(root).toAbsolutePath().normalize();
            if (dataRoot != null && !dataRoot.equals(r)) {
                throw new IllegalStateException("already initialised with data root " + dataRoot + ", not " + r);
            }
            dataRoot = r;
            logDir = Path.of(logs).toAbsolutePath();
        }
    }

    /**
     * The Postgres server every embedded world keeps its rows on, each in a scratch database of its own made through
     * the server's {@code postgres} database: its host and port. The host sets it before the first start.
     */
    public static final String STORE_PROPERTY = "fastrsc.store.host";
    /** The user {@link #STORE_PROPERTY}'s server is reached as; {@code postgres} when unset. */
    public static final String STORE_USER_PROPERTY = "fastrsc.store.user";
    /**
     * {@code true}: a world started here runs its view without the test capability's self-checks, so it serves each
     * region's players and NPCs, and each player's packed entry, from the epoch's caches as a live world does.
     */
    public static final String LIVE_VIEW_PROPERTY = "fastrsc.view.live";

    /**
     * Boots {@code conf} with {@code overrides} on top, as the reference's embedded boot lays settings
     * (reference EmbeddedServer.java:89-109): a free port, one IO thread, a server name of its own, the
     * overrides, then upstream's {@code db_type} as SQLite, which only upstream's config reads, and no websockets. The
     * world keeps its rows in a scratch database of its own on the Postgres server {@value #STORE_PROPERTY} names,
     * dropped when it stops.
     */
    public static Embedded start(String conf, Map<String, String> overrides) throws IOException {
        Path root;
        Path logs;
        synchronized (INIT_LOCK) {
            if (dataRoot == null) {
                throw new IllegalStateException("init(dataRoot, logDir) first");
            }
            root = dataRoot;
            logs = logDir;
        }
        String store = System.getProperty(STORE_PROPERTY);
        if (store == null || store.isBlank()) {
            throw new IllegalStateException("an embedded world keeps its rows on a Postgres server: set -D" + STORE_PROPERTY
                    + "=<host>:<port>");
        }
        Map<String, String> settings = new HashMap<>();
        settings.put("server_port", "0");
        settings.put("io_threads", "1");
        settings.put("server_name", "embedded" + SEQUENCE.incrementAndGet());
        settings.putAll(overrides);
        settings.put("db_type", "sqlite");
        settings.put("want_feature_websockets", "false");
        settings.put("test_capability", "true");
        settings.put("store_host", store);
        settings.put("store_database", "postgres");
        settings.put("store_scratch", "true");
        settings.put("store_user", System.getProperty(STORE_USER_PROPERTY, "postgres"));
        settings.remove("store_password_file");
        fastrsc.server.WorldHost host = fastrsc.server.WorldHost.onItsOwn();
        try {
            GameServer server = GameServer.boot(host, root, conf, settings, logs);
            if (Boolean.getBoolean(LIVE_VIEW_PROPERTY)) {
                server.viewChecks(false);
            }
            return new Embedded(server);
        } catch (IOException | RuntimeException e) {
            host.close();
            throw e;
        }
    }

    public int port() {
        return server.port();
    }

    public String logFile() {
        return server.logFile();
    }

    /** fastrsc ticks in lockstep only when asked, so the host always holds the world. */
    public void hostExclusive(boolean on) {}

    public boolean tickOnce(long timeoutMs) throws InterruptedException {
        return server.tickOnce(timeoutMs);
    }

    public int awaitAccepted(int clientPort, long timeoutMs) throws InterruptedException {
        return server.awaitAccepted(clientPort, timeoutMs);
    }

    public void wroteOn(int clientPort, long totalBytes) {
        server.wroteOn(clientPort, totalBytes);
    }

    public void closedOn(int clientPort) {
        server.closedOn(clientPort);
    }

    /**
     * The last finished tick's outbound offsets on the connection from {@code clientPort}, as a host records its
     * fences: {@code {at the tick's start, at its end, 1 when the server asked to close it}}.
     */
    public long[] fences(int clientPort) {
        return server.fences(clientPort);
    }

    /**
     * Opens a link to this world as the hosted engine's (docs/hosted-engine.md), in memory: its accept ordinal, which
     * {@link #engineWrite}, {@link #engineRead}, {@link #engineClose} and {@link #engineFences} take.
     * A deliberate deviation (design §2, D-hosted-engine).
     */
    public int engineOpen() {
        return server.engineOpen();
    }

    /** The engine's {@code bytes} on link {@code ordinal}, handed to the world before this returns. */
    public void engineWrite(int ordinal, byte[] bytes) {
        server.engineWrite(ordinal, bytes);
    }

    /** What the world wrote on link {@code ordinal} since the last call; null once it closed the link and all was read. */
    public byte[] engineRead(int ordinal) {
        return server.engineRead(ordinal);
    }

    /** The engine closes link {@code ordinal}. */
    public void engineClose(int ordinal) {
        server.engineClose(ordinal);
    }

    /** Link {@code ordinal}'s fences of the last finished tick, as {@link #fences} gives a connection's. */
    public long[] engineFences(int ordinal) {
        return server.engineFences(ordinal);
    }

    /**
     * The engine's {@code frame} (docs/hosted-engine.md §2) on link {@code ordinal}'s wire, for a host that plays the
     * engine to write ({@link #engineWrite}): the link's engine end keeps the wire's state.
     */
    public byte[] engineEncode(int ordinal, byte[] frame) {
        return server.engineEncode(ordinal, frame);
    }

    /** What the world wrote on link {@code ordinal}'s wire ({@link #engineRead}) as the frames it carries, one after another. */
    public byte[] engineDecode(int ordinal, byte[] bytes) {
        return server.engineDecode(ordinal, bytes);
    }

    /**
     * The relabel replay's link (docs/hosted-engine.md §4): as {@link #engineOpen}, taking no accept ordinal; its negative
     * number. A deliberate deviation (design §2, D-hosted-engine).
     */
    public int engineRelabelOpen() {
        return server.engineRelabelOpen();
    }

    /**
     * The next accept ordinal, taken now for seat {@code seat} of link {@code link}: its OPEN gets it, or, where
     * {@code socketLogin}, the seat is accepted now and logs in with its recorded socket's login packet.
     */
    public int engineRelabelSeat(int link, int seat, boolean socketLogin) {
        return server.engineRelabelSeat(link, seat, socketLogin);
    }

    /** The login packet a seat's OPEN of {@code username} with {@code token} makes here, framed. */
    public byte[] engineSeatLogin(String username, String token) {
        return server.engineSeatLogin(username, token);
    }

    /** A recorded custom client's packet for seat {@code seat}, read as its command when handled; false where dropped. */
    public boolean engineRelabel(int link, int seat, int opcode, byte[] payload) {
        return server.engineRelabel(link, seat, opcode, payload);
    }

    /** The relabelled packets no command read into since the last call: {@code tick player opcode why}. */
    public String[] engineRelabelMisses() throws TimeoutException {
        return server.engineRelabelMisses();
    }

    /** The facts of {@code frames}, a custom client's packets where {@code custom}, else a seat's records. */
    public String[] engineFacts(byte[] frames, boolean custom) {
        return server.engineFacts(frames, custom);
    }

    /** From the next tick on, the hosted engine's feed and each player's view kept for {@link #engineFeedRead}. */
    public void engineFeedDump() {
        server.engineFeedDump();
    }

    /** What {@link #engineFeedDump} kept since the last call ({@code GameServer.engineFeedRead}). */
    public byte[] engineFeedRead() {
        return server.engineFeedRead();
    }

    /**
     * Opens a launcher link to this JVM in memory (bot-transport §6.5): its accept ordinal, which {@link #linkWrite},
     * {@link #linkRead}, {@link #linkClose} and {@link #linkFences} take.
     */
    public int linkOpen() {
        return server.linkOpen();
    }

    /** The client's {@code bytes} on link {@code ordinal}, handed to the world before this returns. */
    public void linkWrite(int ordinal, byte[] bytes) {
        server.linkWrite(ordinal, bytes);
    }

    /** What the server wrote on link {@code ordinal} since the last call; null once it ended and all was read. */
    public byte[] linkRead(int ordinal) {
        return server.linkRead(ordinal);
    }

    /** The client closes link {@code ordinal}. */
    public void linkClose(int ordinal) {
        server.linkClose(ordinal);
    }

    /** Link {@code ordinal}'s fences of the last finished tick, as {@link #fences} gives a connection's. */
    public long[] linkFences(int ordinal) {
        return server.linkFences(ordinal);
    }

    /** Keeps {@code token} as a launcher's session token of {@code username}'s user: false for no such account. */
    public boolean linkToken(String username, String token) throws TimeoutException {
        return server.linkToken(username, token);
    }

    /** Keeps {@code token} as a hosted bot's token for {@code username}'s character: false for no such account. */
    public boolean hostedToken(String username, String token) throws TimeoutException {
        return server.hostedToken(username, token);
    }

    /** The digest exists from boot whenever the test capability is on. */
    public void initDigest() {}

    public byte[] digest() {
        return server.digest();
    }

    public String dump() throws TimeoutException {
        return server.dump();
    }

    /**
     * The saved characters' digests (record/replay §10.6, SAVED), after saving everyone online, encoded
     * as the reference's {@code EmbeddedServer.saved()} (§10.8): a uvarint count, then per character in
     * username order the payload of its SAVED record (string username, uvarint category mask, one u64
     * per category in the mask).
     */
    public byte[] saved() throws TimeoutException {
        return encodeSaved(server.saved());
    }

    /**
     * {@link GameServer#saved}'s JSON, {@code {"<username>":{"mask":m,"hashes":["<16 hex>",…]},…}}, as
     * {@link #saved} encodes it, in the JSON's order.
     */
    static byte[] encodeSaved(String json) {
        Cursor c = new Cursor(json);
        ByteArrayOutputStream body = new ByteArrayOutputStream();
        int count = 0;
        c.expect('{');
        if (!c.eat('}')) {
            do {
                byte[] name = c.string().getBytes(StandardCharsets.UTF_8);
                c.expect(':');
                c.expect('{');
                c.key("mask");
                int mask = Integer.parseInt(c.digits());
                c.expect(',');
                c.key("hashes");
                c.expect('[');
                uvarint(body, name.length);
                body.writeBytes(name);
                uvarint(body, mask);
                int hashes = 0;
                if (!c.eat(']')) {
                    do {
                        long h = Long.parseUnsignedLong(c.string(), 16);
                        for (int shift = 56; shift >= 0; shift -= 8) {
                            body.write((int) (h >>> shift));
                        }
                        hashes++;
                    } while (c.eat(','));
                    c.expect(']');
                }
                if (hashes != Integer.bitCount(mask)) {
                    throw new IllegalStateException("saved character " + new String(name, StandardCharsets.UTF_8) + ": mask " + mask
                            + " with " + hashes + " hashes");
                }
                c.expect('}');
                count++;
            } while (c.eat(','));
            c.expect('}');
        }
        c.end();
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        uvarint(out, count);
        out.writeBytes(body.toByteArray());
        return out.toByteArray();
    }

    private static void uvarint(ByteArrayOutputStream out, long v) {
        while ((v & ~0x7FL) != 0) {
            out.write((int) ((v & 0x7F) | 0x80));
            v >>>= 7;
        }
        out.write((int) v);
    }

    /** A reader of the JSON {@link GameServer#saved} writes: no whitespace, no escapes. */
    private static final class Cursor {
        private final String s;
        private int i;

        Cursor(String s) {
            this.s = s;
        }

        boolean eat(char ch) {
            if (i < s.length() && s.charAt(i) == ch) {
                i++;
                return true;
            }
            return false;
        }

        void expect(char ch) {
            if (!eat(ch)) {
                throw new IllegalStateException("saved(): expected '" + ch + "' at " + i + " of " + s);
            }
        }

        String string() {
            expect('"');
            int end = s.indexOf('"', i);
            String out = end < 0 ? "\\" : s.substring(i, end);
            if (out.indexOf('\\') >= 0) {
                throw new IllegalStateException("saved(): an unterminated or escaped string at " + i + " of " + s);
            }
            i = end + 1;
            return out;
        }

        String digits() {
            int start = i;
            while (i < s.length() && Character.isDigit(s.charAt(i))) {
                i++;
            }
            if (i == start) {
                throw new IllegalStateException("saved(): expected a number at " + start + " of " + s);
            }
            return s.substring(start, i);
        }

        void key(String name) {
            if (!string().equals(name)) {
                throw new IllegalStateException("saved(): expected \"" + name + "\" before " + i + " of " + s);
            }
            expect(':');
        }

        void end() {
            if (i != s.length()) {
                throw new IllegalStateException("saved(): trailing text at " + i + " of " + s);
            }
        }
    }

    public void seed(long seed) throws TimeoutException {
        server.seed(seed);
    }

    public void stop() {
        server.close();
    }

    @Override
    public void close() {
        server.close();
    }
}
