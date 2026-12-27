package fastrsc.harness.deployment;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.replay.ReplayDriver;
import fastrsc.server.login.RsaKeys;
import fastrsc.testing.TestInputs;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.BooleanSupplier;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * A hosted bot on a deployment's world (docs/hosted-engine.md): an engine's link, in memory, opens a seat with the
 * character's hosted token, walks it ten tiles and logs it out; the recording replays clean.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedEngineReplayTest {

    private static final String PASSWORD = "password1";
    /** Alice's hosted token, a fixture: 20 letters, as every login token is. */
    private static final String TOKEN = "Hosted" + "alice".repeat(2) + "x".repeat(4);
    private static final long CLOCK_ORIGIN = 1_794_618_000_000L;
    private static final int WALK = 10;

    @Test
    void a_hosted_bot_logs_in_walks_ten_tiles_and_logs_out_and_its_recording_replays_clean() throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        Path jar = TestInputs.file("fastrsc.deploymentJar");
        Path work = Files.createTempDirectory("hosted-engine-replay");
        try (LocalPostgres pg = LocalPostgres.start()) {
            Path recorded = work.resolve("recorded");
            record(pg, jar, dataRoot, work.resolve("logs"), recorded);
            DeploymentVerifier.Result r = DeploymentVerifier.verify(recorded.resolve(Manifest.FILE),
                    new DeploymentVerifier.Config(jar, dataRoot, work.resolve("replay"), work.resolve("logs-replay"), true,
                            ReplayDriver.Options.defaults()), pg.fresh("replay"), pg.user());
            assertEquals(DeploymentVerifier.Status.CLEAN, r.status(), r.text());
            for (DeploymentVerifier.WorldResult w : r.worlds()) {
                assertTrue(w.outcome() instanceof ReplayDriver.Outcome.Clean, w.line());
            }
        } finally {
            if (System.getProperty("fastrsc.deployment.keep") == null) {
                delete(work);
            } else {
                System.out.println("kept " + work);
            }
        }
    }

    private static void record(LocalPostgres pg, Path jar, Path dataRoot, Path logs, Path out) throws IOException {
        RsaKeys keys = RsaKeys.load(dataRoot);
        try (Recorder rec = Recorder.start(jar, dataRoot, logs, pg.fresh("record"), pg.user(), "memory", List.of("radium"),
                List.of(world()), out, "hosted-engine")) {
            // The character is made by a client's first login, as a player's is.
            Player alice = new Player("alice", rec.connect(1));
            alice.login(PASSWORD, keys);
            until(rec, 5, alice::loggedIn, "alice logged in");
            // A logout is refused within ten seconds of the world's start, as within ten of a fight.
            rec.steps(20);
            alice.logout();
            until(rec, 10, () -> alice.conn.serverClosed(), "alice logged out");
            rec.hostedToken(1, "alice", TOKEN);

            Engine engine = new Engine(rec.engine(1));
            engine.hello();
            until(rec, engine, 3, () -> engine.welcomed, "the link welcomed");
            assertEquals(List.of(1), engine.worlds);

            // Its final save may still hold the session: the open is answered "already logged in" until it is done.
            int seat = 1;
            engine.open(seat, "alice", TOKEN);
            for (int i = 0; i < 20 && engine.opened != seat; i++) {
                rec.step();
                engine.read();
                if (engine.refused == seat) {
                    assertEquals(Player.ACCOUNT_LOGGEDIN, engine.refusedCode, "a refusal but already logged in");
                    engine.open(++seat, "alice", TOKEN);
                }
            }
            int open = seat;
            assertEquals(open, engine.opened, "the seat opened");
            assertTrue((engine.openedCode & 0x40) != 0, "a success: " + engine.openedCode);
            until(rec, engine, 3, () -> engine.self(open) != null, "the seat's player in the world");
            assertTrue(engine.records(open).contains(HostedRecord.WORLD_INFO), "the world info: " + engine.records(open));
            assertTrue(engine.records(open).contains(HostedRecord.STATS), "the stats: " + engine.records(open));
            int[] start = engine.self(open);

            engine.walk(open, start[1] + WALK, start[2]);
            until(rec, engine, 4, () -> engine.self(open)[1] != start[1], "the walk started");
            assertTrue((engine.self(open)[3] & 2) != 0, "walking");
            until(rec, engine, WALK + 4, () -> (engine.self(open)[3] & 2) == 0, "the walk ended");
            int[] end = engine.self(open);
            assertEquals(start[1] + WALK, end[1], "ten tiles walked");
            assertEquals(start[2], end[2], "in a line");

            engine.command(open, 3, new byte[0]);
            until(rec, engine, 10, () -> engine.closed == open, "the seat closed by its logout");
            assertTrue(engine.records(open).contains(HostedRecord.LOGOUT), "the logout record: " + engine.records(open));
            assertEquals(1, engine.worldSections[2], "one snapshot of the world, on the link's first tick");
            assertTrue(engine.worldSections[1] > 10, "a delta each tick after it: " + engine.worldSections[1]);
            engine.conn.close();
            rec.steps(2);
            rec.finish();
        }
    }

    /** The record kinds the test reads ({@code HostedGenerator}). */
    private static final class HostedRecord {
        static final int WORLD_INFO = 1;
        static final int STATS = 6;
        static final int LOGOUT = 10;
    }

    /** A stand-in engine on one link: the frames of docs/hosted-engine.md §2, written and read by hand. */
    private static final class Engine {
        final Recorder.Conn conn;
        /** The link's two ends of the wire: the engine's frames written, the world's read back into frames. */
        private final fastrsc.server.net.HostedWire.EngineEnd wire = new fastrsc.server.net.HostedWire.EngineEnd();
        private int fed;
        private final ByteArrayOutputStream frames = new ByteArrayOutputStream();
        private int parsed;
        boolean welcomed;
        final List<Integer> worlds = new ArrayList<>();
        int opened = -1;
        int openedCode;
        /** The WORLD sections by kind: none, delta, snapshot. */
        final int[] worldSections = new int[3];
        int refused = -1;
        int refusedCode;
        int closed = -1;
        private final Map<Integer, int[]> selves = new TreeMap<>();
        private final Map<Integer, List<Integer>> records = new TreeMap<>();

        Engine(Recorder.Conn conn) {
            this.conn = conn;
        }

        void hello() throws IOException {
            int protocol = fastrsc.server.net.EngineFrames.PROTOCOL;
            assertEquals(protocol, fastrsc.harness.replay.Relabel.PROTOCOL, "the relabel link's protocol the server's");
            conn.write(wire.write(frame(1, new byte[] {(byte) (protocol >> 8), (byte) protocol})));
        }

        void open(int seat, String username, String token) throws IOException {
            ByteArrayOutputStream body = new ByteArrayOutputStream();
            str(body, username);
            str(body, token);
            str(body, "");
            // Its bot cares about everything.
            body.write(0);
            body.write(0xFF);
            entry(1, seat, body.toByteArray());
        }

        void walk(int seat, int x, int y) throws IOException {
            command(seat, 2, new byte[] {(byte) (x >> 8), (byte) x, (byte) (y >> 8), (byte) y, 0});
        }

        void heartbeat(int seat) throws IOException {
            command(seat, 1, new byte[0]);
        }

        void command(int seat, int kind, byte[] fields) throws IOException {
            byte[] body = new byte[fields.length + 1];
            body[0] = (byte) kind;
            System.arraycopy(fields, 0, body, 1, fields.length);
            entry(3, seat, body);
        }

        private void entry(int kind, int seat, byte[] body) throws IOException {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            // World 1, its first join, one entry.
            b.writeBytes(new byte[] {0, 1, 0, 0, 0, 1, 0, 0, 0, 1});
            b.write(kind);
            b.write(seat >>> 24);
            b.write(seat >>> 16);
            b.write(seat >>> 8);
            b.write(seat);
            b.write(body.length >> 8);
            b.write(body.length);
            b.writeBytes(body);
            conn.write(wire.write(frame(2, b.toByteArray())));
        }

        int[] self(int seat) {
            return selves.get(seat);
        }

        List<Integer> records(int seat) {
            return records.getOrDefault(seat, List.of());
        }

        /** Reads every frame the world wrote since the last read. */
        void read() {
            byte[] got = conn.received();
            wire.feed(got, fed, got.length - fed, f -> frames.writeBytes(fastrsc.server.net.EngineFrames.frame(f.type(), f.body())));
            fed = got.length;
            byte[] b = frames.toByteArray();
            while (b.length - parsed >= 4) {
                int len = u32(b, parsed);
                if (b.length - parsed - 4 < len) {
                    break;
                }
                int type = b[parsed + 4] & 0xff;
                int at = parsed + 5;
                int end = parsed + 4 + len;
                parsed = end;
                switch (type) {
                    case 1 -> {
                        welcomed = true;
                        int n = u16(b, at + 2);
                        for (int i = 0; i < n; i++) {
                            worlds.add(u16(b, at + 4 + i * 10));
                        }
                    }
                    case 2 -> tick(b, at);
                    default -> throw new AssertionError("frame " + type + ": " + new String(b, at + 2, end - at - 2,
                            StandardCharsets.UTF_8));
                }
            }
        }

        private void tick(byte[] b, int at) {
            at += 6;
            int seats = u16(b, at);
            at += 2;
            for (int i = 0; i < seats; i++) {
                int seat = u32(b, at);
                int flags = b[at + 4] & 0xff;
                if ((flags & 1) != 0) {
                    selves.put(seat, new int[] {u16(b, at + 5), u16(b, at + 7), u16(b, at + 9), flags});
                } else {
                    selves.remove(seat);
                }
                int len = u32(b, at + 11);
                at += 15;
                int end = at + len;
                List<Integer> kinds = records.computeIfAbsent(seat, s -> new ArrayList<>());
                while (at < end) {
                    kinds.add(b[at + 2] & 0xff);
                    at += u16(b, at);
                }
            }
            int controls = u16(b, at);
            at += 2;
            for (int i = 0; i < controls; i++) {
                int kind = b[at] & 0xff;
                int seat = u32(b, at + 1);
                int code = b[at + 5] & 0xff;
                at += 6;
                switch (kind) {
                    case 1 -> {
                        opened = seat;
                        openedCode = code;
                    }
                    case 2 -> {
                        refused = seat;
                        refusedCode = code;
                    }
                    case 3 -> {
                        closed = seat;
                        selves.remove(seat);
                    }
                    default -> throw new AssertionError("control " + kind);
                }
            }
            worldSections[b[at] & 0xff]++;
        }

        private static byte[] frame(int type, byte[] body) {
            ByteArrayOutputStream b = new ByteArrayOutputStream();
            int len = body.length + 1;
            b.write(len >>> 24);
            b.write(len >>> 16);
            b.write(len >>> 8);
            b.write(len);
            b.write(type);
            b.writeBytes(body);
            return b.toByteArray();
        }

        private static void str(ByteArrayOutputStream b, String s) {
            byte[] t = s.getBytes(StandardCharsets.UTF_8);
            b.write(t.length >> 8);
            b.write(t.length);
            b.writeBytes(t);
        }

        private static int u16(byte[] b, int at) {
            return (b[at] & 0xff) << 8 | b[at + 1] & 0xff;
        }

        private static int u32(byte[] b, int at) {
            return (b[at] & 0xff) << 24 | (b[at + 1] & 0xff) << 16 | (b[at + 2] & 0xff) << 8 | b[at + 3] & 0xff;
        }
    }

    private static Recorder.WorldSpec world() {
        Map<String, String> o = new TreeMap<>();
        o.put("server_name", "One");
        o.put("boot_seed", "11");
        o.put("clock_origin", Long.toString(CLOCK_ORIGIN));
        o.put("session_id_sender_timer", "0");
        o.put("auto_create_accounts", "true");
        o.put("auto_create_group_id", "10");
        return new Recorder.WorldSpec(1, "One", "radium", "uranium.conf", o, 4);
    }

    private static void until(Recorder rec, int steps, BooleanSupplier done, String what) throws IOException {
        for (int i = 0; i < steps && !done.getAsBoolean(); i++) {
            rec.step();
        }
        assertTrue(done.getAsBoolean(), what + " within " + steps + " ticks");
    }

    /** Steps until {@code done}, the engine reading each tick's frame and beating as the client does every five ticks. */
    private static void until(Recorder rec, Engine engine, int steps, BooleanSupplier done, String what) throws IOException {
        for (int i = 0; i < steps && !done.getAsBoolean(); i++) {
            rec.step();
            engine.read();
            if (rec.tick() % 5 == 0 && engine.opened >= 0 && engine.closed != engine.opened) {
                engine.heartbeat(engine.opened);
            }
        }
        assertTrue(done.getAsBoolean(), what + " within " + steps + " ticks");
    }

    private static void delete(Path dir) throws IOException {
        try (Stream<Path> walk = Files.walk(dir)) {
            for (Path p : walk.sorted(Comparator.reverseOrder()).toList()) {
                Files.deleteIfExists(p);
            }
        }
    }
}
