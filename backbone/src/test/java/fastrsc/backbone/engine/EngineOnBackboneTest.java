package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.server.login.RsaKeys;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.Writer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The engine booted on the deployment (design §8), over real sockets, for two logins of one account sent together. On
 * one world, on two worlds in one JVM and on two in two JVMs, one login is let in and plays, and the other is answered
 * already logged in (4), a deliberate deviation (design §2, U1); the session's epoch moves once. Each runs three rounds,
 * the one in logging out between them.
 */
class EngineOnBackboneTest {

    private static final int ROUNDS = 3;
    private static final String NAME = "twice";
    private static final Pattern LISTENING = Pattern.compile("world (\\d+) \\(.*\\) listening on (\\d+)");

    private static long epoch(String url) {
        return Pg.one(url, "SELECT epoch FROM game_sessions WHERE account_id = (SELECT id FROM accounts WHERE lower(username) = '"
                + NAME + "')");
    }

    @Test
    void on_one_world_one_gets_in_and_the_other_is_already_logged_in(@TempDir Path logs) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, NAME);
        RsaKeys keys = RsaKeys.load(root);
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, logs, 1))) {
            int port = worlds.worlds().getFirst().server().port();
            for (int round = 1; round <= ROUNDS; round++) {
                try (Client a = Client.connect(port, NAME); Client b = Client.connect(port, NAME)) {
                    a.write(Client.loginFrame(NAME, Deployed.PASSWORD, keys));
                    b.write(Client.loginFrame(NAME, Deployed.PASSWORD, keys));
                    List<Integer> answers = new ArrayList<>(List.of(a.answer(), b.answer()));
                    Client in = (answers.get(0) & 0x40) != 0 ? a : b;
                    answers.sort(null);
                    assertEquals(Client.ACCOUNT_LOGGEDIN, answers.get(0), "round " + round + ": " + answers);
                    assertEquals(0x40, answers.get(1) & 0x40, "round " + round + ": " + answers);
                    assertTrue(in.await(f -> true, Duration.ofSeconds(10)) != null, "round " + round + ": the one let in is in");
                    assertEquals(round, epoch(url), "round " + round + ": one claim's write");
                    assertTrue(in.logOut(Duration.ofSeconds(20)), "round " + round + ": never logged out");
                    awaitReleased(url);
                }
            }
        }
    }

    @Test
    void on_two_worlds_in_one_jvm_one_gets_in_and_the_other_is_already_logged_in(@TempDir Path logs) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, NAME);
        RsaKeys keys = RsaKeys.load(root);
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, logs, 1, 2))) {
            rounds(url, keys, worlds.worlds().get(0).server().port(), worlds.worlds().get(1).server().port());
        }
    }

    @Test
    void on_two_worlds_in_two_jvms_one_gets_in_and_the_other_is_already_logged_in(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, NAME);
        RsaKeys keys = RsaKeys.load(root);
        Path props = dir.resolve("two.properties");
        try (Writer w = Files.newBufferedWriter(props)) {
            Deployed.properties(url, root, dir, 2).store(w, "world 2 in a JVM of its own");
        }
        Process child = new ProcessBuilder(ProcessHandle.current().info().command().orElse("java"), "-Xmx512m",
                "--enable-native-access=ALL-UNNAMED", "-cp", System.getProperty("java.class.path"), "fastrsc.backbone.Main", props.toString())
                .redirectError(dir.resolve("two.err").toFile()).start();
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, dir, 1))) {
            int childPort = childPort(child);
            rounds(url, keys, worlds.worlds().getFirst().server().port(), childPort);
        } finally {
            child.destroy();
            if (!child.waitFor(30, TimeUnit.SECONDS)) {
                child.destroyForcibly();
            }
        }
    }

    /**
     * A world whose instance is declared down while it runs (as a reaper does to a world that could not reach the
     * database) finds itself fenced at its next heartbeat and stops at its next tick boundary, saving nobody: its
     * player's connection ends and neither the character nor the session is written. Then the process exits with
     * {@code FENCED_STATUS}, for its supervisor to boot the realm again.
     */
    @Test
    void a_fenced_world_stops_without_saving_anyone(@TempDir Path logs) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, NAME);
        RsaKeys keys = RsaKeys.load(root);
        java.util.concurrent.atomic.AtomicInteger exited = new java.util.concurrent.atomic.AtomicInteger(-1);
        try (Worlds worlds = Worlds.boot(Deployed.config(url, root, logs, 1), exited::set)) {
            try (Client c = Client.connect(worlds.worlds().getFirst().server().port(), NAME)) {
                c.write(Client.loginFrame(NAME, Deployed.PASSWORD, keys));
                assertEquals(0x40, c.answer() & 0x40);
                assertTrue(c.await(f -> true, Duration.ofSeconds(10)) != null, "in");
                // The join's login stamp is written off the game thread, the character's first write: read past it.
                long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
                while (characterWrites(url).get(1) == 0) {
                    assertTrue(System.nanoTime() < deadline, "the login's stamp is written");
                    Thread.sleep(50);
                }
                List<Long> written = characterWrites(url);
                Pg.exec(url, "UPDATE worlds SET up = false WHERE number = 1");
                assertTrue(c.await(f -> false, Duration.ofSeconds(20)) == null && c.ended(), "the fenced world let its player go");
                assertTrue(worlds.worlds().getFirst().node().fenced());
                assertEquals(written, characterWrites(url), "nothing written");
                long exitBy = System.nanoTime() + TimeUnit.SECONDS.toNanos(20);
                while (exited.get() < 0 && System.nanoTime() < exitBy) {
                    Thread.sleep(50);
                }
                assertEquals(fastrsc.server.GameServer.FENCED_STATUS, exited.get(), "the process exits once the world has stopped");
            }
        }
    }

    /**
     * A save the store refuses because another world took the session (its epoch moved on) lets the player go with no
     * further write: logged out at once, its logout's save skipped.
     */
    @Test
    void a_save_refused_with_session_lost_lets_the_player_go_unsaved(@TempDir Path logs) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, NAME);
        RsaKeys keys = RsaKeys.load(root);
        fastrsc.backbone.DeploymentConfig config = Deployed.config(url, root, logs, 1);
        config.worlds().getFirst().overrides().put("auto_save", "2000");
        try (Worlds worlds = Worlds.boot(config)) {
            try (Client c = Client.connect(worlds.worlds().getFirst().server().port(), NAME)) {
                c.write(Client.loginFrame(NAME, Deployed.PASSWORD, keys));
                assertEquals(0x40, c.answer() & 0x40);
                assertTrue(c.await(f -> true, Duration.ofSeconds(10)) != null, "in");
                // Another world's claim: the session's epoch and the character's holder moved on together (docs/schema.md §2.3).
                Pg.exec(url, "WITH s AS (UPDATE game_sessions SET epoch = epoch + 1 RETURNING account_id, epoch)"
                        + " UPDATE characters c SET holder = s.epoch FROM s WHERE c.account_id = s.account_id AND c.holder <> 0");
                List<Long> written = characterWrites(url);
                assertTrue(c.await(f -> f.opcode() == Client.LOGGED_OUT, Duration.ofSeconds(20)) != null, "logged out");
                assertTrue(c.await(f -> false, Duration.ofSeconds(5)) == null && c.ended(), "let go");
                assertEquals(written, characterWrites(url), "nothing written");
            }
        }
    }

    /**
     * The character row's writing transaction and its last save's stamp, in microseconds: every save that commits
     * rewrites the row with its stamp.
     */
    private static List<Long> characterWrites(String url) {
        String identity = "(SELECT id FROM accounts WHERE lower(username) = '" + NAME + "')";
        return List.of(Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE account_id = " + identity),
                Pg.one(url, "SELECT coalesce(extract(epoch FROM saved_at) * 1000000, 0)::bigint FROM characters WHERE account_id = "
                        + identity));
    }

    private static int childPort(Process child) throws Exception {
        CompletableFuture<Integer> port = new CompletableFuture<>();
        Thread.ofVirtual().start(() -> {
            try (BufferedReader r = new BufferedReader(new InputStreamReader(child.getInputStream()))) {
                String line;
                while ((line = r.readLine()) != null) {
                    Matcher m = LISTENING.matcher(line);
                    if (m.find()) {
                        port.complete(Integer.parseInt(m.group(2)));
                    }
                }
                port.completeExceptionally(new IllegalStateException("the child world ended before it listened"));
            } catch (IOException e) {
                port.completeExceptionally(e);
            }
        });
        return port.get(120, TimeUnit.SECONDS);
    }

    /** Each round both worlds get the login at once: one answers it and lets it in, the other answers 4. */
    private static void rounds(String url, RsaKeys keys, int portOne, int portTwo) throws Exception {
        for (int round = 1; round <= ROUNDS; round++) {
            try (Client a = Client.connect(portOne, NAME); Client b = Client.connect(portTwo, NAME)) {
                a.write(Client.loginFrame(NAME, Deployed.PASSWORD, keys));
                b.write(Client.loginFrame(NAME, Deployed.PASSWORD, keys));
                List<Integer> answers = new ArrayList<>(List.of(a.answer(), b.answer()));
                Client in = (answers.get(0) & 0x40) != 0 ? a : b;
                answers.sort(null);
                assertEquals(Client.ACCOUNT_LOGGEDIN, answers.get(0), "round " + round + ": " + answers);
                assertEquals(0x40, answers.get(1) & 0x40, "round " + round + ": " + answers);
                assertTrue(in.await(f -> true, Duration.ofSeconds(10)) != null, "round " + round + ": the one let in is in");
                assertEquals(round, epoch(url), "round " + round + ": one grant");
                assertTrue(in.logOut(Duration.ofSeconds(20)), "round " + round + ": never logged out");
                awaitReleased(url);
            }
        }
    }

    /**
     * The logout's release, once its final save's commit is answered (design §8): until then the world still holds the
     * player, and a login is answered already logged in, as upstream's is until its save succeeds
     * (PlayerSaveRequest.java:43-45, :60-68).
     */
    private static void awaitReleased(String url) throws InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
        while (System.nanoTime() < deadline) {
            if (Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL") == 0) {
                return;
            }
            Thread.sleep(100);
        }
        throw new AssertionError("the session was never released");
    }
}
