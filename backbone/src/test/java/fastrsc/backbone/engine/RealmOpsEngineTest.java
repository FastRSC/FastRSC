package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.server.login.RsaKeys;
import fastrsc.server.ops.MetricsEndpoint;
import com.sun.net.httpserver.HttpServer;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Three live worlds in one JVM, two of the realm {@code authentic} and one of {@code cabbage}, over real sockets:
 * {@code max_players_per_ip} counts a host's players across its realm's worlds and answers the login past it with
 * upstream's IP_IN_USE, 6 (LoginRequest.java:248-252), while another realm and another host count their own; and the
 * JVM's metrics endpoint shows each world, its realm, the logins and their refusals by code, and its place in the
 * deployment; and the world with {@code want_pcap_logging} records its session, closed as it stops; and a moderator's
 * command on the world whose conf wants Discord's staff webhook is posted there as upstream's line
 * (DiscordService.java:449-463), before it runs (CommandHandler.java:121-124). Runs only with
 * {@code -Dfastrsc.dataRoot}, with {@code -Pfastrsc.testHeap=1536m}.
 */
class RealmOpsEngineTest {

    private static final int LIMIT = 2;

    private static DeploymentConfig.World world(int number, String realm, Path root, Path logs, Map<String, String> extra) {
        DeploymentConfig.World w = Deployed.world(number, root, logs);
        Map<String, String> o = new LinkedHashMap<>(w.overrides());
        o.put("max_players_per_ip", String.valueOf(LIMIT));
        o.put("want_pcap_logging", String.valueOf(realm.equals(Fixtures.CABBAGE)));
        o.putAll(extra);
        return new DeploymentConfig.World(number, w.name(), realm, w.dataRoot(), w.conf(), o, false, w.storeLanes(), logs, w.lazyAutosaves());
    }

    private static int login(int port, String name, String from, RsaKeys keys, List<Client> online) throws Exception {
        Client c = Client.connectFrom(port, name, from);
        c.sendLogin(Deployed.PASSWORD, keys);
        int answer = c.answer();
        if ((answer & 0x40) != 0) {
            assertNotNull(c.await(f -> true, Duration.ofSeconds(10)), name + " entered");
            online.add(c);
        } else {
            c.close();
        }
        return answer;
    }

    private static String scrape(int port) throws Exception {
        return HttpClient.newHttpClient().send(HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + "/metrics")).build(),
                HttpResponse.BodyHandlers.ofString()).body();
    }

    @Test
    void players_per_ip_count_across_the_realm_and_the_metrics_show_it(@TempDir Path logs) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Deployed.accounts(url, root, "a1", "a2", "a3", "a4", "b1", "c1", "m1");
        Pg.exec(url, "UPDATE users SET rank = 3 WHERE id = (SELECT user_id FROM accounts WHERE username = 'm1')");
        RsaKeys keys = RsaKeys.load(root);
        List<String> posted = Collections.synchronizedList(new ArrayList<>());
        HttpServer webhook = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        webhook.createContext("/staff", x -> {
            posted.add(new String(x.getRequestBody().readAllBytes(), StandardCharsets.UTF_8));
            x.sendResponseHeaders(204, -1);
            x.close();
        });
        webhook.start();
        Map<String, String> discord = Map.of("want_discord_staff_commands", "true",
                "discord_staff_commands_webhook_url", "http://127.0.0.1:" + webhook.getAddress().getPort() + "/staff");
        DeploymentConfig config = new DeploymentConfig(Deployed.database(url), false, Fixtures.EXPIRY, Duration.ofSeconds(1),
                Duration.ofMinutes(10), java.util.OptionalInt.empty(), List.of(Fixtures.AUTHENTIC, Fixtures.CABBAGE),
                List.of(world(1, Fixtures.AUTHENTIC, root, logs, discord), world(2, Fixtures.AUTHENTIC, root, logs, Map.of()),
                        world(3, Fixtures.CABBAGE, root, logs, Map.of())),
                Map.of(), "off");
        List<Client> online = new ArrayList<>();
        try (Worlds worlds = Worlds.boot(config); MetricsEndpoint metrics = MetricsEndpoint.start("127.0.0.1:0")) {
            int one = worlds.worlds().get(0).server().port();
            int two = worlds.worlds().get(1).server().port();
            int three = worlds.worlds().get(2).server().port();
            try {
                assertEquals(0x40, login(one, "a1", "127.0.0.2", keys, online) & 0x40);
                assertEquals(0x40, login(two, "a2", "127.0.0.2", keys, online) & 0x40);
                assertEquals(6, login(one, "a3", "127.0.0.2", keys, online), "the realm's third from the host");
                assertEquals(6, login(two, "a4", "127.0.0.2", keys, online), "on either of its worlds");
                assertEquals(0x40, login(three, "c1", "127.0.0.2", keys, online) & 0x40, "the other realm counts its own");
                assertEquals(0x40, login(one, "b1", "127.0.0.3", keys, online) & 0x40, "another host counts its own");

                String body = scrape(metrics.port());
                for (String line : List.of(
                        "fastrsc_world_info{world=\"1\",realm=\"authentic\",name=\"One\"} 1",
                        "fastrsc_world_info{world=\"3\",realm=\"cabbage\",name=\"W3\"} 1",
                        "fastrsc_players_online{world=\"1\",realm=\"authentic\"} 2",
                        "fastrsc_players_online{world=\"2\",realm=\"authentic\"} 1",
                        "fastrsc_realm_players_online{realm=\"authentic\"} 3",
                        "fastrsc_realm_players_online{realm=\"cabbage\"} 1",
                        "fastrsc_players_by_family{world=\"1\",realm=\"authentic\",family=\"custom\"} 2",
                        "fastrsc_logins_total{world=\"1\",realm=\"authentic\"} 2",
                        "fastrsc_login_refusals_total{world=\"1\",realm=\"authentic\",code=\"6\"} 1",
                        "fastrsc_login_refusals_total{world=\"2\",realm=\"authentic\",code=\"6\"} 1",
                        "fastrsc_connections{world=\"1\",realm=\"authentic\",transport=\"tcp\"} 2",
                        "fastrsc_database_up{world=\"1\",realm=\"authentic\"} 1",
                        "fastrsc_fenced{world=\"2\",realm=\"authentic\"} 0",
                        "fastrsc_bus_lag_messages{world=\"3\",realm=\"cabbage\"} ")) {
                    assertTrue(body.contains(line), line + " in\n" + body);
                }
                assertTrue(body.matches("(?s).*fastrsc_tick_seconds_count\\{world=\"2\",realm=\"authentic\"} [1-9].*"), body);

                // a1 leaves world 1: its host's count in the realm falls, and the next from it gets in on world 2.
                Client a1 = online.removeFirst();
                assertTrue(a1.logOut(Duration.ofSeconds(20)));
                a1.close();
                assertEquals(0x40, login(two, "a3", "127.0.0.2", keys, online) & 0x40, "a1's place, freed at its logout");
                assertEquals(6, login(one, "a4", "127.0.0.2", keys, online));

                assertEquals(0x40, login(one, "m1", "127.0.0.4", keys, online) & 0x40);
                online.getLast().send(38, "nosuchcommand a b".getBytes(StandardCharsets.ISO_8859_1));
                long deadline = System.nanoTime() + Duration.ofSeconds(10).toNanos();
                while (posted.isEmpty() && System.nanoTime() < deadline) {
                    Thread.sleep(50);
                }
                assertEquals(1, posted.size(), posted.toString());
                assertTrue(posted.getFirst().matches("\\{\"content\": \"\\[\\d{4}-\\d\\d-\\d\\d \\d\\d:\\d\\d:\\d\\d] \\[One] Mod m1: "
                        + "\\[X: \\d+, Y: \\d+] used command: ::nosuchcommand a b\", \"allowed_mentions\": \\{\"parse\": \\[]}}"), posted.getFirst());
            } finally {
                for (Client c : online) {
                    c.close();
                }
            }
        } finally {
            webhook.stop(0);
        }
        // World W3 records its sessions (want_pcap_logging): c1's, closed by the world's stop, its metadata first.
        java.util.List<Path> recorded;
        try (var walk = java.nio.file.Files.walk(logs.resolve("pcaps"))) {
            recorded = walk.filter(f -> f.toString().endsWith(".pcap.gz")).toList();
        }
        assertEquals(1, recorded.size(), recorded.toString());
        assertTrue(recorded.getFirst().startsWith(logs.resolve("pcaps").resolve("W3").resolve("c1")), recorded.toString());
        byte[] pcap;
        try (var in = new java.util.zip.GZIPInputStream(java.nio.file.Files.newInputStream(recorded.getFirst()))) {
            pcap = in.readAllBytes();
        }
        java.nio.ByteBuffer b = java.nio.ByteBuffer.wrap(pcap);
        assertEquals(0xa1b2c3d4, b.getInt(0));
        assertEquals(fastrsc.server.net.Pcap.VIRTUAL_OPCODE_SERVER_METADATA, b.getInt(24 + 16 + 15), "the metadata first");
        assertTrue(pcap.length > 1000, "the session's frames: " + pcap.length + " bytes");
    }
}
