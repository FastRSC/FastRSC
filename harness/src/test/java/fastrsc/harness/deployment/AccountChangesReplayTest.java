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
import java.util.function.BooleanSupplier;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * §6's lockstep test (docs/account-changes.md): account commands from an administrator on world One of one realm, at
 * players on world Two of another, two engine worlds of one deployment in lockstep (record/replay §10.11). A
 * {@code ::setgroup} and a {@code ::mute} and its lift taken in play there; a {@code ::kick}; a {@code ::ban} that logs
 * its player out and refuses its next login, and the {@code ::unban} that lets it in again; a {@code ::rename} parked
 * with world Two until its player's logout, then made, the staff member told, and the new name logging in. Recorded on
 * each bus and replayed: clean on every world (bytes, digests, the bus, saved characters) and on the deployment's rows;
 * and the two buses' recordings the same on every world, as {@code CrossWorldTest}'s log is on either transport.
 *
 * <p>Runs only with {@code -Pfastrsc.dataRoot=<data root> -Pfastrsc.deploymentJar=<fastrsc-deployment.jar>}.
 */
class AccountChangesReplayTest {

    private static final String PASSWORD = "password1";
    private static final long CLOCK_ORIGIN = 1_794_618_000_000L;
    /**
     * What only the Postgres bus fills: its own tables, and the worlds' rows, where it numbers each world's batches
     * ({@code worlds.bus_batch}).
     */
    private static final List<String> BUS_TABLES = List.of("bus_head", "bus_messages", "bus_state", "worlds");

    @Test
    void account_changes_across_worlds_and_realms_replay_the_same_and_alike_on_either_bus() throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        String jarName = System.getProperty("fastrsc.deploymentJar");
        assumeTrue(root != null && jarName != null && Files.isDirectory(Path.of(root)) && Files.isRegularFile(Path.of(jarName)),
                "needs -Pfastrsc.dataRoot and -Pfastrsc.deploymentJar");
        Path dataRoot = Path.of(root);
        Path jar = Path.of(jarName);
        Path work = Files.createTempDirectory("account-changes-replay");
        try (LocalPostgres pg = LocalPostgres.start()) {
            Map<String, Path> recorded = new TreeMap<>();
            for (String bus : List.of("postgres", "memory")) {
                Path out = work.resolve("recorded-" + bus);
                record(pg, pg.fresh("record_" + bus), jar, dataRoot, work.resolve("logs-" + bus), out, bus);
                recorded.put(bus, out);

                Path here = work.resolve("replay-" + bus);
                DeploymentVerifier.Result r = DeploymentVerifier.verify(out.resolve(Manifest.FILE),
                        new DeploymentVerifier.Config(jar, dataRoot, here, work.resolve("logs-here-" + bus), true, ReplayDriver.Options.defaults()),
                        pg.fresh("here_" + bus), pg.user());
                assertEquals(DeploymentVerifier.Status.CLEAN, r.status(), bus + ": " + r.text());
                for (DeploymentVerifier.WorldResult w : r.worlds()) {
                    assertTrue(w.outcome() instanceof ReplayDriver.Outcome.Clean, bus + ": " + w.line());
                    assertTrue(w.savedCompared() >= 1, bus + ": " + w.line());
                }
                for (Manifest.World w : r.replayed().worlds()) {
                    assertTrue(!bus(out.resolve(w.file())).isEmpty(), bus + ": world " + w.number() + " posted on the bus");
                    assertEquals(bus(out.resolve(w.file())), bus(here.resolve(w.file())), bus + ": world " + w.number() + "'s bus");
                }
                assertEquals(Manifest.read(out.resolve(Manifest.FILE)).rows(), r.replayed().rows(), bus + ": the rows");
            }

            Manifest postgres = Manifest.read(recorded.get("postgres").resolve(Manifest.FILE));
            for (Manifest.World w : postgres.worlds()) {
                OfflineDiff.Result d = OfflineDiff.run(recorded.get("postgres").resolve(w.file()), recorded.get("memory").resolve(w.file()),
                        List.of());
                assertTrue(d.same(), () -> d.report().text());
                assertTrue(d.savedCompared(), "world " + w.number() + "'s saved characters");
            }
            Map<String, Manifest.Table> memoryRows = Manifest.read(recorded.get("memory").resolve(Manifest.FILE)).rows();
            Map<String, Manifest.Table> postgresRows = new TreeMap<>(postgres.rows());
            BUS_TABLES.forEach(postgresRows::remove);
            Map<String, Manifest.Table> memoryNotBus = new TreeMap<>(memoryRows);
            BUS_TABLES.forEach(memoryNotBus::remove);
            assertEquals(postgresRows, memoryNotBus, "the rows but the bus's");
            assertTrue(postgresRows.get("staff_actions").rows() >= 6, postgresRows.toString());
        } finally {
            if (System.getProperty("fastrsc.deployment.keep") == null) {
                delete(work);
            }
        }
    }

    /** The scenario, recorded on {@code bus}: every exchange it relies on checked as it happens. */
    private static void record(LocalPostgres pg, String url, Path jar, Path dataRoot, Path logs, Path out, String bus) throws IOException {
        RsaKeys keys = RsaKeys.load(dataRoot);
        // An account made at its first login on world One is an administrator's (Settings' auto_create_group_id).
        List<Recorder.WorldSpec> worlds = List.of(world(1, "One", "authentic", 11, 1), world(2, "Two", "second", 22, 10));
        try (Recorder rec = Recorder.start(jar, dataRoot, logs, url, pg.user(), bus, List.of("authentic", "second"), worlds, out,
                "account-changes-" + bus)) {
            List<Player> online = new ArrayList<>();
            Player admin = new Player("admin1", rec.connect(1));
            Player tom = new Player("tom", rec.connect(2));
            Player cal = new Player("cal", rec.connect(2));
            for (Player p : List.of(admin, tom, cal)) {
                p.login(PASSWORD, keys);
                online.add(p);
            }
            until(rec, online, 5, () -> online.stream().allMatch(Player::loggedIn), "all logged in");
            // Each joins at the tick after its answer, and world One sees world Two's players a boundary after that.
            steps(rec, online, 3);

            int[] a = marks(admin, tom, cal);
            command(admin, "setgroup cal 8");
            until(rec, online, 10, () -> heard(admin, a[0], "cal@whi@ to group ") && heard(cal, a[2], "@whi@ has set your group to "),
                    "cal's group set from the other realm");

            command(admin, "mute tom 10");
            until(rec, online, 10, () -> heard(admin, a[0], "You have given tom a 10 minute mute.")
                    && heard(tom, a[1], "You have received a 10 minute mute."), "tom muted");
            command(admin, "unmute tom");
            until(rec, online, 10, () -> heard(admin, a[0], "You have lifted the mute of tom.")
                    && heard(tom, a[1], "mute has been lifted. Happy Classic Scaping!"), "tom's mute lifted");

            command(admin, "kick cal");
            until(rec, online, 10, () -> heard(admin, a[0], "cal has been kicked.") && cal.conn.serverClosed(), "cal kicked");
            online.remove(cal);

            command(admin, "ban tom 60");
            until(rec, online, 10, () -> heard(admin, a[0], "has been banned for 60 minutes") && tom.conn.serverClosed(), "tom banned");
            online.remove(tom);
            steps(rec, online, 2);
            Player refused = new Player("tom", rec.connect(2));
            refused.login(PASSWORD, keys);
            until(rec, online, 10, () -> refused.answer() >= 0, "tom's login answered");
            assertTrue(!refused.loggedIn(), "a banned login: " + refused.answer());

            command(admin, "unban tom");
            until(rec, online, 10, () -> heard(admin, a[0], "has been unbanned."), "tom unbanned");
            Player back = logIn(rec, online, "tom", 2, keys);
            online.add(back);
            steps(rec, online, 3);

            int[] b = marks(admin, back);
            command(admin, "rename tom Tommy no test");
            until(rec, online, 10, () -> heard(admin, b[0], "@whi@Player @cya@tom@whi@ will be renamed to @cya@Tommy@whi@ next login.")
                    && heard(back, b[1], "@whi@You will be renamed from @cya@tom@whi@ to @cya@Tommy@whi@ next login!"), "the rename parked");
            back.logout();
            online.remove(back);
            until(rec, online, 10, () -> heard(admin, b[0], "@red@tom@whi@ was successfully renamed to @cya@Tommy"), "the rename made");
            Player renamed = logIn(rec, online, "Tommy", 2, keys);
            online.add(renamed);
            steps(rec, online, 4);

            for (Player p : online) {
                p.logout();
            }
            until(rec, List.of(), 10, () -> online.stream().allMatch(p -> p.conn.serverClosed()), "all logged out");
            rec.steps(2);
            rec.finish();
        }
    }

    private static Recorder.WorldSpec world(int number, String name, String realm, long seed, int madeGroup) {
        Map<String, String> o = new TreeMap<>();
        o.put("server_name", name);
        o.put("boot_seed", Long.toString(seed));
        o.put("clock_origin", Long.toString(CLOCK_ORIGIN));
        o.put("session_id_sender_timer", "0");
        o.put("auto_create_accounts", "true");
        o.put("auto_create_group_id", Integer.toString(madeGroup));
        return new Recorder.WorldSpec(number, name, realm, "uranium.conf", o, 4);
    }

    /** A login on world {@code number}, answered "already logged in" until an earlier session's final save commits. */
    private static Player logIn(Recorder rec, List<Player> online, String name, int number, RsaKeys keys) throws IOException {
        Player p = new Player(name, rec.connect(number));
        p.login(PASSWORD, keys);
        for (int i = 0; i < 20 && !p.loggedIn(); i++) {
            rec.step();
            beat(rec, online);
            if (p.answer() == Player.ACCOUNT_LOGGEDIN) {
                p = new Player(name, rec.connect(number));
                p.login(PASSWORD, keys);
            }
        }
        assertTrue(p.loggedIn(), name + " on world " + number + ": " + p.answer());
        return p;
    }

    // ---- the client's side ----

    /** 38: a command, without its {@code ::}. */
    private static void command(Player p, String text) throws IOException {
        p.send(38, text.getBytes(StandardCharsets.ISO_8859_1));
    }

    private static int[] marks(Player... ps) {
        int[] m = new int[ps.length];
        for (int i = 0; i < ps.length; i++) {
            m[i] = SocialReplayTest.lines(ps[i], 0).size();
        }
        return m;
    }

    private static boolean heard(Player p, int from, String text) {
        return SocialReplayTest.lines(p, from).stream().anyMatch(l -> l.contains(text));
    }

    // ---- the host's side ----

    /** Steps until {@code done}, at most {@code steps} times; failing, names what each player online was told last. */
    private static void until(Recorder rec, List<Player> online, int steps, BooleanSupplier done, String what) throws IOException {
        for (int i = 0; i < steps && !done.getAsBoolean(); i++) {
            rec.step();
            beat(rec, online);
        }
        if (!done.getAsBoolean()) {
            StringBuilder told = new StringBuilder();
            for (Player p : online) {
                List<String> l = SocialReplayTest.lines(p, 0);
                told.append("\n").append(p.name).append(": ").append(l.subList(Math.max(0, l.size() - 8), l.size()));
            }
            throw new AssertionError(what + " within " + steps + " ticks" + told);
        }
    }

    private static void steps(Recorder rec, List<Player> online, int n) throws IOException {
        for (int i = 0; i < n; i++) {
            rec.step();
            beat(rec, online);
        }
    }

    private static void beat(Recorder rec, List<Player> online) throws IOException {
        if (rec.tick() % 5 == 0) {
            for (Player p : online) {
                p.heartbeat();
            }
        }
    }

    private static List<Rec.Bus> bus(Path file) throws IOException {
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
