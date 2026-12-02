package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.embed.EmbeddedDeployment;
import fastrsc.backbone.importer.ImportCli;
import fastrsc.backbone.importer.UpstreamFixture;
import fastrsc.server.embed.Embedded;
import fastrsc.server.login.RsaKeys;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.PrintStream;
import java.io.Writer;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.function.BooleanSupplier;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A character imported while two worlds of the deployment run in lockstep, as {@code DeploymentReplayTest} drives them
 * ({@link EmbeddedDeployment}): before it, a player on each world asking to befriend the name is told it is an unknown
 * player; the import, by the command line on Postgres's bus, posts the identity with its rows, the bus's step brings it to
 * both worlds, and at their next tick boundary each world's account index holds it, so the same request adds the friend.
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
class ImportReachesRunningWorldsTest {

    private static final String IMPORTED = "Importee";
    private static final String UNKNOWN = "Unable to add friend - unknown player.";
    private static final long TIMEOUT_MS = 30_000;

    @Test
    void an_import_reaches_every_running_world_at_its_next_tick_boundary(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        RsaKeys keys = RsaKeys.load(root);
        EmbeddedDeployment.init(root.toString(), dir.resolve("logs").toString());
        try (EmbeddedDeployment d = EmbeddedDeployment.start(spec(url))) {
            Lockstep step = new Lockstep(d);
            Conn alice = step.connect(1, "alice");
            Conn bob = step.connect(2, "bob");
            for (Conn c : List.of(alice, bob)) {
                step.until(() -> c.received().length >= 4, 10, c.name + "'s session id");
                c.login(keys);
            }
            step.until(() -> alice.loggedIn() && bob.loggedIn(), 10, "both logged in");

            // Unknown to both worlds before the import: the account index has no such identity.
            alice.addFriend(IMPORTED);
            bob.addFriend(IMPORTED);
            step.until(() -> alice.told(UNKNOWN) == 1 && bob.told(UNKNOWN) == 1, 10, "both told the name is unknown");

            Path config = importConfig(dir, url, root);
            UpstreamFixture.Sqlite upstream = UpstreamFixture.create(dir.resolve("upstream.db"), true);
            UpstreamFixture.account(upstream, 1, IMPORTED, "", "");
            String report = importCli(config, upstream.file());
            assertTrue(report.contains("Uranium#1 " + IMPORTED + ": imported into authentic"), report);

            // The identity is on the bus. The next tick's boundary comes before that step's exchange reads it, so a request in
            // that tick is still refused; the exchange brings it to both worlds, and the boundary of the tick after applies it.
            alice.addFriend(IMPORTED);
            step.step();
            assertEquals(2, alice.told(UNKNOWN), "the tick before the bus brings the identity");
            alice.addFriend(IMPORTED);
            bob.addFriend(IMPORTED);
            step.step();
            assertTrue(alice.befriended(IMPORTED), "world 1 holds the imported identity at its next boundary");
            assertTrue(bob.befriended(IMPORTED), "world 2 holds the imported identity at its next boundary");
            assertEquals(2, alice.told(UNKNOWN));
            assertEquals(1, bob.told(UNKNOWN));
        }
    }

    private static Map<String, String> spec(String url) {
        Map<String, String> spec = new LinkedHashMap<>();
        spec.put("database.url", url);
        spec.put("database.user", "postgres");
        spec.put("database.pool", "8");
        spec.put("bus", "postgres");
        spec.put("realms", Fixtures.AUTHENTIC);
        spec.put("worlds", "1,2");
        for (int n : new int[] {1, 2}) {
            String at = "world." + n + ".";
            spec.put(at + "name", Deployed.name(n));
            spec.put(at + "realm", Fixtures.AUTHENTIC);
            spec.put(at + "conf", Deployed.CONF);
            spec.put(at + "store_lanes", "2");
            spec.put(at + "override.server_name", Deployed.name(n));
            spec.put(at + "override.server_port", "0");
            spec.put(at + "override.boot_seed", Integer.toString(11 * n));
            spec.put(at + "override.clock_origin", "1794618000000");
            spec.put(at + "override.session_id_sender_timer", "0");
            spec.put(at + "override.auto_create_accounts", "true");
            spec.put(at + "override.auto_create_group_id", "10");
        }
        return spec;
    }

    /** The deployment as {@code ImportCli} reads it: its database, Postgres's bus, Uranium mapped to the realm. */
    private static Path importConfig(Path dir, String url, Path root) throws IOException {
        Properties props = Deployed.properties(url, root, dir.resolve("logs"), 1);
        props.setProperty("import.uranium", Fixtures.AUTHENTIC);
        Path config = dir.resolve("deployment.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            props.store(w, "the deployment the import goes into");
        }
        return config;
    }

    private static String importCli(Path config, Path upstream) throws Exception {
        PrintStream out = System.out;
        ByteArrayOutputStream shown = new ByteArrayOutputStream();
        try {
            System.setOut(new PrintStream(shown, true, StandardCharsets.UTF_8));
            ImportCli.main(new String[] {"--old-names", config.toString(), "sqlite", upstream.toString(), "Uranium"});
        } finally {
            System.setOut(out);
        }
        return shown.toString(StandardCharsets.UTF_8);
    }

    /** The host's step, as {@code Recorder.step} takes it: what was written delivered, every world's tick, the bus, the output. */
    private static final class Lockstep {
        private final EmbeddedDeployment d;
        private final List<Conn> conns = new ArrayList<>();

        Lockstep(EmbeddedDeployment d) {
            this.d = d;
        }

        Conn connect(int world, String name) throws IOException, InterruptedException {
            Embedded e = (Embedded) d.world(world);
            Socket s = new Socket("127.0.0.1", e.port());
            s.setTcpNoDelay(true);
            s.setSoTimeout((int) TIMEOUT_MS);
            if (e.awaitAccepted(s.getLocalPort(), TIMEOUT_MS) < 0) {
                s.close();
                throw new IOException("world " + world + " did not accept " + name);
            }
            Conn c = new Conn(name, e, s);
            conns.add(c);
            return c;
        }

        void step() throws Exception {
            for (Conn c : conns) {
                c.deliver();
            }
            for (int n : d.worlds()) {
                assertTrue(((Embedded) d.world(n)).tickOnce(TIMEOUT_MS), "world " + n + " ticked");
            }
            d.exchange();
            for (Conn c : conns) {
                c.readFences();
            }
        }

        void until(BooleanSupplier done, int steps, String what) throws Exception {
            for (int i = 0; i < steps && !done.getAsBoolean(); i++) {
                step();
            }
            assertTrue(done.getAsBoolean(), what + " within " + steps + " ticks");
        }
    }

    /** One client's connection in lockstep: its bytes noted to the world before each tick, its output read to each fence. */
    private static final class Conn {
        final String name;
        private final Embedded world;
        private final Socket socket;
        private final InputStream in;
        private final ByteArrayOutputStream received = new ByteArrayOutputStream();
        private long written;
        private long delivered;

        Conn(String name, Embedded world, Socket socket) throws IOException {
            this.name = name;
            this.world = world;
            this.socket = socket;
            this.in = socket.getInputStream();
        }

        void write(byte[] bytes) throws IOException {
            socket.getOutputStream().write(bytes);
            socket.getOutputStream().flush();
            written += bytes.length;
        }

        void deliver() {
            if (written > delivered) {
                world.wroteOn(socket.getLocalPort(), written);
                delivered = written;
            }
        }

        void readFences() throws IOException {
            long end = Math.max(0, world.fences(socket.getLocalPort())[1]);
            byte[] buf = new byte[8192];
            while (received.size() < end) {
                int n = in.read(buf, 0, (int) Math.min(buf.length, end - received.size()));
                if (n < 0) {
                    return;
                }
                received.write(buf, 0, n);
            }
        }

        byte[] received() {
            return received.toByteArray();
        }

        void login(RsaKeys keys) throws IOException {
            write(Client.loginFrame(name, Deployed.PASSWORD, keys));
        }

        boolean loggedIn() {
            byte[] r = received();
            return r.length > 4 && (r[4] & 0x40) != 0;
        }

        void addFriend(String friend) throws IOException {
            write(Client.frame(Client.ADD_FRIEND, (friend + "\n").getBytes(StandardCharsets.ISO_8859_1)));
        }

        /** Every frame after a successful login's answer. */
        List<Client.Frame> frames() {
            List<Client.Frame> out = new ArrayList<>();
            byte[] r = received();
            if (!loggedIn()) {
                return out;
            }
            for (int at = 5; at + 3 <= r.length; ) {
                int length = ((r[at] & 0xff) << 8) | (r[at + 1] & 0xff);
                if (at + length > r.length) {
                    break;
                }
                byte[] payload = new byte[length - 3];
                System.arraycopy(r, at + 3, payload, 0, payload.length);
                out.add(new Client.Frame(r[at + 2] & 0xff, payload));
                at += length;
            }
            return out;
        }

        /** How many server messages said {@code line}. */
        long told(String line) {
            return frames().stream().filter(f -> new String(f.payload(), StandardCharsets.ISO_8859_1).contains(line)).count();
        }

        /** Whether a friend update named {@code friend}: the add was taken. */
        boolean befriended(String friend) {
            return frames().stream().anyMatch(f -> f.opcode() == Client.FRIEND_UPDATE && Client.FriendUpdate.of(f).name().equalsIgnoreCase(friend));
        }
    }
}
