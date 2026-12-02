package fastrsc.harness.deployment;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.harness.compare.OfflineDiff;
import fastrsc.harness.replay.ReplayDriver;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.server.login.RsaKeys;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.TimeUnit;
import java.util.function.BooleanSupplier;
import java.util.stream.Stream;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * Two Uranium worlds of one deployment in lockstep (record/replay §10.11): players on different worlds befriend each
 * other, exchange private messages, see each other's status change with a block-private, and one hops worlds, refused
 * "already logged in" until its old world's final save commits. Recorded once from the host's side, then replayed twice,
 * in this JVM and in a fresh one: both clean against the recording on every world (bytes, digests, the bus, saved
 * characters) and on the deployment's rows, and the two replays the same. On either bus: in memory, and on Postgres,
 * whose messages are rows too.
 *
 * <p>Runs only with {@code -Pfastrsc.dataRoot=<data root> -Pfastrsc.deploymentJar=<fastrsc-deployment.jar>}.
 */
class DeploymentReplayTest {

    private static final String PASSWORD = "password1";
    /** The hour every world's game time starts at. */
    private static final long CLOCK_ORIGIN = 1_794_618_000_000L;

    @ParameterizedTest
    @ValueSource(strings = {"memory", "postgres"})
    void two_worlds_record_and_replay_the_same_in_this_jvm_and_a_fresh_one(String bus) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        String jarName = System.getProperty("fastrsc.deploymentJar");
        assumeTrue(root != null && jarName != null && Files.isDirectory(Path.of(root)) && Files.isRegularFile(Path.of(jarName)),
                "needs -Pfastrsc.dataRoot and -Pfastrsc.deploymentJar");
        Path dataRoot = Path.of(root);
        Path jar = Path.of(jarName);
        Path work = Files.createTempDirectory("deployment-replay");
        try (LocalPostgres pg = LocalPostgres.start()) {
            Path recorded = work.resolve("recorded");
            record(pg, jar, dataRoot, work.resolve("logs"), recorded, bus);

            Path here = work.resolve("replay-here");
            DeploymentVerifier.Result r = DeploymentVerifier.verify(recorded.resolve(Manifest.FILE),
                    new DeploymentVerifier.Config(jar, dataRoot, here, work.resolve("logs-here"), true, ReplayDriver.Options.defaults()),
                    pg.fresh("here"), pg.user());
            assertEquals(DeploymentVerifier.Status.CLEAN, r.status(), r.text());
            for (DeploymentVerifier.WorldResult w : r.worlds()) {
                assertTrue(w.outcome() instanceof ReplayDriver.Outcome.Clean, w.line());
                assertTrue(w.savedCompared() >= 2, w.line());
            }

            Path fresh = work.resolve("replay-fresh");
            int exit = freshJvm(jar, dataRoot, recorded, fresh, work.resolve("logs-fresh"), work.resolve("fresh.out"));
            assertEquals(0, exit, Files.readString(work.resolve("fresh.out")));

            for (Manifest.World w : r.replayed().worlds()) {
                assertTrue(!busRecords(recorded.resolve(w.file())).isEmpty(), "world " + w.number() + " posted on the bus");
                OfflineDiff.Result d = OfflineDiff.run(here.resolve(w.file()), fresh.resolve(w.file()), List.of());
                assertTrue(d.same(), () -> d.report().text());
                assertEquals(busRecords(recorded.resolve(w.file())), busRecords(here.resolve(w.file())), "world " + w.number() + "'s bus");
                assertEquals(busRecords(here.resolve(w.file())), busRecords(fresh.resolve(w.file())), "world " + w.number() + "'s bus");
            }
            assertEquals(Manifest.read(recorded.resolve(Manifest.FILE)).rows(), Manifest.read(fresh.resolve(Manifest.FILE)).rows());
        } finally {
            if (System.getProperty("fastrsc.deployment.keep") == null) {
                delete(work);
            }
        }
    }

    /** The scenario, recorded: every exchange it relies on checked as it happens. */
    private static void record(LocalPostgres pg, Path jar, Path dataRoot, Path logs, Path out, String bus) throws IOException {
        RsaKeys keys = RsaKeys.load(dataRoot);
        List<Recorder.WorldSpec> worlds = List.of(world(1, "One", 11), world(2, "Two", 22));
        try (Recorder rec = Recorder.start(jar, dataRoot, logs, pg.fresh("record"), pg.user(), bus, List.of("authentic"), worlds,
                out, "two-worlds-" + bus)) {
            List<Player> online = new ArrayList<>();
            Player alice = new Player("alice", rec.connect(1));
            Player bob = new Player("bob", rec.connect(2));
            alice.login(PASSWORD, keys);
            bob.login(PASSWORD, keys);
            online.add(alice);
            online.add(bob);
            until(rec, online, 5, () -> alice.loggedIn() && bob.loggedIn(), "both logged in");

            alice.addFriend("bob");
            bob.addFriend("alice");
            until(rec, online, 10, () -> alice.statusOf("bob") == 4 && bob.statusOf("alice") == 4, "each online on the other world");
            assertEquals("Two", alice.worldOf("bob"));
            assertEquals("One", bob.worldOf("alice"));

            alice.privateMessage("bob", "hello from one");
            until(rec, online, 10, () -> bob.count(Player.MESSAGE_RECEIVED) == 1, "bob has alice's message");
            bob.privateMessage("alice", "hello from two");
            until(rec, online, 10, () -> alice.count(Player.MESSAGE_RECEIVED) == 1, "alice has bob's message");

            bob.blockPrivate(2);
            until(rec, online, 10, () -> alice.statusOf("bob") == 0, "bob blocks everyone: offline to alice");
            bob.blockPrivate(0);
            until(rec, online, 10, () -> alice.statusOf("bob") == 4, "bob unblocks: online again");

            // The hop: the logout and the new world's login in one step. World 1 ticks first and logs alice out, but
            // its final save runs only at its next tick's start, so world 2 answers "already logged in" until then.
            alice.logout();
            Player again = new Player("alice", rec.connect(2));
            again.login(PASSWORD, keys);
            int refused = 0;
            online.remove(alice);
            for (int i = 0; i < 20 && !again.loggedIn(); i++) {
                rec.step();
                beat(rec, online);
                if (again.answer() == Player.ACCOUNT_LOGGEDIN) {
                    refused++;
                    again = new Player("alice", rec.connect(2));
                    again.login(PASSWORD, keys);
                }
            }
            Player hopped = again;
            assertTrue(hopped.loggedIn(), "alice on world 2");
            assertTrue(refused >= 1, "world 2 refused alice while world 1 held her session");
            assertTrue(alice.conn.serverClosed(), "world 1 closed alice's connection");
            online.add(hopped);
            hopped.addFriend("bob");
            until(rec, online, 10, () -> bob.statusOf("alice") == 6 && hopped.statusOf("bob") == 6, "both here on world 2");

            hopped.privateMessage("bob", "same world now");
            until(rec, online, 10, () -> bob.count(Player.MESSAGE_RECEIVED) == 2, "bob has alice's message from world 2");

            for (int i = 0; i < 8; i++) {
                rec.step();
                beat(rec, online);
            }
            hopped.logout();
            bob.logout();
            until(rec, List.of(), 10, () -> hopped.conn.serverClosed() && bob.conn.serverClosed(), "both logged out");
            rec.steps(2);
            rec.finish();
        }
    }

    private static Recorder.WorldSpec world(int number, String name, long seed) {
        Map<String, String> o = new TreeMap<>();
        o.put("server_name", name);
        o.put("boot_seed", Long.toString(seed));
        o.put("clock_origin", Long.toString(CLOCK_ORIGIN));
        o.put("session_id_sender_timer", "0");
        o.put("auto_create_accounts", "true");
        o.put("auto_create_group_id", "10");
        return new Recorder.WorldSpec(number, name, "authentic", "uranium.conf", o, 4);
    }

    /** Steps until {@code done}, at most {@code steps} times, the players heartbeating every fifth tick. */
    private static void until(Recorder rec, List<Player> online, int steps, BooleanSupplier done, String what) throws IOException {
        for (int i = 0; i < steps && !done.getAsBoolean(); i++) {
            rec.step();
            beat(rec, online);
        }
        assertTrue(done.getAsBoolean(), what + " within " + steps + " ticks");
    }

    private static void beat(Recorder rec, List<Player> online) throws IOException {
        if (rec.tick() % 5 == 0) {
            for (Player p : online) {
                p.heartbeat();
            }
        }
    }

    /** {@code rrec verify-deployment} in a JVM of its own, on its own embedded Postgres. */
    private static int freshJvm(Path jar, Path dataRoot, Path recorded, Path out, Path logs, Path output)
            throws IOException, InterruptedException {
        String java = ProcessHandle.current().info().command().orElseThrow();
        List<String> cmd = new ArrayList<>(List.of(java, "-Xmx1g", "-XX:MaxMetaspaceSize=1g", "--enable-native-access=ALL-UNNAMED",
                "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED", "-cp", System.getProperty("java.class.path"),
                "fastrsc.harness.cli.Rrec", "verify-deployment", "--target", jar.toString(), "--data-root", dataRoot.toString(),
                "--out", out.toString(), "--log-dir", logs.toString(), recorded.toString()));
        Process p = new ProcessBuilder(cmd).redirectErrorStream(true).redirectOutput(output.toFile()).start();
        if (!p.waitFor(10, TimeUnit.MINUTES)) {
            p.destroyForcibly();
            throw new IllegalStateException("the fresh JVM's replay did not end in 10 minutes");
        }
        String text = Files.readString(output, StandardCharsets.UTF_8);
        assertTrue(text.contains("CLEAN"), text);
        return p.exitValue();
    }

    private static List<Rec.Bus> busRecords(Path file) throws IOException {
        List<Rec.Bus> out = new ArrayList<>();
        try (RrecReader r = RrecReader.open(file)) {
            for (Rec rec : r.records()) {
                if (rec instanceof Rec.Bus b) {
                    out.add(b);
                }
            }
        }
        return out;
    }

    private static void delete(Path dir) throws IOException {
        try (Stream<Path> walk = Files.walk(dir)) {
            for (Path p : walk.sorted(Comparator.reverseOrder()).toList()) {
                Files.deleteIfExists(p);
            }
        }
    }
}
