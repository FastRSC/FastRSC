package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.stream.Stream;
import java.util.zip.GZIPInputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A logout whose final save lands with its commit answer lost, as the soak's faults leave one (docs/item-integrity.md
 * §14.7): the world, told the database is out of reach, asks the save again once it answers,
 * a deliberate deviation (design §2, D-postgres-wait).
 * The world is in a JVM of its own and reaches its database through a proxy the test cuts while the commit is held at
 * its end. Needs {@code -Dfastrsc.dataRoot} and the jar of {@code :backbone:fatJar}.
 */
class LostAnswerLogoutTest {

    private static final int IRON_SHORT_SWORD = 1;
    private static final int X = 120;
    private static final int Y = 648;

    /**
     * The giver trades its sword away, both saved, and logs out; its final save's commit lands unanswered. Asked again,
     * the save finds its own release made and answers committed: the player leaves saved, not unsaved. Its next session
     * starts after that save, so the sword written for it while it was offline is no change this world's log must show,
     * and every span between its committed saves adds up.
     */
    @Test
    void a_logout_whose_answer_was_lost_is_answered_committed_and_its_spans_add_up(@TempDir Path dir) throws Exception {
        try (KilledWorld w = KilledWorld.with(dir, "giver", "taker").proxied().overriding("audit_movements=true")) {
            w.give("giver", IRON_SHORT_SWORD, 1).at("giver", X, Y).at("taker", X + 1, Y).boot();
            Client giver = w.logIn("giver");
            Client taker = w.logIn("taker");
            w.pass(Duration.ofSeconds(1));
            HandOvers.trade(w, giver, taker, IRON_SHORT_SWORD, 1);
            w.until(HandOvers.held(() -> w.stored("taker", IRON_SHORT_SWORD) == 1), "the trade's saves");

            // The next commit that clears a character's holder, a final save's, sleeps at its end; the world's link is cut
            // while it does, so it lands and the world is told the database is out of reach.
            Pg.exec(w.url, "CREATE SEQUENCE stalls");
            Pg.exec(w.url, "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                    + " IF nextval('stalls') = 1 THEN PERFORM pg_sleep(2); END IF; RETURN NULL; END $$");
            Pg.exec(w.url, "CREATE CONSTRAINT TRIGGER stall AFTER UPDATE ON characters DEFERRABLE INITIALLY DEFERRED"
                    + " FOR EACH ROW WHEN (NEW.holder = 0 AND OLD.holder <> 0) EXECUTE FUNCTION stall()");
            CompletableFuture<Void> out = CompletableFuture.runAsync(() -> {
                try {
                    w.logOut(giver, "giver");
                } catch (Exception e) {
                    throw new IllegalStateException(e);
                }
            });
            until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'") > 0, "the final save's commit sleeps");
            w.proxy.partition();
            until(() -> Pg.one(w.url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'") == 0, "the commit lands");
            w.proxy.heal();
            out.get(60, TimeUnit.SECONDS);
            until(() -> afterTheOutage(w, "giver") != null, "the final save asked again and answered");
            assertEquals("committed", afterTheOutage(w, "giver"), "the final save's answer when asked again");
            assertTrue(!log(dir).contains("let giver go unsaved"), "the player left saved: " + log(dir));

            w.give("giver", IRON_SHORT_SWORD, 1);
            Client again = logIn(w, "giver");
            w.pass(Duration.ofSeconds(1));
            HandOvers.trade(w, again, taker, IRON_SHORT_SWORD, 1);
            w.until(HandOvers.held(() -> w.stored("taker", IRON_SHORT_SWORD) == 2), "the second trade's saves");
            String check = tool(w, "check", "all");
            assertTrue(check.contains(" 0 spans that the logged changes do not explain"), check);
        }
    }

    /**
     * The store's answer to the character's first save after the first it was told the database was out of reach for, in
     * the world's audit log; null before there is one.
     */
    private static String afterTheOutage(KilledWorld w, String name) throws IOException {
        List<String> answers = new ArrayList<>();
        try (Stream<Path> files = Files.list(w.audit())) {
            for (Path p : files.filter(p -> p.getFileName().toString().contains(".audit")).sorted().toList()) {
                try (InputStream raw = Files.newInputStream(p);
                        InputStream in = p.getFileName().toString().endsWith(".gz") ? new GZIPInputStream(raw) : raw) {
                    for (String l : new String(in.readAllBytes(), StandardCharsets.ISO_8859_1).split("\n")) {
                        String[] c = l.split("\t", -1);
                        if (c.length > 6 && c[0].equals("A") && c[5].equalsIgnoreCase(name)) {
                            answers.add(c[6]);
                        }
                    }
                }
            }
        }
        int out = answers.indexOf("unreachable");
        return out < 0 || out + 1 >= answers.size() ? null : answers.get(out + 1);
    }

    /** {@code name} logged in, a login refused while the world still lets the last session go tried again, as a client would. */
    private static Client logIn(KilledWorld w, String name) throws Exception {
        for (int i = 0; ; i++) {
            try {
                return w.logIn(name);
            } catch (AssertionError e) {
                if (i == 9) {
                    throw e;
                }
                w.pass(Duration.ofSeconds(1));
            }
        }
    }

    private static String log(Path dir) throws IOException {
        Path one = dir.resolve("one.log");
        return Files.exists(one) ? Files.readString(one) : "";
    }

    private static String tool(KilledWorld w, String... command) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        String[] args = new String[2 + command.length];
        args[0] = w.audit().toString();
        args[1] = "one";
        System.arraycopy(command, 0, args, 2, command.length);
        try (PrintStream out = new PrintStream(b, true, StandardCharsets.UTF_8)) {
            fastrsc.server.audit.AuditTool.run(args, out);
        }
        return b.toString(StandardCharsets.UTF_8);
    }

    private interface Check {
        boolean holds() throws Exception;
    }

    private static void until(Check done, String what) throws Exception {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
        while (!done.holds()) {
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + what);
            Thread.sleep(20);
        }
    }
}
