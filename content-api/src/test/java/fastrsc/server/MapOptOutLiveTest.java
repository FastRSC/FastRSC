package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * {@code ::mapoptout} and {@code ::mapoptin}, commands of fastrsc's own, a deliberate deviation (design §2, D-map-opt-out):
 * the account's {@code map_hidden} set and cleared, written to the account and read back at the next login, and the world
 * feed's row of the player flagged opted out while it is set, as it is for upstream's hide status. On a live Uranium
 * world with its feed on, over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class MapOptOutLiveTest {

    private static final int USER = 10;
    private static final String TOKEN = "map-opt-out-live-test-token-0123456789";
    private static final String HIDDEN = "You are now hidden from the world map.";
    private static final String SHOWN = "You are now shown on the world map.";
    /** The feed's flags column and its opted-out bit ({@code WorldFeed}). */
    private static final int FLAGS = 18;
    private static final int OPTED_OUT = 2;

    @Test
    void theOptOutIsTheAccountsAndTheFeedFlagsItsPlayer(@TempDir Path dir) throws Exception {
        Path token = Files.writeString(dir.resolve("token"), TOKEN + "\n");
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("world_feed", "127.0.0.1:0", "world_feed_token_file",
                token.toString()), new ContentLiveWorld.Character("hider", USER, 120, 648), new ContentLiveWorld.Character("seen", USER, 121, 648))) {
            try (ContentLiveWorld.Client hider = live.logIn("hider"); ContentLiveWorld.Client seen = live.logIn("seen")) {
                live.ticks(2);
                assertEquals(0, flags(live, "hider") & OPTED_OUT, "shown by default");
                hider.command("mapoptout");
                ContentLiveWorld.waitFor(() -> hider.text().contains(HIDDEN), "the line");
                assertEquals(Boolean.TRUE, live.of("hider", p -> p.cache.get("map_hidden")));
                ContentLiveWorld.waitFor(() -> stored(live, "hider") == 1, "the account's key written");
                assertEquals(OPTED_OUT, flags(live, "hider") & OPTED_OUT, "the feed flags the player");
                assertEquals(0, flags(live, "seen") & OPTED_OUT, "and no one else");
                live.of("seen", p -> p.cache.put("setting_hide_online", 1));
                assertEquals(OPTED_OUT, flags(live, "seen") & OPTED_OUT, "upstream's hide status counts as opted out");
                assertEquals(0, stored(live, "seen"), "the hide status is no account key");
                logOut(live, hider, "hider");
            }
            try (ContentLiveWorld.Client again = live.logIn("hider")) {
                live.ticks(2);
                assertEquals(Boolean.TRUE, live.of("hider", p -> p.cache.get("map_hidden")), "read back from the account at the login");
                assertEquals(OPTED_OUT, flags(live, "hider") & OPTED_OUT);
                again.command("mapoptin");
                ContentLiveWorld.waitFor(() -> again.text().contains(SHOWN), "the line");
                assertNull(live.of("hider", p -> p.cache.get("map_hidden")));
                ContentLiveWorld.waitFor(() -> stored(live, "hider") == 0, "the account's key cleared");
                assertEquals(0, flags(live, "hider") & OPTED_OUT, "shown again");
            }
            String log = live.log();
            assertFalse(log.contains("plugin threw") || log.contains("exception in server tick") || log.contains("world feed: a sample"), log);
        }
    }

    /** A logout is refused for the first seconds after a login (Player.java:818): asked until it is taken. */
    private static void logOut(ContentLiveWorld live, ContentLiveWorld.Client c, String name) throws Exception {
        for (int i = 0; i < 40 && live.of(name, p -> p) != null; i++) {
            c.send(102);
            live.ticks(3);
        }
        assertNull(live.of(name, p -> p), "logged out");
        live.ticks(3);
    }

    /** How many {@code map_hidden} keys the account's row holds. */
    private static long stored(ContentLiveWorld live, String name) throws Exception {
        Database db = new Database(live.database());
        return db.one("SELECT count(*) FROM accounts a JOIN users w ON w.id = a.user_id CROSS JOIN LATERAL unnest(w.cache_key) AS u(k)"
                + " JOIN cache_keys n ON n.id = u.k"
                + " WHERE n.name = 'map_hidden' AND lower(a.username) = '" + name + "'");
    }

    /** The world's database, read as a test reads it. */
    private record Database(fastrsc.backbone.Database.Config config) {
        long one(String sql) throws java.sql.SQLException {
            try (java.sql.Connection c = java.sql.DriverManager.getConnection(config.url(), config.user(), config.password());
                    java.sql.Statement s = c.createStatement(); java.sql.ResultSet rs = s.executeQuery(sql)) {
                rs.next();
                return rs.getLong(1);
            }
        }
    }

    /**
     * The flags column of the player's row in the full snapshot a new reader of the feed is sent first, 0 where it is
     * empty. The snapshot is the next sample's, so it holds what the tick before it changed.
     */
    private static int flags(ContentLiveWorld live, String name) throws Exception {
        live.ticks(1);
        HttpURLConnection c = (HttpURLConnection) URI.create("http://127.0.0.1:" + live.worldFeedPort() + "/v1/feed?format=ndjson").toURL().openConnection();
        c.setRequestProperty("Authorization", "Bearer " + TOKEN);
        c.setReadTimeout(15_000);
        try (BufferedReader in = new BufferedReader(new InputStreamReader(c.getInputStream(), StandardCharsets.UTF_8))) {
            assertTrue(in.readLine().startsWith("{\"e\":\"hello\""));
            String full = in.readLine();
            assertTrue(full.contains("\"full\":true"), full);
            Matcher m = Pattern.compile("\\[\\d+,0,-?\\d+,-?\\d+,\"" + name + "\"[^\\[\\]]*\\]").matcher(full);
            assertTrue(m.find(), name + " in " + full);
            List<String> cols = columns(m.group());
            return cols.size() > FLAGS && !cols.get(FLAGS).equals("null") ? Integer.parseInt(cols.get(FLAGS)) : 0;
        } finally {
            c.disconnect();
        }
    }

    /** A row's columns as written, a string's quotes kept. */
    private static List<String> columns(String row) {
        List<String> out = new ArrayList<>();
        StringBuilder col = new StringBuilder();
        boolean quoted = false;
        for (int i = 1; i < row.length() - 1; i++) {
            char ch = row.charAt(i);
            if (ch == '"') {
                quoted = !quoted;
            }
            if (ch == ',' && !quoted) {
                out.add(col.toString());
                col.setLength(0);
            } else {
                col.append(ch);
            }
        }
        out.add(col.toString());
        return out;
    }
}
