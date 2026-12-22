package fastrsc.harness.deployment;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.harness.compare.Finding;
import fastrsc.harness.replay.Relabel;
import fastrsc.harness.replay.ReplayDriver;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.testing.TestInputs;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.BooleanSupplier;
import java.util.stream.Stream;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

/**
 * The relabel replay (docs/hosted-engine.md §7): a world's recording of custom clients replayed with some of its players
 * played as hosted seats. Three players make their accounts, talk, befriend and message each other, and one logs out
 * and in again, its first try refused while its last session saves. Replayed with every other player relabelled, the
 * recording is clean: the other players' bytes, the digests, and each seat's records against its socket's bytes. A
 * token login the seat cannot make as recorded fails the replay unless allowed.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
class RelabelReplayTest {

    private static final String PASSWORD = "password1";
    private static final long CLOCK_ORIGIN = 1_794_618_000_000L;
    private static final int PUBLIC_CHAT = 216;
    private static final Map<String, String> ALLOWED = Map.of(
            "login-version", "the test's client logs in as 10010, a seat as its world's client_version",
            "login-limits", "the test's client sends no limits, a seat its world's");

    private static Path work;
    private static LocalPostgres pg;
    private static Path manifest;

    @BeforeAll
    static void record() throws Exception {
        work = Files.createTempDirectory("relabel-replay");
        pg = LocalPostgres.start();
        Path dataRoot = TestInputs.dataRoot();
        RsaKeys keys = RsaKeys.load(dataRoot);
        Path out = work.resolve("recorded");
        try (Recorder rec = Recorder.start(TestInputs.file("fastrsc.deploymentJar"), dataRoot, work.resolve("logs"), pg.fresh("record"),
                pg.user(), "memory", List.of("radium"), List.of(world()), out, "relabel")) {
            Player alice = new Player("alice", rec.connect(1));
            Player bob = new Player("bob", rec.connect(1));
            Player carol = new Player("carol", rec.connect(1));
            for (Player p : List.of(alice, bob, carol)) {
                p.login(PASSWORD, keys);
            }
            List<Player> all = List.of(alice, bob, carol);
            until(rec, all, 6, () -> all.stream().allMatch(Player::loggedIn), "all logged in");
            bob.send(PUBLIC_CHAT, ChatCipher.encode("hello there"));
            carol.addFriend("alice");
            alice.addFriend("carol");
            steps(rec, all, 3);
            alice.privateMessage("carol", "meet at the bank");
            carol.send(PUBLIC_CHAT, ChatCipher.encode("on my way"));
            // A logout is refused within ten seconds of the world's start.
            steps(rec, all, 20);
            alice.logout();
            until(rec, List.of(bob, carol), 10, () -> alice.conn.serverClosed(), "alice logged out");
            Player again = new Player("alice", rec.connect(1));
            again.login(PASSWORD, keys);
            for (int i = 0; i < 20 && !again.loggedIn(); i++) {
                steps(rec, List.of(bob, carol), 1);
                if (again.answer() == Player.ACCOUNT_LOGGEDIN) {
                    // Its last session's final save holds the account a tick or two.
                    again = new Player("alice", rec.connect(1));
                    again.login(PASSWORD, keys);
                }
            }
            assertTrue(again.loggedIn(), "alice back in");
            List<Player> now = List.of(again, bob, carol);
            again.send(PUBLIC_CHAT, ChatCipher.encode("back again"));
            steps(rec, now, 8);
            bob.logout();
            steps(rec, now, 4);
            rec.finish();
        }
        manifest = out.resolve(Manifest.FILE);
    }

    @AfterAll
    static void cleanUp() throws IOException {
        if (pg != null) {
            pg.close();
        }
        if (work != null && System.getProperty("fastrsc.deployment.keep") == null) {
            try (Stream<Path> walk = Files.walk(work)) {
                for (Path p : walk.sorted(Comparator.reverseOrder()).toList()) {
                    Files.deleteIfExists(p);
                }
            }
        }
    }

    private static DeploymentVerifier.Result replay(String name, Relabel.Config relabel) throws IOException {
        return DeploymentVerifier.verify(manifest, new DeploymentVerifier.Config(TestInputs.file("fastrsc.deploymentJar"),
                TestInputs.dataRoot(), null, work.resolve("logs-" + name), true, ReplayDriver.Options.defaults(), relabel),
                pg.fresh(name), pg.user());
    }

    @Test
    void every_other_player_relabelled_replays_clean() throws IOException {
        DeploymentVerifier.Result r = replay("every", new Relabel.Config(Relabel.Selection.parse("every-other", 1), ALLOWED));
        assertEquals(DeploymentVerifier.Status.CLEAN, r.status(), r.text());
        String summary = r.worlds().getFirst().notes().getLast();
        // alice's connections and carol's; bob's socket replays as recorded. The first logins make the accounts.
        assertTrue(summary.matches("relabelled [3-9] conn\\(s\\) of 2 of 3 custom player\\(s\\) \\(every-other\\); recorded logins: "
                + "2 × a login that makes the account[^;]*; [1-9]\\d* packet\\(s\\) as commands, [1-9]\\d* fact\\(s\\) over .*"
                + "allowed: .*login-version.*"), summary);
    }

    /**
     * Test I (docs/hosted-engine.md §8): the seats' bots caring about nothing, the same recording replays clean, every other
     * connection's bytes and the digests as recorded, the seats' records but the gated ones the sockets'.
     */
    @Test
    void every_other_player_relabelled_caring_about_nothing_replays_clean() throws IOException {
        DeploymentVerifier.Result r = replay("uninterested", new Relabel.Config(Relabel.Selection.parse("every-other", 1), ALLOWED, 0));
        assertEquals(DeploymentVerifier.Status.CLEAN, r.status(), r.text());
    }

    @Test
    void a_token_login_unlike_the_recorded_one_fails_unless_allowed() throws IOException {
        DeploymentVerifier.Result r = replay("strict", new Relabel.Config(Relabel.Selection.parse("alice", 1), Map.of()));
        assertEquals(DeploymentVerifier.Status.DIVERGED, r.status(), r.text());
        ReplayDriver.Outcome.Diverged d = assertInstanceOf(ReplayDriver.Outcome.Diverged.class, r.worlds().getFirst().outcome());
        Finding.Relabel f = assertInstanceOf(Finding.Relabel.class, d.findings().getFirst(), d.findings().toString());
        assertEquals("alice", f.player());
        assertTrue(f.what().startsWith("login version"), f.summary());
        assertEquals("10010", f.expected(), f.summary());
    }

    private static Recorder.WorldSpec world() {
        Map<String, String> o = new TreeMap<>();
        o.put("server_name", "One");
        o.put("boot_seed", "17");
        o.put("clock_origin", Long.toString(CLOCK_ORIGIN));
        o.put("session_id_sender_timer", "0");
        o.put("auto_create_accounts", "true");
        o.put("auto_create_group_id", "10");
        return new Recorder.WorldSpec(1, "One", "radium", "uranium.conf", o, 4);
    }

    /** {@code n} steps, each logged-in player beating every fifth tick as the client does. */
    private static void steps(Recorder rec, List<Player> players, int n) throws IOException {
        for (int i = 0; i < n; i++) {
            step(rec, players);
        }
    }

    private static void step(Recorder rec, List<Player> players) throws IOException {
        rec.step();
        if (rec.tick() % 5 == 0) {
            for (Player p : players) {
                if (p.loggedIn() && !p.conn.serverClosed()) {
                    p.heartbeat();
                }
            }
        }
    }

    private static void until(Recorder rec, List<Player> players, int n, BooleanSupplier done, String what) throws IOException {
        for (int i = 0; i < n && !done.getAsBoolean(); i++) {
            step(rec, players);
        }
        assertTrue(done.getAsBoolean(), what + " within " + n + " ticks");
    }
}
