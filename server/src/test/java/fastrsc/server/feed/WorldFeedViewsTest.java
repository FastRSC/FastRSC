package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.view.ViewUpdater;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The views a reader follows: each one the server's own local lists of the viewed player's client, as the view updater
 * left them, sent after the tick frame of each sample that moved them, whole to a reader that has just begun to follow
 * the player, a record without lists once the player leaves, and nothing for a player no reader follows. On a world of
 * the data root's Uranium conf, each tick's view update and cleanup played as {@code WorldFeedDetailsTest} plays them.
 */
class WorldFeedViewsTest {

    private static final int COINS = 10;

    private GameWorld world;
    private WorldFeed feed;
    private FeedRecorder recorder;
    private ViewUpdater updater;
    private final List<Player> players = new ArrayList<>();
    private final List<String> log = new ArrayList<>();
    private long tick;

    @BeforeEach
    void boot() throws Exception {
        world = TestWorld.of("uranium.conf");
        world.populate();
        feed = new WorldFeed(new WorldFeed.Identity(1, "radium", "1", 1), log::add);
        recorder = feed.recorder(world);
        updater = new ViewUpdater(world);
    }

    private void tick() {
        updater.startUpdates();
        for (Player p : players) {
            updater.sendUpdatePackets(p);
            p.out.take();
        }
        boolean sampled = recorder.begin(tick);
        for (Player p : players) {
            if (sampled) {
                recorder.player(p);
            } else {
                recorder.skipped(p);
            }
            p.hasMoved = false;
            p.spriteChanged = false;
            p.appearanceChanged = false;
            p.chat = null;
            p.damageUpdate = Mob.NO_DAMAGE;
            p.actionBubble = -1;
        }
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (sampled) {
                recorder.npc(i, n);
            }
        }
        if (sampled) {
            recorder.end();
        }
        tick++;
        world.advanceTick();
        assertTrue(feed.step(), "a sample handed over");
    }

    private Player join(String name, int index, int x, int y) {
        Player p = TestWorld.player(world, name, index, x, y);
        p.resetWornItems();
        p.profile = ClientProfile.of(10010, new ClientProfile.LoginLimits(1289, 793, 1188, 213, 228, 40, false), false);
        players.add(p);
        return p;
    }

    private static List<Map<String, Object>> frames(WorldFeed.Reader r) {
        List<Map<String, Object>> out = new ArrayList<>();
        for (byte[] f; (f = r.frames.poll()) != null; ) {
            out.add(FeedJson.frame(f));
        }
        return out;
    }

    /** The records of every views frame among {@code frames}, in order; and every event among them, in order. */
    @SuppressWarnings("unchecked")
    private static List<Map<String, Object>> views(List<Map<String, Object>> frames, List<String> events) {
        List<Map<String, Object>> out = new ArrayList<>();
        for (Map<String, Object> f : frames) {
            events.add((String) f.get("e"));
            if ("views".equals(f.get("e"))) {
                out.addAll((List<Map<String, Object>>) ((Map<String, Object>) f.get("d")).get("players"));
            }
        }
        return out;
    }

    private static List<Map<String, Object>> views(List<Map<String, Object>> frames) {
        return views(frames, new ArrayList<>());
    }

    private static List<Long> longs(int[] values) {
        List<Long> out = new ArrayList<>();
        for (int v : values) {
            out.add((long) v);
        }
        return out;
    }

    /** The feed's key of the ground item at {@code x}, {@code y}, as {@code model} holds the rows. */
    private static long groundAt(FeedJson.Model model, int x, int y) {
        for (Map.Entry<Long, List<Object>> e : model.rows("ground").entrySet()) {
            if (e.getValue().get(WorldFeed.X).equals((long) x) && e.getValue().get(WorldFeed.Z).equals((long) y)) {
                return e.getKey();
            }
        }
        throw new AssertionError("no ground item at " + x + ", " + y);
    }

    @Test
    void aFollowedPlayersViewIsItsClientsLocalLists() {
        Player a = join("Alpha", 0, 130, 650);
        Player near = join("Near", 1, 133, 650);
        join("Far", 2, 300, 650);
        GroundItem close = world.placeItem(COINS, 5, false, null, 131, 651);
        GroundItem away = world.placeItem(COINS, 6, false, null, 300, 651);
        WorldFeed.Reader r = feed.subscribe(1_000);
        WorldFeed.Reader rb = feed.subscribe(1_000, true);
        FeedJson.Model model = new FeedJson.Model();
        tick();
        frames(r).forEach(model::apply);
        rb.frames.clear();
        feed.watch(r, new int[0], new int[] {0});
        feed.watch(rb, new int[0], new int[] {0});

        tick();
        List<Map<String, Object>> frames = frames(r);
        frames.forEach(model::apply);
        List<String> events = new ArrayList<>();
        List<Map<String, Object>> sent = views(frames, events);
        assertEquals(List.of("tick", "views"), events, "the views follow the tick frame");
        assertEquals(1, sent.size());
        Map<String, Object> v = sent.getFirst();
        assertEquals(0L, v.get("key"));
        assertEquals(List.of(1L), v.get("players"), "the player near, not the one far off");
        assertEquals(longs(a.view.npcIndexes()), v.get("npcs"), "the NPCs its client was told of");
        long closeKey = groundAt(model, close.x, close.y);
        long awayKey = groundAt(model, away.x, away.y);
        assertTrue(((List<?>) v.get("ground")).contains(closeKey), "the item near");
        assertTrue(!((List<?>) v.get("ground")).contains(awayKey), "not the one far off");
        int cells = a.profile.sceneryGridRange() < 0 ? world.config.client().viewDistance() : a.profile.sceneryGridRange();
        assertEquals((long) cells, v.get("cells"));
        FeedBinary binary = new FeedBinary();
        for (byte[] f; (f = rb.frames.poll()) != null; ) {
            binary.apply(f);
        }
        assertEquals(List.of(Map.of("tick", model.tick, "players", sent)), binary.views, "the binary frame says the same");

        tick();
        assertEquals(List.of(), views(frames(r)), "a view that did not move is not sent again");

        near.x = 200;
        world.regions.moved(near);
        tick();
        List<Map<String, Object>> moved = views(frames(r));
        assertEquals(1, moved.size());
        assertEquals(List.of(), moved.getFirst().get("players"), "the player gone out of view");

        players.remove(a);
        tick();
        assertEquals(List.of(Map.of("key", 0L, "gone", true)), views(frames(r)), "the player left the world");
        assertTrue(log.stream().noneMatch(l -> l.contains("failed")), "no sample failed: " + log);
    }

    @Test
    void aReaderThatBeginsToFollowIsSentTheViewWholeAndNothingOnceItStops() {
        join("Alpha", 0, 130, 650);
        join("Near", 1, 133, 650);
        WorldFeed.Reader first = feed.subscribe(1_000);
        feed.watch(first, new int[0], new int[] {0});
        tick();
        assertEquals(1, views(frames(first)).size(), "its first sample sends the view whole");
        tick();
        assertEquals(List.of(), views(frames(first)));

        WorldFeed.Reader second = feed.subscribe(1_000);
        tick();
        frames(second);
        feed.watch(second, new int[0], new int[] {0});
        tick();
        List<Map<String, Object>> late = views(frames(second));
        assertEquals(1, late.size(), "a reader that begins to follow a view another follows is sent it whole");
        assertEquals(List.of(1L), late.getFirst().get("players"));
        assertEquals(List.of(), views(frames(first)), "the first is sent nothing it has");

        feed.watch(first, new int[0], new int[0]);
        feed.watch(second, new int[0], new int[0]);
        tick();
        assertArrayEquals(new int[0], feed.viewed(), "no view followed, none copied");
        players.get(1).x = 200;
        world.regions.moved(players.get(1));
        tick();
        assertEquals(List.of(), views(frames(first)));
        assertEquals(List.of(), views(frames(second)));
    }

    @Test
    void aWatchNamesTheViewsItFollows() {
        FeedWatch w = FeedWatch.parse("{\"reader\":\"r\",\"players\":[2],\"views\":[3,1,3]}", 2047);
        assertArrayEquals(new int[] {2}, w.players());
        assertArrayEquals(new int[] {1, 3}, w.views());
        assertArrayEquals(new int[0], FeedWatch.parse("{\"reader\":\"r\",\"players\":[]}", 2047).views(), "none left out");
        assertThrows(
                IllegalArgumentException.class,
                () -> FeedWatch.parse("{\"reader\":\"r\",\"players\":[],\"views\":[1],\"views\":[2]}", 2047));
    }
}
