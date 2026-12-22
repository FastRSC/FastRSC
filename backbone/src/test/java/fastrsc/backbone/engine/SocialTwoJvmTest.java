package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.server.login.RsaKeys;
import java.io.BufferedReader;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Global chat and a clan across two worlds in two JVMs, live on Postgres's bus (design §8): a global line each way, a
 * clan made on one world taking a member of the other by an invitation across them, its join seen on the maker's world,
 * the clan in the deployment's record. Needs {@code -Dfastrsc.dataRoot}.
 */
class SocialTwoJvmTest {

    private static final Pattern LISTENING = Pattern.compile("world (\\d+) \\(.*\\) listening on (\\d+)");
    private static final Duration WITHIN = Duration.ofSeconds(20);
    /** Clans on, and global chat without content's ::globalrules. */
    private static final String OVERRIDES = "server_port=0, session_id_sender_timer=0, want_clans=true, want_global_rules_agreement=false";

    @Test
    void global_chat_and_a_clan_across_two_jvms(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, "ann", "bea");
        RsaKeys keys = RsaKeys.load(root);
        Properties p = Deployed.properties(url, root, dir, 2);
        p.setProperty("world.2.overrides", OVERRIDES);
        Path props = dir.resolve("two.properties");
        try (Writer w = Files.newBufferedWriter(props)) {
            p.store(w, "world 2 in a JVM of its own");
        }
        Process child = new ProcessBuilder(ProcessHandle.current().info().command().orElse("java"), "-Xmx512m",
                "--enable-native-access=ALL-UNNAMED", "--add-exports", "java.base/jdk.internal.vm=ALL-UNNAMED", "-cp",
                System.getProperty("java.class.path"), "fastrsc.backbone.Main", props.toString())
                .redirectError(dir.resolve("two.err").toFile()).start();
        DeploymentConfig.World one = Deployed.world(1, root, dir);
        Map<String, String> overrides = new LinkedHashMap<>(one.overrides());
        overrides.put("want_clans", "true");
        overrides.put("want_global_rules_agreement", "false");
        DeploymentConfig config = new DeploymentConfig(Deployed.database(url), false, Fixtures.EXPIRY, Duration.ofSeconds(2),
                Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(Fixtures.RADIUM, Fixtures.KIMCHI), List.of(new DeploymentConfig.World(1, one.name(),
                        one.realm(), one.dataRoot(), one.conf(), overrides, false, one.storeLanes(), one.logDir(), false)), Map.of(), "off");
        try (Worlds worlds = Worlds.boot(config)) {
            int childPort = childPort(child);
            try (Client ann = Client.connect(worlds.worlds().getFirst().server().port(), "ann"); Client bea = Client.connect(childPort, "bea")) {
                ann.sendLogin(Deployed.PASSWORD, keys);
                bea.sendLogin(Deployed.PASSWORD, keys);
                assertEquals(0x40, ann.answer() & 0x40);
                assertEquals(0x40, bea.answer() & 0x40);
                // In once the world entry's frames come.
                assertNotNull(ann.await(f -> true, WITHIN));
                assertNotNull(bea.await(f -> true, WITHIN));
                // World 1 invites by bea's presence there.
                Worlds.World first = worlds.worlds().getFirst();
                fastrsc.server.social.Backbone index = first.host().backbone();
                long beaHash = fastrsc.server.login.Logins.usernameToHash("bea");
                long deadline = System.nanoTime() + WITHIN.toNanos();
                while (first.server().call(() -> index.online(beaHash), 5_000) == null && System.nanoTime() < deadline) {
                    Thread.sleep(50);
                }
                assertNotNull(first.server().call(() -> index.online(beaHash), 5_000), "bea's presence on world 1");

                bea.send(111, (byte) 11, (byte) 0);
                clan(ann, 0, "Greens", "GRN");
                assertNotNull(ann.await(text("You have created clan: Greens"), WITHIN));
                // The clan's record and its bus message are written in one transaction, so ann's line, posted once the
                // record has it, reaches world 2 after the clan does: bea hearing it means world 2 knows the clan.
                long recorded = System.nanoTime() + WITHIN.toNanos();
                while (Pg.one(url, "SELECT count(*) FROM clans WHERE NOT deleted") == 0 && System.nanoTime() < recorded) {
                    Thread.sleep(50);
                }
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM clans WHERE NOT deleted"), "the clan in the record");

                ann.privateMessage("Global$", "hello from one");
                assertNotNull(ann.await(text("@cya@Global$@ora@[@gre@ann@ora@]: @cya@Hello from one"), WITHIN), "ann's own line");
                assertNotNull(bea.await(text("@cya@Global$@ora@[@gre@ann@ora@]: @cya@Hello from one"), WITHIN), "bea hears ann's line");
                bea.privateMessage("Global$", "hello from two");
                assertNotNull(ann.await(text("@cya@Global$@ora@[@gre@bea@ora@]: @cya@Hello from two"), WITHIN), "ann hears bea's line");

                clan(ann, 2, "bea");
                assertNotNull(bea.await(f -> f.opcode() == 112 && f.payload()[0] == 2, WITHIN), "bea is invited from the other JVM");
                assertNotNull(ann.await(text("You have invited bea to your clan"), WITHIN), "the answer comes back");
                clan(bea, 3);
                assertNotNull(ann.await(text("bea has joined the clan!"), WITHIN), "ann sees bea join from the other JVM");
                assertNotNull(bea.await(f -> f.opcode() == 112 && f.payload()[0] == 0 && new String(f.payload(), StandardCharsets.UTF_8)
                        .contains("bea\n"), WITHIN), "bea has the clan's list");
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM clans WHERE NOT deleted"));
                assertEquals(2, Pg.one(url, "SELECT count(*) FROM clan_members"));
                ann.logOut(WITHIN);
                bea.logOut(WITHIN);
            }
        } finally {
            child.destroy();
            if (!child.waitFor(30, TimeUnit.SECONDS)) {
                child.destroyForcibly();
            }
        }
    }

    private static java.util.function.Predicate<Client.Frame> text(String s) {
        return f -> f.payload() != null && new String(f.payload(), StandardCharsets.UTF_8).contains(s);
    }

    /** 199, option 11: the clan option and its fields. */
    private static void clan(Client c, int option, Object... fields) throws IOException {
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
        c.send(199, b.toByteArray());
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
}
