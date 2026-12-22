package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTimeoutPreemptively;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

/**
 * The feed as the map reads it in the world's JVM: its settings, a reader's hello and full snapshot, its watch, the
 * close, and a reader that stops reading, which the game thread never waits for. Needs {@code -Dfastrsc.dataRoot}.
 */
class WorldFeedReaderTest {

    @Test
    void itsSettingsTakeOnOffAndRefuseAListener() {
        FeedSettings off = FeedSettings.read(ConfSettings.empty());
        assertFalse(off.on(), "off by default");
        assertEquals(1, off.interval(), "every tick unless set");
        assertEquals(0, off.watch());
        assertFalse(FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed", "off"))).on());
        assertTrue(FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed", "on"))).on());
        assertEquals(2, FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed_interval", "2"))).interval());
        assertEquals(64, FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed_watch", "64"))).watch());
        assertThrows(ConfigException.class, () -> FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed", "44001"))),
                "the feed listens on no port");
        assertThrows(ConfigException.class, () -> FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed", "127.0.0.1:44001"))));
        assertThrows(ConfigException.class, () -> FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed_token_file", "/x"))),
                "and takes no token");
        assertThrows(ConfigException.class, () -> FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed_interval", "0"))));
        assertThrows(ConfigException.class, () -> FeedSettings.read(ConfSettings.empty().override(Map.of("world_feed_watch", "65"))));
    }

    @Test
    void aJsonReaderIsSentTheHelloThenAFullSnapshot() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<Player> players = List.of(TestWorld.player(world, "Alpha", 0, 120, 648));
        try (WorldFeed feed = WorldFeed.start(new WorldFeed.Identity(7, "radium", "7", 1), WorldFeed.DEFAULT_TICK_MS, line -> {})) {
            FeedRecorder recorder = feed.recorder(world);
            WorldFeed.Reader r = feed.subscribeJson();
            Map<String, Object> hello = FeedJson.frame(next(r));
            assertEquals("hello", hello.get("e"));
            @SuppressWarnings("unchecked")
            Map<String, Object> d = (Map<String, Object>) hello.get("d");
            assertEquals(7L, d.get("world"));
            assertEquals("radium", d.get("realm"));
            assertEquals(WorldFeed.COLUMNS, d.get("columns"));
            assertEquals(640L, d.get("tickMs"));
            assertEquals(List.of("flags", "group|amount", "noted", "worn"), WorldFeed.COLUMNS.subList(18, 22), "worn the 22nd column, after noted");
            sample(world, recorder, players, 0);
            FeedJson.Model m = new FeedJson.Model();
            m.apply(FeedJson.frame(next(r)));
            assertEquals(1, m.fulls);
            assertEquals("Alpha", m.rows("players").get(0L).get(WorldFeed.NAME));
            players.getFirst().x = 121;
            sample(world, recorder, players, 1);
            m.apply(FeedJson.frame(next(r)));
            assertEquals(121L, m.rows("players").get(0L).get(WorldFeed.X));
            feed.unsubscribe(r);
        }
    }

    @Test
    void aBinaryReaderIsSentTheHelloThenAFullSnapshotEachFrameAfterItsLength() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<Player> players = List.of(TestWorld.player(world, "Alpha", 0, 120, 648));
        try (WorldFeed feed = WorldFeed.start(new WorldFeed.Identity(7, "radium", "7", 1), WorldFeed.DEFAULT_TICK_MS, line -> {})) {
            FeedRecorder recorder = feed.recorder(world);
            WorldFeed.Reader r = feed.subscribe();
            FeedBinary m = new FeedBinary();
            byte[] hello = next(r);
            assertEquals(List.of(1, FeedWire.FORMAT), List.of((int) hello[1], (int) hello[2]),
                    "after its length, the hello's kind and then the format");
            m.apply(hello);
            assertEquals(List.of((long) FeedWire.FORMAT, 7L, "radium", "7", 1L, 640L), List.of(m.hello),
                    "the hello: the format, the world, its realm, name and interval, and the tick's ms");
            sample(world, recorder, players, 0);
            m.apply(next(r));
            assertEquals(1, m.fulls);
            assertEquals("Alpha", m.classes.get("players").get(0L).get(WorldFeed.NAME));
            players.getFirst().x = 121;
            players.getFirst().sprite = 2;
            sample(world, recorder, players, 1);
            byte[] step = next(r);
            m.apply(step);
            assertEquals(121L, m.classes.get("players").get(0L).get(WorldFeed.X));
            assertEquals(31, step.length, "a step: the length, a head of three bytes, the players' four counts with"
                    + " the step's rank and its direction in a byte, the NPCs' and ground's counts, no chat, no bubble, no"
                    + " projectile, no tick timed, no memory read, and the scenery's counts");
            feed.unsubscribe(r);
        }
    }

    /** A reader's watch sets the players whose details it is sent, at once and as frames of their own; and a close ends it. */
    @Test
    void aReaderWatchesPlayersAndTheirDetailsComeAsFramesOfTheirOwn() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        Player alpha = TestWorld.player(world, "Alpha", 0, 120, 648);
        alpha.inventory.add(new fastrsc.server.model.player.Item(10, 25, false, false));
        List<Player> players = List.of(alpha);
        WorldFeed feed = WorldFeed.start(new WorldFeed.Identity(7, "radium", "7", 1), WorldFeed.DEFAULT_TICK_MS, line -> {});
        try (feed) {
            FeedRecorder recorder = feed.recorder(world);
            WorldFeed.Reader r = feed.subscribe();
            assertThrows(IllegalArgumentException.class, () -> feed.watch(r, new int[] {2048}));
            assertThrows(IllegalArgumentException.class, () -> feed.watch(r, new int[] {-1}));
            assertThrows(IllegalArgumentException.class,
                    () -> feed.watch(r, java.util.stream.IntStream.rangeClosed(0, WorldFeed.WATCH_MAX).toArray()));
            feed.watch(r, java.util.stream.IntStream.range(0, WorldFeed.WATCH_MAX).toArray());
            feed.watch(r, new int[0]);
            FeedBinary m = new FeedBinary();
            m.apply(next(r));
            sample(world, recorder, players, 0);
            m.apply(next(r));
            assertEquals(1, m.fulls);
            feed.watch(r, new int[] {0});
            byte[] details = next(r);
            assertEquals(FeedWire.DETAILS, (int) details[1], "a details frame at once, no tick waited for");
            m.apply(details);
            assertEquals(List.of(Map.of("tick", 0L, "players", List.of(Map.of("key", 0L, "name", "Alpha", "inv",
                    List.of(List.of(10L, 25L, 0L)), "bank", List.of())))), m.details);
            assertFalse(r.closed());
            feed.close();
            assertNull(r.poll(5, TimeUnit.SECONDS), "nothing after the close");
            assertTrue(r.closed(), "the reader knows the feed closed");
        }
    }

    /**
     * A reader that stops reading: its queue fills, and the feed drops its frames and sends it a full snapshot instead,
     * while no tick's sample waits for it.
     */
    @Test
    void aReaderThatStopsReadingNeverHoldsUpTheGameThread() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        List<Player> players = new ArrayList<>();
        for (int i = 0; i < 1_000; i++) {
            players.add(TestWorld.player(world, "c" + i, i, 100 + i % 100, 550 + i / 100));
        }
        try (WorldFeed feed = WorldFeed.start(new WorldFeed.Identity(7, "radium", "7", 1), WorldFeed.DEFAULT_TICK_MS, line -> {})) {
            FeedRecorder recorder = feed.recorder(world);
            feed.subscribe();
            // The reader never reads: a sample that waited for it would never return.
            long ticks = assertTimeoutPreemptively(java.time.Duration.ofSeconds(120), () -> {
                long t = 0;
                for (; t < 3_000 && feed.resyncs() == 0; t++) {
                    for (Player p : players) {
                        p.x = 100 + (int) ((p.index + t) % 100);
                        p.sprite = (int) (t % 8);
                        p.level[3] = (int) (t % 10);
                    }
                    sample(world, recorder, players, t);
                    Thread.sleep(2);
                }
                return t;
            });
            assertTrue(feed.resyncs() > 0, "the stalled reader was sent a full snapshot after " + ticks + " ticks");
        }
    }

    /** The reader's next frame, waited for up to 15 s. */
    private static byte[] next(WorldFeed.Reader r) throws InterruptedException {
        byte[] f = r.poll(15, TimeUnit.SECONDS);
        assertTrue(f != null, "a frame within 15 s");
        return f;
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
}
