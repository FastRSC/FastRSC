package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.io.BufferedReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.Socket;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The feed as the map service reaches it: its settings, its token, its frames over HTTP, and a reader that stops reading,
 * which the game thread never waits for. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class WorldFeedServedTest {

    private static final String TOKEN = "0123456789abcdef0123456789abcdef-feed";

    @Test
    void itsSettingsAreOffUnlessAskedAndATokenIsRequired(@TempDir Path dir) throws Exception {
        assertTrue(FeedSettings.read(ConfSettings.empty()).isEmpty(), "off by default");
        assertTrue(FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed", "off"))).isEmpty());
        assertThrows(ConfigException.class, () -> FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed", "44001"))),
                "no feed without a token");
        Path token = Files.writeString(dir.resolve("token"), TOKEN + "\n");
        FeedSettings s = FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed", "44001", "world_feed_token_file",
                token.toString()))).orElseThrow();
        assertEquals("127.0.0.1", s.listen().getHostString(), "a port alone is on the loopback address");
        assertEquals(44001, s.listen().getPort());
        assertEquals(1, s.interval(), "every tick unless set");
        assertEquals(2, FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed", "0.0.0.0:44001", "world_feed_token_file",
                token.toString(), "world_feed_interval", "2"))).orElseThrow().interval());
        assertThrows(ConfigException.class, () -> FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed_interval", "0"))));
        Path shortToken = Files.writeString(dir.resolve("short"), "too short\n");
        assertThrows(java.io.IOException.class, () -> new FeedSettings(s.listen(), shortToken, 1).token());
    }

    @Test
    void itIsServedBehindItsTokenAHelloAndAFullSnapshotFirst(@TempDir Path dir) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<Player> players = List.of(TestWorld.player(world, "Alpha", 0, 120, 648));
        try (WorldFeed feed = WorldFeed.open(settings(dir), new WorldFeed.Identity(7, "authentic", "7", 1), WorldFeed.DEFAULT_TICK_MS, line -> {})) {
            FeedRecorder recorder = feed.recorder(world);
            String url = "http://127.0.0.1:" + feed.port() + "/v1/feed?format=ndjson";
            assertEquals(401, status(url, null));
            assertEquals(401, status(url, "Bearer not-the-token-not-the-token-not-the-token"));
            HttpURLConnection c = (HttpURLConnection) URI.create(url).toURL().openConnection();
            c.setRequestProperty("Authorization", "Bearer " + TOKEN);
            c.setReadTimeout(15_000);
            assertEquals(200, c.getResponseCode());
            assertTrue(c.getContentType().startsWith("application/x-ndjson"), c.getContentType());
            try (BufferedReader in = new BufferedReader(new InputStreamReader(c.getInputStream(), StandardCharsets.UTF_8))) {
                Map<String, Object> hello = FeedJson.frame(in.readLine().getBytes(StandardCharsets.UTF_8));
                assertEquals("hello", hello.get("e"));
                @SuppressWarnings("unchecked")
                Map<String, Object> d = (Map<String, Object>) hello.get("d");
                assertEquals(7L, d.get("world"));
                assertEquals("authentic", d.get("realm"));
                assertEquals(WorldFeed.COLUMNS, d.get("columns"));
                assertEquals(640L, d.get("tickMs"));
                assertEquals(List.of("flags", "group|amount", "noted", "worn"), WorldFeed.COLUMNS.subList(18, 22), "worn the 22nd column, after noted");
                waitFor(() -> feed.readers() == 1);
                sample(world, recorder, players, 0);
                Map<String, Object> full = FeedJson.frame(in.readLine().getBytes(StandardCharsets.UTF_8));
                FeedJson.Model m = new FeedJson.Model();
                m.apply(full);
                assertEquals(1, m.fulls);
                assertEquals("Alpha", m.rows("players").get(0L).get(WorldFeed.NAME));
                players.getFirst().x = 121;
                sample(world, recorder, players, 1);
                m.apply(FeedJson.frame(in.readLine().getBytes(StandardCharsets.UTF_8)));
                assertEquals(121L, m.rows("players").get(0L).get(WorldFeed.X));
            }
        }
    }

    @Test
    void itsBinaryFramesAreServedUnlessTheJsonIsAskedFor(@TempDir Path dir) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<Player> players = List.of(TestWorld.player(world, "Alpha", 0, 120, 648));
        try (WorldFeed feed = WorldFeed.open(settings(dir), new WorldFeed.Identity(7, "authentic", "7", 1), WorldFeed.DEFAULT_TICK_MS, line -> {})) {
            FeedRecorder recorder = feed.recorder(world);
            String url = "http://127.0.0.1:" + feed.port() + "/v1/feed";
            assertEquals(401, status(url, null));
            HttpURLConnection c = (HttpURLConnection) URI.create(url).toURL().openConnection();
            c.setRequestProperty("Authorization", "Bearer " + TOKEN);
            c.setReadTimeout(15_000);
            assertEquals(200, c.getResponseCode());
            assertEquals(WorldFeed.BINARY, c.getContentType());
            try (InputStream in = c.getInputStream()) {
                FeedBinary m = new FeedBinary();
                byte[] hello = frame(in);
                assertEquals(List.of(1, 5), List.of((int) hello[1], (int) hello[2]),
                        "after its length, the hello's kind and then the format, 5 for a reader that does not ask for 6: the bytes every format starts with");
                m.apply(hello);
                assertEquals(List.of((long) FeedWire.FORMAT_UNASKED, 7L, "authentic", "7", 1L, 640L), List.of(m.hello),
                        "the hello: the format, the world, its realm, name and interval, and the tick's ms");
                waitFor(() -> feed.readers() == 1);
                sample(world, recorder, players, 0);
                m.apply(frame(in));
                assertEquals(1, m.fulls);
                assertEquals("Alpha", m.classes.get("players").get(0L).get(WorldFeed.NAME));
                players.getFirst().x = 121;
                players.getFirst().sprite = 2;
                sample(world, recorder, players, 1);
                byte[] step = frame(in);
                m.apply(step);
                assertEquals(121L, m.classes.get("players").get(0L).get(WorldFeed.X));
                assertEquals(22, step.length, "a step: the length, a head of three bytes, the players' four counts with"
                        + " the step's rank and its direction in a byte, the other classes' counts, no chat, no bubble, no tick"
                        + " timed and no memory read");
            }
        }
    }

    /**
     * A reader that says it reads format 6 or 7 ({@code ?wire=6}) is sent it, its hello saying so, and one that asks for
     * a later one the latest; a wire not a number is refused.
     */
    @Test
    void aReaderOfFormat6AsksForIt(@TempDir Path dir) throws Exception {
        try (WorldFeed feed = WorldFeed.open(settings(dir), new WorldFeed.Identity(7, "authentic", "7", 1), WorldFeed.DEFAULT_TICK_MS, line -> {})) {
            String url = "http://127.0.0.1:" + feed.port() + "/v1/feed";
            assertEquals(400, status(url + "?wire=six", "Bearer " + TOKEN));
            for (String wire : List.of("6", "7", "8")) {
                HttpURLConnection c = (HttpURLConnection) URI.create(url + "?wire=" + wire).toURL().openConnection();
                c.setRequestProperty("Authorization", "Bearer " + TOKEN);
                c.setReadTimeout(15_000);
                assertEquals(200, c.getResponseCode());
                try (InputStream in = c.getInputStream()) {
                    byte[] hello = frame(in);
                    assertEquals(List.of(1, Math.min(Integer.parseInt(wire), FeedWire.FORMAT)), List.of((int) hello[1], (int) hello[2]), "wire=" + wire);
                }
                c.disconnect();
            }
        }
    }

    /**
     * A stream names its reader in its {@code Feed-Reader} header; {@code PUT /v1/feed/watch} naming it sets the players
     * it watches, behind the token, and their details come down the same stream as frames of their own.
     */
    @Test
    void aReaderWatchesPlayersByItsHeaderAndTheirDetailsComeDownItsStream(@TempDir Path dir) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        Player alpha = TestWorld.player(world, "Alpha", 0, 120, 648);
        alpha.inventory.add(new fastrsc.server.model.player.Item(10, 25, false, false));
        List<Player> players = List.of(alpha);
        try (WorldFeed feed = WorldFeed.open(settings(dir), new WorldFeed.Identity(7, "authentic", "7", 1), WorldFeed.DEFAULT_TICK_MS, line -> {})) {
            FeedRecorder recorder = feed.recorder(world);
            String base = "http://127.0.0.1:" + feed.port();
            HttpURLConnection c = (HttpURLConnection) URI.create(base + "/v1/feed").toURL().openConnection();
            c.setRequestProperty("Authorization", "Bearer " + TOKEN);
            c.setReadTimeout(15_000);
            assertEquals(200, c.getResponseCode());
            String reader = c.getHeaderField(WorldFeed.READER_HEADER);
            assertTrue(reader != null && reader.matches("[0-9a-f]{32}"), "the reader's id: " + reader);
            String watch = base + "/v1/feed/watch";
            String body = "{\"reader\": \"" + reader + "\", \"players\": [0]}";
            assertEquals(401, send(watch, "PUT", null, body));
            assertEquals(401, send(watch, "PUT", "Bearer not-the-token-not-the-token-not-the-token", body));
            assertEquals(405, send(watch, "POST", "Bearer " + TOKEN, body));
            assertEquals(404, send(watch, "PUT", "Bearer " + TOKEN, "{\"reader\": \"" + "0".repeat(32) + "\", \"players\": [0]}"));
            assertEquals(400, send(watch, "PUT", "Bearer " + TOKEN, "{\"reader\": \"" + reader + "\"}"));
            assertEquals(400, send(watch, "PUT", "Bearer " + TOKEN, "{\"reader\": \"" + reader + "\", \"players\": [2048]}"));
            assertEquals(400, send(watch, "PUT", "Bearer " + TOKEN, "players: 0"));
            StringBuilder many = new StringBuilder();
            for (int i = 0; i <= WorldFeed.WATCH_MAX; i++) {
                many.append(i > 0 ? "," : "").append(i);
            }
            assertEquals(413, send(watch, "PUT", "Bearer " + TOKEN, "{\"reader\": \"" + reader + "\", \"players\": [" + many + "]}"));
            assertEquals(413, send(watch, "PUT", "Bearer " + TOKEN, " ".repeat(WorldFeed.WATCH_BODY_MAX + 1)));
            try (InputStream in = c.getInputStream()) {
                FeedBinary m = new FeedBinary();
                m.apply(frame(in));
                waitFor(() -> feed.readers() == 1);
                sample(world, recorder, players, 0);
                m.apply(frame(in));
                assertEquals(1, m.fulls);
                assertEquals(204, send(watch, "PUT", "Bearer " + TOKEN, body));
                byte[] details = frame(in);
                assertEquals(FeedWire.DETAILS, (int) details[1], "a details frame at once, no tick waited for");
                m.apply(details);
                assertEquals(List.of(Map.of("tick", 0L, "players", List.of(Map.of("key", 0L, "name", "Alpha", "inv",
                        List.of(List.of(10L, 25L, 0L)), "bank", List.of())))), m.details);
                assertEquals(204, send(watch, "PUT", "Bearer " + TOKEN, "{\"players\": [], \"reader\": \"" + reader + "\"}"));
            }
        }
    }

    private static int send(String url, String method, String auth, String body) throws Exception {
        HttpURLConnection c = (HttpURLConnection) URI.create(url).toURL().openConnection();
        c.setRequestMethod(method);
        if (auth != null) {
            c.setRequestProperty("Authorization", auth);
        }
        c.setDoOutput(true);
        try (OutputStream out = c.getOutputStream()) {
            out.write(body.getBytes(StandardCharsets.UTF_8));
        }
        int code = c.getResponseCode();
        c.disconnect();
        return code;
    }

    /** One binary frame read off the stream, after its length as the feed sends it. */
    private static byte[] frame(InputStream in) throws Exception {
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        int len = 0;
        int shift = 0;
        int b;
        do {
            b = in.read();
            assertTrue(b >= 0, "the stream ended");
            out.write(b);
            len |= (b & 0x7F) << shift;
            shift += 7;
        } while ((b & 0x80) != 0);
        out.write(in.readNBytes(len));
        return out.toByteArray();
    }

    /**
     * A reader that connects and then reads nothing: its socket fills, its handler waits on it, and its queue fills
     * behind; the feed drops its frames and sends it a full snapshot instead, while every tick's sample takes no longer
     * than the ones before the reader stalled.
     */
    @Test
    void aReaderThatStopsReadingNeverHoldsUpTheGameThread(@TempDir Path dir) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<Player> players = new ArrayList<>();
        for (int i = 0; i < 1_000; i++) {
            players.add(TestWorld.player(world, "c" + i, i, 100 + i % 100, 550 + i / 100));
        }
        try (WorldFeed feed = WorldFeed.open(settings(dir), new WorldFeed.Identity(7, "authentic", "7", 1), WorldFeed.DEFAULT_TICK_MS, line -> {});
                Socket s = new Socket("127.0.0.1", feed.port())) {
            FeedRecorder recorder = feed.recorder(world);
            s.setReceiveBufferSize(4096);
            OutputStream out = s.getOutputStream();
            out.write(("GET /v1/feed HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer " + TOKEN + "\r\n\r\n").getBytes(StandardCharsets.UTF_8));
            out.flush();
            waitFor(() -> feed.readers() == 1);
            long slowest = 0;
            long t = 0;
            for (; t < 3_000 && feed.resyncs() == 0; t++) {
                for (Player p : players) {
                    p.x = 100 + (int) ((p.index + t) % 100);
                    p.sprite = (int) (t % 8);
                    p.level[3] = (int) (t % 10);
                }
                long t0 = System.nanoTime();
                sample(world, recorder, players, t);
                slowest = Math.max(slowest, System.nanoTime() - t0);
                Thread.sleep(2);
            }
            assertTrue(feed.resyncs() > 0, "the stalled reader was sent a full snapshot after " + t + " ticks");
            assertTrue(slowest < 500_000_000L, "no sample waited for the reader: the slowest took " + slowest / 1e6 + " ms");
        }
    }

    private static void sample(GameWorld world, FeedRecorder recorder, List<Player> players, long tick) throws Exception {
        long before = recorder.dropped();
        if (recorder.begin(tick)) {
            for (Player p : players) {
                recorder.player(p);
                p.appearanceChanged = false;
                p.damageUpdate = Mob.NO_DAMAGE;
            }
            for (int i = 0; i < world.npcCount; i++) {
                Npc n = world.npcs[i];
                recorder.npc(i, n);
            }
            recorder.end();
        }
        assertTrue(recorder.dropped() >= before);
    }

    private static FeedSettings settings(Path dir) throws Exception {
        Path token = Files.writeString(dir.resolve("token"), TOKEN + "\n");
        return FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed", "127.0.0.1:0", "world_feed_token_file",
                token.toString()))).orElseThrow();
    }

    private static int status(String url, String auth) throws Exception {
        HttpURLConnection c = (HttpURLConnection) URI.create(url).toURL().openConnection();
        if (auth != null) {
            c.setRequestProperty("Authorization", auth);
        }
        int code = c.getResponseCode();
        c.disconnect();
        return code;
    }

    private interface Check {
        boolean holds() throws Exception;
    }

    private static void waitFor(Check check) throws Exception {
        long until = System.nanoTime() + 10_000_000_000L;
        while (!check.holds()) {
            assertTrue(System.nanoTime() < until, "timed out");
            Thread.sleep(10);
        }
    }
}
