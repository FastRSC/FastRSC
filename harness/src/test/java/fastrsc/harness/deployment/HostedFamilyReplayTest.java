package fastrsc.harness.deployment;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.replay.ReplayDriver;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.HostedFamily;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.testing.TestInputs;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.BooleanSupplier;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * A launcher link in memory (bot-transport §6.5) on a deployment's world: its hosted-family channel opens the user's
 * character, walks it ten tiles and logs it out; the recording, the link's frames as one connection, replays clean.
 * A deliberate deviation (design §2, D-hosted-family).
 */
class HostedFamilyReplayTest {

    private static final String PASSWORD = "password1";
    /** Alice's user's launcher session, a fixture: 20 letters, as every session token is. */
    private static final String SESSION = "Launcher" + "alice".repeat(2) + "xx";
    private static final long CLOCK_ORIGIN = 1_794_618_000_000L;
    private static final int WALK = 10;

    @Test
    void a_hosted_family_channel_logs_in_walks_ten_tiles_and_logs_out_and_its_recording_replays_clean() throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        Path jar = TestInputs.file("fastrsc.deploymentJar");
        Path work = Files.createTempDirectory("hosted-family-replay");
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
                List.of(world()), out, "hosted-family")) {
            Player alice = new Player("alice", rec.connect(1));
            alice.login(PASSWORD, keys);
            until(rec, 5, alice::loggedIn, "alice logged in");
            rec.steps(20);
            alice.logout();
            until(rec, 10, () -> alice.conn.serverClosed(), "alice logged out");
            rec.linkToken(1, "alice", SESSION);

            Launcher l = new Launcher(rec.link(1));
            l.hello();
            until(rec, l, 3, () -> l.welcomed, "the link welcomed");

            // Its final save may still hold the session: the open is refused until it is done.
            int channel = 0;
            l.open(channel, "alice");
            for (int i = 0; i < 20 && l.status(channel) != BotWire.OK; i++) {
                rec.step();
                l.read();
                if (l.status(channel) == BotWire.REFUSED) {
                    l.open(++channel, "alice");
                }
            }
            int open = channel;
            assertEquals(BotWire.OK, l.status(open), "the channel opened: " + l.opened);
            assertEquals(0x40, l.opened.get(open)[1] & 0x40, "with the custom login's success code");
            until(rec, l, 4, () -> l.self != null, "its player in the world");
            int[] start = l.self.clone();

            l.command(open, HostedDecoder.WALK, (byte) ((start[0] + WALK) >> 8), (byte) (start[0] + WALK), (byte) (start[1] >> 8),
                    (byte) start[1], (byte) 0);
            until(rec, l, WALK + 8, () -> l.self != null && l.self[0] == start[0] + WALK, "ten tiles walked");
            assertEquals(start[1], l.self[1], "in a line");

            l.command(open, HostedDecoder.LOGOUT);
            until(rec, l, 10, () -> l.closed == open, "the channel closed by its logout");
            l.conn.close();
            rec.steps(2);
            rec.finish();
        }
    }

    /** A stand-in launcher on one link: the frames of docs/bot-transport.md §3, written and read by hand. */
    private static final class Launcher {
        final Recorder.Conn conn;
        private int parsed;
        boolean welcomed;
        /** Each channel's OPENED: its status and code. */
        final Map<Integer, int[]> opened = new TreeMap<>();
        int closed = -1;
        /** The last SEAT's tile and flags, while its player is in the world; null otherwise. */
        int[] self;
        private int beat;

        Launcher(Recorder.Conn conn) {
            this.conn = conn;
        }

        void hello() throws IOException {
            BotWire.Out o = new BotWire.Out(64).raw(BotWire.PREAMBLE, 0, 5);
            o.frame(BotWire.control(BotWire.HELLO), new BotWire.Out(48).str("replay/1").str(SESSION).uv(0));
            conn.write(Arrays.copyOf(o.array(), o.size()));
        }

        void open(int channel, String username) throws IOException {
            BotWire.Out o = new BotWire.Out(64);
            o.frame(BotWire.control(BotWire.OPEN), new BotWire.Out(64).uv(channel).uv(1).uv(HostedFamily.VERSION).str(username).i64(0)
                    .bytes(new byte[] {(byte) 0xFF, (byte) 0xFF}));
            conn.write(Arrays.copyOf(o.array(), o.size()));
        }

        int status(int channel) {
            int[] o = opened.get(channel);
            return o == null ? -1 : o[0];
        }

        void command(int channel, int kind, byte... fields) throws IOException {
            byte[] body = new byte[fields.length + 1];
            body[0] = (byte) kind;
            System.arraycopy(fields, 0, body, 1, fields.length);
            ByteArrayOutputStream m = new ByteArrayOutputStream();
            int len = body.length + 1;
            m.write(len >>> 24);
            m.write(len >>> 16);
            m.write(len >>> 8);
            m.write(len);
            m.write(HostedFamily.COMMAND);
            m.writeBytes(body);
            byte[] b = m.toByteArray();
            BotWire.Out o = new BotWire.Out(b.length + 8).data(channel, b, 0, b.length);
            conn.write(Arrays.copyOf(o.array(), o.size()));
        }

        /** Reads every frame the server wrote since the last read, and beats on its open channel every five reads. */
        void read() throws IOException {
            byte[] b = conn.received();
            ByteArrayInputStream in = new ByteArrayInputStream(b, parsed, b.length - parsed);
            for (BotWire.Frame f; (f = BotWire.read(in, BotWire.MAX_FRAME)) != null;) {
                if (f.data()) {
                    seat(f.payload());
                    continue;
                }
                BotWire.In p = new BotWire.In(f.payload());
                switch (f.type()) {
                    case BotWire.WELCOME -> welcomed = true;
                    case BotWire.OPENED -> {
                        int channel = (int) p.uv();
                        opened.put(channel, new int[] {p.u8(), p.u8()});
                    }
                    case BotWire.CLOSED -> {
                        closed = (int) p.uv();
                        self = null;
                    }
                    default -> throw new AssertionError("frame " + f.type());
                }
            }
            parsed = b.length;
            int open = opened.entrySet().stream().filter(e -> e.getValue()[0] == BotWire.OK).mapToInt(Map.Entry::getKey).max().orElse(-1);
            if (open >= 0 && closed != open && ++beat % 5 == 0) {
                command(open, HostedDecoder.HEARTBEAT);
            }
        }

        private void seat(byte[] data) {
            ByteBuffer b = ByteBuffer.wrap(data);
            while (b.remaining() >= 5) {
                int len = b.getInt();
                int type = b.get() & 0xFF;
                ByteBuffer body = b.slice(b.position(), len - 1);
                b.position(b.position() + len - 1);
                if (type != HostedFamily.SEAT) {
                    continue;
                }
                body.getInt();
                int flags = body.get() & 0xFF;
                body.getShort();
                int x = body.getShort() & 0xFFFF;
                int y = body.getShort() & 0xFFFF;
                self = (flags & fastrsc.server.net.EngineFrames.IN_WORLD) != 0 ? new int[] {x, y, flags} : null;
            }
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
        o.put("fastrsc_websocket", "true");
        return new Recorder.WorldSpec(1, "One", "radium", "uranium.conf", o, 4);
    }

    private static void until(Recorder rec, int steps, BooleanSupplier done, String what) throws IOException {
        for (int i = 0; i < steps && !done.getAsBoolean(); i++) {
            rec.step();
        }
        assertTrue(done.getAsBoolean(), what + " within " + steps + " ticks");
    }

    private static void until(Recorder rec, Launcher l, int steps, BooleanSupplier done, String what) throws IOException {
        for (int i = 0; i < steps && !done.getAsBoolean(); i++) {
            rec.step();
            l.read();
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
