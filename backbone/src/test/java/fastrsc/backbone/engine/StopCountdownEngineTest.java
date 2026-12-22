package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.server.login.RsaKeys;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.Writer;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.Properties;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code systemctl stop}'s SIGTERM to a realm's JVM, the deployment's {@code Main} on a properties file, with
 * {@code stop_countdown_seconds}: its player is sent upstream's update countdown (52, SEND_SYSTEM_UPDATE,
 * ActionSender.java:1976-1980) at once, logged out when it runs out, saved where it stood, and its session freed with the
 * world's instance down; the JVM exits as SIGTERM's 143. Needs {@code -Dfastrsc.dataRoot}.
 */
class StopCountdownEngineTest {

    private static final Pattern LISTENING = Pattern.compile("world (\\d+) \\(.*\\) listening on (\\d+)");
    private static final int COUNTDOWN = 10;

    @Test
    void sigterm_counts_down_then_saves_and_frees_every_session(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, "stopper");
        RsaKeys keys = RsaKeys.load(root);
        Properties p = Deployed.properties(url, root, dir, 1);
        p.setProperty("world.1.overrides", p.getProperty("world.1.overrides") + ", stop_countdown_seconds=" + COUNTDOWN);
        p.setProperty("metrics.listen", "off");
        Path props = dir.resolve("one.properties");
        try (Writer w = Files.newBufferedWriter(props)) {
            p.store(w, "world 1 in a JVM of its own");
        }
        Process child = new ProcessBuilder(ProcessHandle.current().info().command().orElse("java"), "-Xmx512m",
                "--enable-native-access=ALL-UNNAMED", "-cp", System.getProperty("java.class.path"), "fastrsc.backbone.Main", props.toString())
                .redirectError(dir.resolve("one.err").toFile()).start();
        try {
            int port = port(child);
            try (Client c = Client.connect(port, "stopper")) {
                c.sendLogin(Deployed.PASSWORD, keys);
                assertEquals(0x40, c.answer() & 0x40);
                assertNotNull(c.await(f -> true, Duration.ofSeconds(10)), "entered the world");
                c.send(187, (byte) 0, (byte) 122, (byte) 2, (byte) 136);
                assertNotNull(c.await(f -> c.seen.x() == 122 && c.seen.y() == 648, Duration.ofSeconds(60)), "walked to 122, 648");
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world = 1"));

                long term = System.nanoTime();
                child.destroy();
                Client.Frame update = c.await(f -> f.opcode() == 52, Duration.ofSeconds(60));
                assertNotNull(update, "the countdown's packet");
                int fiftieths = ByteBuffer.wrap(update.payload()).getShort();
                // The countdown's event first runs the tick after it is made, the whole seconds left then (Server.java:986-996):
                // sent at once, its game time's whole length but that tick.
                assertEquals((int) ((COUNTDOWN - 1) / 32D * 50), fiftieths, "the configured length, as the custom client is sent it");
                assertNotNull(c.await(f -> f.opcode() == Client.LOGGED_OUT, Duration.ofSeconds(COUNTDOWN + 20)), "logged out at its end");
                assertTrue(System.nanoTime() - term >= TimeUnit.SECONDS.toNanos(COUNTDOWN - 1), "after the countdown, not before");
            }
            assertTrue(child.waitFor(60, TimeUnit.SECONDS), "the JVM exits");
            assertEquals(143, child.exitValue(), Files.readString(dir.resolve("one.err")));
        } finally {
            child.destroyForcibly();
        }
        assertEquals(122, Pg.one(url, "SELECT c.x FROM characters c JOIN accounts i ON i.id = c.account_id WHERE i.username = 'stopper'"),
                "saved where it stood");
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM game_sessions WHERE world IS NOT NULL"), "every session free");
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM worlds WHERE number = 1 AND up"), "the instance down");
    }

    private static int port(Process child) throws Exception {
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
}
