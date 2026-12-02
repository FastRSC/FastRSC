package fastrsc.harness.deployment;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.harness.compare.OfflineDiff;
import fastrsc.harness.replay.ReplayDriver;
import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.server.login.RsaKeys;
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
import java.util.concurrent.TimeUnit;
import java.util.function.BooleanSupplier;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/**
 * Global chat and clans across four worlds of three realms in lockstep (design §8): One (authentic) without clans, Two
 * (cabbage) with clans, Three (coleslaw) with clans and without the global friend, Four (cabbage) without clans. A global
 * line from One reaches Two and not Three, and Three neither sends nor shows one; a clan made on Two takes a member of Two
 * and, by an invitation across worlds and realms, one of Three, which then sees its rank, the settings and its kick from
 * Two; a member that hops to Four keeps the membership, is shown nothing of it there, and hears One's next line there.
 * Content's {@code ::c} and {@code ::g} go the same ways as the clan chat and the global line they make. One's player
 * then logs in on Four, a first login in the cabbage realm, whose new character is stamped with Four's game
 * time. Recorded once from the host's side on Postgres's bus, then replayed twice, in this JVM and in a fresh one: both clean
 * against the recording on every world (bytes, digests, the bus, saved characters) and on the deployment's rows (the
 * clans' among them), and the two replays the same.
 *
 * <p>Runs only with {@code -Pfastrsc.dataRoot=<data root> -Pfastrsc.deploymentJar=<fastrsc-deployment.jar>}.
 */
class SocialReplayTest {

    private static final String PASSWORD = "password1";
    private static final long CLOCK_ORIGIN = 1_794_618_000_000L;

    @Test
    void global_chat_and_clans_across_worlds_record_and_replay_the_same_in_this_jvm_and_a_fresh_one() throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        String jarName = System.getProperty("fastrsc.deploymentJar");
        assumeTrue(root != null && jarName != null && Files.isDirectory(Path.of(root)) && Files.isRegularFile(Path.of(jarName)),
                "needs -Pfastrsc.dataRoot and -Pfastrsc.deploymentJar");
        Path dataRoot = Path.of(root);
        Path jar = Path.of(jarName);
        Path work = Files.createTempDirectory("social-replay");
        try (LocalPostgres pg = LocalPostgres.start()) {
            Path recorded = work.resolve("recorded");
            String recordUrl = pg.fresh("record");
            record(pg, recordUrl, jar, dataRoot, work.resolve("logs"), recorded);

            Path here = work.resolve("replay-here");
            String hereUrl = pg.fresh("here");
            DeploymentVerifier.Result r = DeploymentVerifier.verify(recorded.resolve(Manifest.FILE),
                    new DeploymentVerifier.Config(jar, dataRoot, here, work.resolve("logs-here"), true, ReplayDriver.Options.defaults()),
                    hereUrl, pg.user());
            assertEquals(DeploymentVerifier.Status.CLEAN, r.status(), r.text());
            for (DeploymentVerifier.WorldResult w : r.worlds()) {
                assertTrue(w.outcome() instanceof ReplayDriver.Outcome.Clean, w.line());
            }

            Path fresh = work.resolve("replay-fresh");
            int exit = freshJvm(jar, dataRoot, recorded, fresh, work.resolve("logs-fresh"), work.resolve("fresh.out"));
            assertEquals(0, exit, Files.readString(work.resolve("fresh.out")));
            for (Manifest.World w : r.replayed().worlds()) {
                assertTrue(!bus(recorded.resolve(w.file())).isEmpty(), "world " + w.number() + " posted on the bus");
                OfflineDiff.Result d = OfflineDiff.run(here.resolve(w.file()), fresh.resolve(w.file()), List.of());
                assertTrue(d.same(), () -> d.report().text());
                assertEquals(bus(recorded.resolve(w.file())), bus(here.resolve(w.file())), "world " + w.number() + "'s bus");
                assertEquals(bus(here.resolve(w.file())), bus(fresh.resolve(w.file())), "world " + w.number() + "'s bus");
            }
            Map<String, Manifest.Table> rows = Manifest.read(recorded.resolve(Manifest.FILE)).rows();
            assertEquals(rows, Manifest.read(fresh.resolve(Manifest.FILE)).rows());
            assertEquals(1, rows.get("clans").rows(), rows.toString());
            // Each account with its character in every realm, made with it or by the realm's first boot.
            assertEquals(rows.get("accounts").rows() * rows.get("realms").rows(), rows.get("characters").rows(), rows.toString());
            assertEquals(2, rows.get("clan_members").rows(), rows.toString());
        } finally {
            if (System.getProperty("fastrsc.deployment.keep") == null) {
                delete(work);
            }
        }
    }

    /** The scenario, recorded: every exchange it relies on checked as it happens. */
    private static void record(LocalPostgres pg, String url, Path jar, Path dataRoot, Path logs, Path out) throws IOException {
        RsaKeys keys = RsaKeys.load(dataRoot);
        List<Recorder.WorldSpec> worlds = List.of(world(1, "One", "authentic", 11, Map.of()),
                world(2, "Two", "cabbage", 22, Map.of("want_clans", "true")),
                world(3, "Three", "coleslaw", 33, Map.of("want_clans", "true", "want_global_friend", "false")),
                world(4, "Four", "cabbage", 44, Map.of()));
        try (Recorder rec = Recorder.start(jar, dataRoot, logs, url, pg.user(), "postgres",
                List.of("authentic", "cabbage", "coleslaw"), worlds, out, "social-postgres")) {
            List<Player> online = new ArrayList<>();
            Player ann = new Player("ann", rec.connect(1));
            Player bea = new Player("bea", rec.connect(2));
            Player dee = new Player("dee", rec.connect(2));
            Player cal = new Player("cal", rec.connect(3));
            for (Player p : List.of(ann, bea, dee, cal)) {
                p.login(PASSWORD, keys);
                online.add(p);
            }
            until(rec, online, 5, () -> online.stream().allMatch(Player::loggedIn), "all logged in");
            // Each joins at the tick after its answer; a packet before that takes the pre-login path.
            steps(rec, online, 2);

            // Global chat is every world's but Three's: One's line reaches Two at its next boundary.
            int[] a = marks(ann, bea, dee, cal);
            global(ann, "hello everyone");
            until(rec, online, 10, () -> heard(bea, a[1], "[@gre@ann@ora@]: ") && heard(dee, a[2], "[@gre@ann@ora@]: "), "Two hears One");
            assertTrue(heard(ann, a[0], "@cya@Global$@ora@[@gre@ann@ora@]: @cya@"), lines(ann, a[0]).toString());
            global(cal, "anyone there");
            steps(rec, online, 4);
            assertTrue(!heard(cal, a[3], "Global$"), lines(cal, a[3]).toString());
            assertTrue(!heard(ann, a[0], "cal") && !heard(bea, a[1], "cal"), lines(bea, a[1]).toString());

            // A clan on Two: its maker, a member of Two by invitation.
            dee.send(111, (byte) 11, (byte) 0);
            cal.send(111, (byte) 11, (byte) 0);
            steps(rec, online, 2);
            int[] b = marks(ann, bea, dee, cal);
            clan(bea, 0, "Greens", "GRN");
            until(rec, online, 5, () -> heard(bea, b[1], "message 0: You have created clan: Greens"), "bea makes Greens");
            clan(bea, 2, "dee");
            until(rec, online, 5, () -> heard(dee, b[2], "clan invitation from bea to Greens"), "dee is invited");
            clan(dee, 3);
            until(rec, online, 5, () -> heard(bea, b[1], "message 9 from dee: @whi@[@cla@Greens@whi@] dee has joined the clan!"),
                    "dee joins");

            // An invitation across worlds: made on Three, its answer back on Two; the join seen on Two from Three.
            clan(bea, 2, "cal");
            until(rec, online, 10, () -> heard(cal, b[3], "clan invitation from bea to Greens")
                    && heard(bea, b[1], "message 0: You have invited cal to your clan"), "cal is invited from Two");
            assertTrue(heard(cal, b[3], "message 0: bea has invited you to join clan: [@cla@Greens@whi@]"), lines(cal, b[3]).toString());
            clan(cal, 3);
            until(rec, online, 10, () -> heard(bea, b[1], "message 9 from cal: @whi@[@cla@Greens@whi@] cal has joined the clan!")
                    && heard(dee, b[2], "clan Greens <GRN> led by bea: bea/1+ dee/0+ cal/0+"), "Two sees cal join from Three");
            assertTrue(heard(cal, b[3], "clan Greens <GRN> led by bea: bea/1+ dee/0+ cal/0+"), lines(cal, b[3]).toString());

            // Content's ::c on Two reaches its member on Two and the one on Three; its ::g on One reaches Two.
            int[] cc = marks(ann, bea, dee, cal);
            command(bea, "c greens unite");
            String clanLine = "message 9 from bea: @whi@[@cla@Greens@whi@] @cya@bea:@whi@ greens unite ";
            until(rec, online, 10, () -> heard(dee, cc[2], clanLine) && heard(cal, cc[3], clanLine), "Two and Three hear bea's ::c");
            assertTrue(heard(bea, cc[1], clanLine), lines(bea, cc[1]).toString());
            command(ann, "g from content");
            until(rec, online, 10, () -> heard(bea, cc[1], "[@gre@ann@ora@]: @cya@From content"), "Two hears One's ::g");
            assertTrue(heard(ann, cc[0], "@cya@Global$@ora@[@gre@ann@ora@]: @cya@From content"), lines(ann, cc[0]).toString());

            // A world without clans holds no clan member: ann is on One.
            clan(bea, 2, "ann");
            until(rec, online, 5, () -> heard(bea, b[1], "box: Player is not online or could not be found!"), "ann is on no clan world");

            // A rank and the settings from Two, shown on Three; the list; a kick across worlds.
            int[] c = marks(ann, bea, dee, cal);
            clan(bea, 6, "cal", 2);
            until(rec, online, 10, () -> heard(cal, c[3], "message 9: @whi@[@cla@Greens@whi@] Congratulations! cal has been promoted to"
                    + " general rank.") && heard(cal, c[3], "clan Greens <GRN> led by bea: bea/1+ dee/0+ cal/2+"), "Three sees the rank");
            clan(bea, 7, 0, 2);
            until(rec, online, 10, () -> heard(cal, c[3], "clan settings 211 allowed 10"), "Three sees the settings");
            clan(dee, 8);
            until(rec, online, 5, () -> heard(dee, c[2], "clan list #1 Greens <GRN> 3 members, search 1"), "the list");
            clan(bea, 5, "cal");
            until(rec, online, 10, () -> heard(cal, c[3], "message 0: You have left clan: Greens")
                    && heard(dee, c[2], "message 9: @whi@[@cla@Greens@whi@] cal left Greens"), "cal kicked from Two");
            assertTrue(heard(cal, c[3], "clan left"), lines(cal, c[3]).toString());

            // dee hops to Four, of its own realm and without clans: shown offline on Two, shown nothing on Four, still a member.
            int[] d = marks(ann, bea, dee, cal);
            dee.logout();
            online.remove(dee);
            until(rec, online, 10, () -> heard(bea, d[1], "clan Greens <GRN> led by bea (leading): bea/1+ dee/0-"), "dee offline on Two");
            Player hopped = hop(rec, online, "dee", 4, keys);
            online.add(hopped);
            steps(rec, online, 4);
            assertTrue(lines(hopped, 0).stream().noneMatch(l -> l.startsWith("clan")), lines(hopped, 0).toString());
            Player there = hopped;
            int e = lines(there, 0).size();
            global(ann, "still here");
            until(rec, online, 10, () -> heard(bea, d[1], "[@gre@ann@ora@]: @cya@Still") && heard(there, e, "[@gre@ann@ora@]: @cya@Still"),
                    "Two and Four hear One again");

            // ann's first login in the cabbage realm: Four's store makes its character at Four's game time.
            ann.logout();
            online.remove(ann);
            Player annOnFour = hop(rec, online, "ann", 4, keys);
            online.add(annOnFour);
            steps(rec, online, 4);
            assertTrue(lines(annOnFour, 0).stream().noneMatch(l -> l.startsWith("clan")), lines(annOnFour, 0).toString());

            steps(rec, online, 4);
            for (Player p : online) {
                p.logout();
            }
            until(rec, List.of(), 10, () -> online.stream().allMatch(p -> p.conn.serverClosed()), "all logged out");
            rec.steps(2);
            rec.finish();
        }
    }

    private static Recorder.WorldSpec world(int number, String name, String realm, long seed, Map<String, String> extra) {
        Map<String, String> o = new TreeMap<>();
        o.put("server_name", name);
        o.put("boot_seed", Long.toString(seed));
        o.put("clock_origin", Long.toString(CLOCK_ORIGIN));
        o.put("session_id_sender_timer", "0");
        o.put("auto_create_accounts", "true");
        o.put("auto_create_group_id", "10");
        // Global chat is open to all here, without content's ::globalrules.
        o.put("want_global_rules_agreement", "false");
        o.putAll(extra);
        return new Recorder.WorldSpec(number, name, realm, "uranium.conf", o, 4);
    }

    /**
     * A login on world {@code number} after a logout elsewhere: answered "already logged in" until the old world's final
     * save commits, then let in.
     */
    private static Player hop(Recorder rec, List<Player> online, String name, int number, RsaKeys keys) throws IOException {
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
        assertTrue(p.loggedIn(), name + " on world " + number);
        return p;
    }

    // ---- the client's side ----

    /** 38: a command, without its {@code ::}. */
    private static void command(Player p, String text) throws IOException {
        p.send(38, text.getBytes(StandardCharsets.ISO_8859_1));
    }

    /** 218 to {@code Global$}: a global chat line (FriendHandler.java:177-185). */
    private static void global(Player p, String line) throws IOException {
        p.privateMessage("Global$", line);
    }

    /** 199, option 11: the clan option and its fields. */
    private static void clan(Player p, int option, Object... fields) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        b.write(11);
        b.write(option);
        for (Object o : fields) {
            if (o instanceof String s) {
                b.writeBytes((s + "\n").getBytes(StandardCharsets.ISO_8859_1));
            } else {
                b.write((Integer) o);
            }
        }
        p.send(199, b.toByteArray());
    }

    private static int[] marks(Player... ps) {
        int[] m = new int[ps.length];
        for (int i = 0; i < ps.length; i++) {
            m[i] = lines(ps[i], 0).size();
        }
        return m;
    }

    private static boolean heard(Player p, int from, String text) {
        return lines(p, from).stream().anyMatch(l -> l.contains(text));
    }

    /** What a test reads of the frames from line {@code from} on: server messages by type, boxes, the clan packets. */
    static List<String> lines(Player p, int from) {
        List<String> out = new ArrayList<>();
        for (Player.Frame f : p.frames()) {
            String l = line(f.opcode(), f.payload());
            if (l != null) {
                out.add(l);
            }
        }
        return out.subList(Math.min(from, out.size()), out.size());
    }

    private static String line(int opcode, byte[] p) {
        return switch (opcode) {
            case 131 -> {
                List<String> s = strings(p, 6);
                yield "message " + (p[4] & 0xff) + ((p[5] & 1) == 0 ? "" : " from " + s.get(1)) + ": " + s.get(0);
            }
            case 89, 222 -> (opcode == 89 ? "box: " : "big box: ") + strings(p, 0).get(0);
            case 112 -> switch (p[0]) {
                case 0 -> {
                    List<String> s = strings(p, 1);
                    StringBuilder b = new StringBuilder("clan " + s.get(0) + " <" + s.get(1) + "> led by " + s.get(2));
                    int at = 1 + s.get(0).length() + s.get(1).length() + s.get(2).length() + 3;
                    b.append(p[at] == 1 ? " (leading)" : "").append(':');
                    int n = p[at + 1];
                    at += 2;
                    for (int i = 0; i < n; i++) {
                        String m = strings(p, at).get(0);
                        at += m.length() + 1;
                        b.append(' ').append(m).append('/').append(p[at]).append(p[at + 1] == 1 ? "+" : "-");
                        at += 2;
                    }
                    yield b.toString();
                }
                case 1 -> "clan left";
                case 2 -> "clan invitation from " + strings(p, 1).get(0) + " to " + strings(p, 1).get(1);
                case 3 -> "clan settings " + p[1] + p[2] + p[3] + " allowed " + p[4] + p[5];
                case 4 -> {
                    StringBuilder b = new StringBuilder("clan list");
                    int n = ((p[1] & 0xff) << 8) | (p[2] & 0xff);
                    int at = 3;
                    for (int i = 0; i < n; i++) {
                        int id = ((p[at] & 0xff) << 8) | (p[at + 1] & 0xff);
                        List<String> s = strings(p, at + 2);
                        at += 2 + s.get(0).length() + 1 + s.get(1).length() + 1;
                        b.append(" #").append(id).append(' ').append(s.get(0)).append(" <").append(s.get(1)).append("> ").append(p[at])
                                .append(" members, search ").append(p[at + 1]);
                        at += 2 + 4 + 2;
                    }
                    yield b.toString();
                }
                default -> "clan ?";
            };
            default -> null;
        };
    }

    private static List<String> strings(byte[] p, int from) {
        List<String> out = new ArrayList<>();
        int start = from;
        for (int i = from; i < p.length; i++) {
            if (p[i] == 10) {
                out.add(new String(p, start, i - start, StandardCharsets.UTF_8));
                start = i + 1;
            }
        }
        return out;
    }

    // ---- the host's side ----

    private static void until(Recorder rec, List<Player> online, int steps, BooleanSupplier done, String what) throws IOException {
        for (int i = 0; i < steps && !done.getAsBoolean(); i++) {
            rec.step();
            beat(rec, online);
        }
        assertTrue(done.getAsBoolean(), what + " within " + steps + " ticks");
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

    private static int freshJvm(Path jar, Path dataRoot, Path recorded, Path out, Path logs, Path output)
            throws IOException, InterruptedException {
        String java = ProcessHandle.current().info().command().orElseThrow();
        List<String> cmd = new ArrayList<>(List.of(java, "-Xmx1536m", "-XX:MaxMetaspaceSize=1g", "--enable-native-access=ALL-UNNAMED",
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
