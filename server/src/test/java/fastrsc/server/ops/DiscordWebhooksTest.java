package fastrsc.server.ops;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpServer;
import fastrsc.world.config.ServerConfig;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Upstream's Discord lines and embeds (DiscordService.java), as the webhooks sink posts them to a webhook on the
 * loopback address: the bodies byte for byte but for the time, each kind only while the conf wants it, the monitoring
 * line at most once an hour, never a private message's filter report; and the bot refused where its token is.
 */
class DiscordWebhooksTest {

    private static final Instant AT = Instant.parse("2026-11-15T12:34:56Z");
    private static final String STAMP = "[" + DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss").withZone(ZoneId.systemDefault()).format(AT) + "]";

    /** The conf's Discord part, every webhook at {@code url} and wanted when {@code want}. */
    static ServerConfig.Discord discord(String url, boolean want, boolean bot) {
        return new ServerConfig.Discord(url + "/auction", url + "/staff", url + "/monitoring", url + "/abuse", url + "/words", url + "/general",
                bot ? 1 : 0, want, want, want, want, want, want, bot, "localhost", false, false, 1000, 1000, url + "/downtime", want);
    }

    record Post(String path, String agent, String type, String body) {}

    private static final String NO_PINGS = " \"allowed_mentions\": {\"parse\": []}";

    private static HttpServer webhook(List<Post> posts) throws Exception {
        HttpServer http = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        http.createContext("/", x -> {
            posts.add(new Post(x.getRequestURI().getPath(), x.getRequestHeaders().getFirst("User-Agent"),
                    x.getRequestHeaders().getFirst("Content-Type"), new String(x.getRequestBody().readAllBytes(), StandardCharsets.UTF_8)));
            x.sendResponseHeaders(204, -1);
            x.close();
        });
        http.start();
        return http;
    }

    @Test
    void each_event_is_posted_as_upstreams_line(@TempDir Path root) throws Exception {
        List<Post> posts = Collections.synchronizedList(new ArrayList<>());
        HttpServer http = webhook(posts);
        try {
            String url = "http://127.0.0.1:" + http.getAddress().getPort();
            DiscordWebhooks sink = new DiscordWebhooks(discord(url, true, false), "Cabbage 1", root, line -> {});
            sink.accept(new OpsEvent.StaffCommand(AT, "Cabbage 1", 3, "alice", 120, 648, "::ban bob 0"));
            String names = String.join(", ", Collections.nCopies(400, "someone"));
            sink.accept(new OpsEvent.StaffAction(AT, "Cabbage 1", 1, "root", "Banned: " + names));
            sink.accept(new OpsEvent.ServerBehind(AT, "Cabbage 1", "Tick 9 is late: 700ms"));
            sink.accept(new OpsEvent.ServerBehind(AT, "Cabbage 1", "Tick 10 is late: 700ms"));
            sink.accept(new OpsEvent.FilterWordChanged(AT, "Cabbage 1", "alice", "badword", "zork", true));
            sink.accept(new OpsEvent.FilteredMessage(AT, "Cabbage 1", "bob", 120, 648, "public chat", "hi \"zork\"", "hi \"****\"",
                    List.of("badword: zork")));
            sink.accept(new OpsEvent.FilteredMessage(AT, "Cabbage 1", "bob", 120, 648, "private messages to carol", "zork", "****",
                    List.of("badword: zork")));
            sink.accept(new OpsEvent.Failure(AT, "Cabbage 1", new RuntimeException("This is just a test, please ignore:")));
            sink.close();

            List<Post> staffPosts = posts.stream().filter(p -> p.path().equals("/staff")).toList();
            Post staff = staffPosts.getFirst();
            assertEquals("openrsc", staff.agent());
            assertEquals("application/json; charset=UTF-8", staff.type());
            // Staff lines ping no one, a deliberate deviation (design §2, D-staff-posts-ping-no-one).
            assertEquals("{\"content\": \"" + STAMP + " [Cabbage 1] Mod alice: [X: 120, Y: 648] used command: ::ban bob 0\"," + NO_PINGS + "}",
                    staff.body());
            List<Post> action = staffPosts.subList(1, staffPosts.size());
            assertEquals(2, action.size(), "split under 2,000 characters");
            String prefix = STAMP + " [Cabbage 1] Admin root: ";
            assertTrue(action.get(0).body().startsWith("{\"content\": \"" + prefix + "Banned: someone, "), action.get(0).body());
            assertTrue(action.get(0).body().endsWith("someone, \"," + NO_PINGS + "}"), "broken after a \", \"");
            assertTrue(action.get(1).body().startsWith("{\"content\": \"" + prefix + "someone, "), action.get(1).body());
            assertEquals(2 * prefix.length() + ("Banned: " + names).length(),
                    action.stream().mapToInt(p -> p.body().length() - ("{\"content\": \"\"," + NO_PINGS + "}").length()).sum());

            List<Post> monitoring = posts.stream().filter(p -> p.path().equals("/monitoring")).toList();
            assertEquals(List.of("{\"content\": \"**=== Cabbage 1===**\\nTick 9 is late: 700ms\"}"), monitoring.stream().map(Post::body).toList(),
                    "the second within the hour dropped");

            List<Post> words = posts.stream().filter(p -> p.path().equals("/words")).toList();
            assertEquals(2, words.size(), "the private message's report never made");
            assertEquals("{ \"content\": \"\", \"embeds\": [ { \"title\": \"**===  badword added by alice   ===**\", \"color\": 1087508,"
                    + " \"description\": \"**alice** added the word **zork** to **badwords.txt**\\n\\nThis change was made on the **Cabbage 1**"
                    + " server, but will take effect on all servers with filtering enabled either when they reboot, or if the command"
                    + " **::syncgoodwordsbadwords** aka **::sgb** is run.\" } ] }", words.get(0).body());
            assertEquals("{ \"content\": \"\", \"embeds\": [ { \"title\": \"**===  Message by bob was censored on Cabbage 1  ===**\","
                    + " \"color\": 10949120, \"description\": \"**bob** attempted to send the following message to **public chat** near"
                    + " (120, 648):\\n```\\nhi \\\"zork\\\"\\n\\n```\\n**This message was sent instead:**\\n```\\nhi \\\"****\\\"\\n\\n```"
                    + "\\n**Filtering rules triggered:**\\n```\\nbadword: zork\\n```\" } ] }", words.get(1).body());

            List<Post> general = posts.stream().filter(p -> p.path().equals("/general")).toList();
            assertEquals(1, general.size());
            assertTrue(general.get(0).body().startsWith("{\"content\": \"" + STAMP
                    + " [Cabbage 1] [ERROR]: ```java.lang.RuntimeException: This is just a test, please ignore: [fastrsc.server.ops."),
                    general.get(0).body());
        } finally {
            http.stop(0);
        }
    }

    /** Upstream's hourly limit adds 3,600 to milliseconds (DiscordService.java:555); an hour is fastrsc's (design §2, U94). */
    @Test
    void the_monitoring_line_goes_at_most_once_an_hour(@TempDir Path root) throws Exception {
        List<Post> posts = Collections.synchronizedList(new ArrayList<>());
        HttpServer http = webhook(posts);
        try {
            String url = "http://127.0.0.1:" + http.getAddress().getPort();
            DiscordWebhooks sink = new DiscordWebhooks(discord(url, true, false), "W", root, line -> {});
            long[] now = {1_794_700_000_000L};
            sink.wallClock = () -> now[0];
            sink.accept(new OpsEvent.Monitoring(AT, "W", "first"));
            now[0] += 3_601;
            sink.accept(new OpsEvent.Monitoring(AT, "W", "seconds later"));
            now[0] += 3_600_000;
            sink.accept(new OpsEvent.Monitoring(AT, "W", "an hour later"));
            sink.close();
            List<String> bodies = posts.stream().filter(p -> p.path().equals("/monitoring")).map(Post::body).toList();
            assertEquals(2, bodies.size(), bodies.toString());
            assertTrue(bodies.get(0).contains("first") && bodies.get(1).contains("an hour later"), bodies.toString());
        } finally {
            http.stop(0);
        }
    }

    @Test
    void a_kind_the_conf_does_not_want_is_never_queued(@TempDir Path root) {
        DiscordWebhooks sink = new DiscordWebhooks(discord("http://127.0.0.1:9", false, false), "W", root, line -> {});
        try {
            sink.accept(new OpsEvent.StaffCommand(AT, "W", 1, "a", 1, 2, "::x"));
            sink.accept(new OpsEvent.Monitoring(AT, "W", "profile"));
            sink.accept(new OpsEvent.AlertWords(AT, "W", "a", 1, 2, "public chat", "x", List.of("x")));
            sink.accept(new OpsEvent.Failure(AT, "W", new RuntimeException()));
            assertEquals(List.of(0, 0, 0, 0), sink.queued());
        } finally {
            sink.close();
        }
    }

    @Test
    void the_bot_is_refused_where_its_token_is_and_its_channel_logged_unsent(@TempDir Path root) throws Exception {
        List<String> log = new ArrayList<>();
        DiscordWebhooks sink = new DiscordWebhooks(discord("http://127.0.0.1:9", false, true), "W", root, log::add);
        sink.accept(new OpsEvent.CrossChat(AT, "W", "[InGame] a: hi"));
        sink.close();
        assertEquals(List.of("W.tok not found. Cannot start bot.", "gitlab.pat not found. Cannot start gitlab API.",
                "Discord Bot could not send message to CROSS_CHAT_CHANNEL."), log);
        Files.writeString(root.resolve("W.tok"), "token");
        fastrsc.world.config.ConfigException refused = assertThrows(fastrsc.world.config.ConfigException.class,
                () -> new DiscordWebhooks(discord("http://127.0.0.1:9", false, true), "W", root, line -> {}));
        assertEquals("want_discord_bot: true with the token file W.tok is unsupported: this server runs no Discord bot", refused.getMessage());
    }

    /** The auction, abuse report and downtime webhooks post nothing: a conf that wants them is told so as the sink is made. */
    @Test
    void each_wanted_webhook_that_is_not_posted_is_logged_at_boot(@TempDir Path root) {
        List<String> log = new ArrayList<>();
        new DiscordWebhooks(discord("http://127.0.0.1:9", true, false), "W", root, log::add).close();
        assertEquals(List.of(
                "want_discord_auction_updates is unsupported: auction sales and cancellations are not posted to Discord",
                "want_discord_report_abuse_updates is unsupported: abuse reports are not posted to Discord; they are kept in abuse_reports",
                "want_discord_downtime_reports is unsupported: this server has no offline monitor to report a downtime"), log);
        log.clear();
        new DiscordWebhooks(discord("http://127.0.0.1:9", false, false), "W", root, log::add).close();
        assertEquals(List.of(), log);
    }

    @Test
    void json_quoting_is_log4js() {
        assertEquals("say \\\"hi\\\" C:\\\\rsc", DiscordWebhooks.quote("say \"hi\" C:\\rsc"));
        assertEquals("a\\nb\\tc\\rd\\be\\ff", DiscordWebhooks.quote("a\nb\tc\rd\be\ff"));
        assertEquals("\\u0000\\u001F\\u0007", DiscordWebhooks.quote("\u0000\u001f\u0007"));
        assertEquals("@red@::tp 120 648 / é ✓", DiscordWebhooks.quote("@red@::tp 120 648 / é ✓"));
    }
}
