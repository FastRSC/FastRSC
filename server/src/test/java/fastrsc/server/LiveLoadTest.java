package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.OneWorld;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.server.login.BCrypt;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.login.SkillTable;
import fastrsc.server.persist.NewCharacter;
import fastrsc.server.rng.Streams;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadInfo;
import java.lang.management.ThreadMXBean;
import java.math.BigInteger;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicLong;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A live world (no test capability, a store file, the live tick driver) under many logins and saves over real
 * sockets: bcrypt accounts logging in at the login executor's cap, autosaving every two seconds, logging out and in
 * again. The game thread's stack is sampled throughout: it must never be in the store, in bcrypt or waiting on a
 * future. Runs only with {@code -Dfastrsc.dataRoot=<a data root>} (gradle {@code -Pfastrsc.dataRoot=…}).
 */
@Tag("soak")
class LiveLoadTest {

    static final String PASSWORD = "password1";
    private static final int CUSTOM_CLIENT = 10010;

    private final AtomicLong logins = new AtomicLong();
    private final AtomicLong logouts = new AtomicLong();
    private final AtomicLong unanswered = new AtomicLong();
    private final Map<Integer, AtomicLong> refused = new ConcurrentHashMap<>();
    private final AtomicLong answerNanos = new AtomicLong();

    @Test
    void logins_and_saves_never_block_the_game_thread(@TempDir Path dir) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        int accounts = Integer.getInteger("fastrsc.load.accounts", 150);
        long seconds = Long.getLong("fastrsc.load.seconds", 60);
        String conf = System.getProperty("fastrsc.load.conf", "uranium.conf");

        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        SkillTable skills = SkillTable.of(config);
        Database.Config database = TestPostgres.scratch("live");
        String hash = BCrypt.hashpw(PASSWORD, BCrypt.gensalt(10, Streams.seeded(1).stream("bcrypt-salt", 0)));
        try (OneWorld.Offline offline = OneWorld.offline(database)) {
            var store = offline.store();
            for (int i = 0; i < accounts; i++) {
                store.create(new NewCharacter("load" + i, hash, "127.0.0.1", "127.0.0.1", 10, 120 + i % 12, 648 + i / 12, 0, 1,
                        skills.minLevels().clone(), skills.newXp())).join();
            }
        }

        Map<String, String> overrides = new TreeMap<>(Map.of("store_host", TestPostgres.host(), "store_database", TestPostgres.name(database), "server_port", "0",
                "server_name", "load", "session_id_sender_timer", "0", "auto_save", "2000"));
        GameServer server = GameServer.boot(WorldHost.onItsOwn(), dataRoot, conf, overrides, dir.resolve("logs"));
        RsaKeys keys = RsaKeys.load(dataRoot);
        Sampler sampler = new Sampler("load : GameThread");
        try {
            server.startLiveTicks();
            Thread.sleep(2000);
            server.tickTimes().drain();
            sampler.start();
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(seconds);
            try (ExecutorService clients = Executors.newVirtualThreadPerTaskExecutor()) {
                for (int i = 0; i < accounts; i++) {
                    String name = "load" + i;
                    long seed = i;
                    clients.submit(() -> client(server.port(), name, keys, deadline, new Random(seed)));
                }
            }
            sampler.stop();
            fastrsc.server.tick.TickTimes.Summary ticks = server.tickTimes().drain();
            String report = "accounts " + accounts + ", " + seconds + " s: " + logins + " logins (answered in "
                    + (logins.get() == 0 ? 0 : answerNanos.get() / logins.get() / 1_000_000) + " ms on average), " + logouts
                    + " logouts, " + unanswered + " unanswered, refused " + refused + "; ticks " + ticks + "; game thread "
                    + sampler.blocked + " of " + sampler.samples + " samples in the store, bcrypt or a wait"
                    + (sampler.blocked.get() > 0 ? ", e.g. " + sampler.example : "");
            System.out.println("LiveLoadTest: " + report);
            String out = System.getProperty("fastrsc.load.out");
            if (out != null) {
                Files.writeString(Path.of(out), report + "\n");
            }
            assertTrue(logins.get() >= accounts, report);
            assertEquals(0, sampler.blocked.get(), report);
        } finally {
            sampler.stop();
            server.close();
        }
    }

    /** One account: log in, heartbeat for a while, log out, again until the deadline. */
    private void client(int port, String name, RsaKeys keys, long deadline, Random random) {
        try {
            Thread.sleep(random.nextInt(5000));
            while (System.nanoTime() < deadline) {
                try (Socket socket = new Socket("127.0.0.1", port)) {
                    socket.setTcpNoDelay(true);
                    socket.setSoTimeout(4000);
                    DataInputStream in = new DataInputStream(socket.getInputStream());
                    OutputStream out = socket.getOutputStream();
                    in.readFully(new byte[4]);
                    long sent = System.nanoTime();
                    out.write(loginFrame(name, keys));
                    out.flush();
                    // A login past a pass's cap waits for a later pass, for as long as the client waits for its
                    // answer: its socket's read timeout (Client_Base PacketHandler.java:150).
                    socket.setSoTimeout(30_000);
                    int response;
                    try {
                        response = in.read();
                    } catch (SocketTimeoutException e) {
                        unanswered.incrementAndGet();
                        continue;
                    }
                    if ((response & 0x40) == 0) {
                        refused.computeIfAbsent(response, r -> new AtomicLong()).incrementAndGet();
                        Thread.sleep(500 + random.nextInt(1000));
                        continue;
                    }
                    answerNanos.addAndGet(System.nanoTime() - sent);
                    logins.incrementAndGet();
                    socket.setSoTimeout(0);
                    Thread drain = Thread.ofVirtual().start(() -> {
                        try {
                            in.transferTo(OutputStream.nullOutputStream());
                        } catch (IOException e) {
                            // closed
                        }
                    });
                    long stay = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(4000 + random.nextInt(8000));
                    while (System.nanoTime() < Math.min(stay, deadline)) {
                        out.write(frame(67));
                        out.flush();
                        Thread.sleep(2000);
                    }
                    out.write(frame(102));
                    out.flush();
                    drain.join(15_000);
                    logouts.incrementAndGet();
                } catch (IOException e) {
                    // a connection lost under load: try again
                }
                Thread.sleep(500 + random.nextInt(1500));
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    static byte[] frame(int opcode, byte... payload) {
        byte[] out = new byte[3 + payload.length];
        int length = payload.length + 1;
        out[0] = (byte) (length >> 8);
        out[1] = (byte) length;
        out[2] = (byte) opcode;
        System.arraycopy(payload, 0, out, 3, payload.length);
        return out;
    }

    /** The custom client's login (LoginPacketHandler.java:476-535): the password in an RSA block, no limitations. */
    static byte[] loginFrame(String name, RsaKeys keys) throws IOException {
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
        // The details block: upstream closes the connection unanswered on an empty one (LoginPacketHandler.java:494-496).
        byte[] details = new BigInteger(1, "test client".getBytes(StandardCharsets.ISO_8859_1)).modPow(keys.exponent(), keys.modulus())
                .toByteArray();
        d.writeShort(details.length);
        d.write(details);
        d.writeLong(0);
        return frame(0, b.toByteArray());
    }

    /** Samples a thread's stack every millisecond, counting the samples inside the store, bcrypt or a future's wait. */
    private static final class Sampler {
        private final String threadName;
        private final AtomicLong samples = new AtomicLong();
        private final AtomicLong blocked = new AtomicLong();
        private volatile String example = "";
        private volatile boolean running;
        private Thread thread;

        Sampler(String threadName) {
            this.threadName = threadName;
        }

        void start() {
            long id = -1;
            for (Thread t : Thread.getAllStackTraces().keySet()) {
                if (t.getName().equals(threadName)) {
                    id = t.threadId();
                }
            }
            assertTrue(id >= 0, "no thread " + threadName);
            long target = id;
            ThreadMXBean mx = ManagementFactory.getThreadMXBean();
            running = true;
            thread = Thread.ofPlatform().daemon().start(() -> {
                while (running) {
                    ThreadInfo info = mx.getThreadInfo(target, 64);
                    if (info != null) {
                        samples.incrementAndGet();
                        for (StackTraceElement e : info.getStackTrace()) {
                            String c = e.getClassName();
                            if (c.startsWith("org.postgresql") || c.startsWith("com.zaxxer") || c.startsWith("java.sql") || c.equals(BCrypt.class.getName())
                                    || c.equals("java.util.concurrent.CompletableFuture")
                                            && (e.getMethodName().equals("join") || e.getMethodName().equals("get")
                                                    || e.getMethodName().equals("waitingGet"))) {
                                blocked.incrementAndGet();
                                example = c + "." + e.getMethodName();
                                break;
                            }
                        }
                    }
                    try {
                        Thread.sleep(1);
                    } catch (InterruptedException e) {
                        return;
                    }
                }
            });
        }

        void stop() throws InterruptedException {
            running = false;
            if (thread != null) {
                thread.join();
            }
        }
    }
}
