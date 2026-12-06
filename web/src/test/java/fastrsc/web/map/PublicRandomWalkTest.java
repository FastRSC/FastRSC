package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import openrsc.livemap.stream.Viewer;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * Two made-up worlds ({@link RandomFeed}) for 1,500 ticks, watched by anonymous viewers that join late, switch worlds
 * and come back on a new socket, beside a staff viewer. After every tick each anonymous viewer holds exactly the
 * players, NPCs and ground items outside the wilderness that nothing hides, each player under the public id every viewer
 * of the world is sent, which it keeps for its whole login, through its jumps, floors, stretches out of sight and full
 * snapshots, and which no other player is ever given; no frame it was sent names anyone or carries a line.
 */
class PublicRandomWalkTest {

    private static final ObjectMapper MAPPER = JsonMapper.builder().build();
    private static final int TICKS = 1_500;

    /** One anonymous viewer, the world it watches, and the key it held each look under at the last tick. */
    private static final class Tracked {
        final AnonymousViewer v;
        int world = 1;
        Map<String, Long> keys = new HashMap<>();
        /** Where each look stood at the last tick. */
        Map<String, List<?>> at = new HashMap<>();
        /** Every look this viewer was shown in its world. */
        java.util.Set<String> seen = new java.util.HashSet<>();

        Tracked(AnonymousViewer v) {
            this.v = v;
        }
    }

    @Test
    void anAnonymousViewerIsSentOnlyWhatThePublicMayKnow() throws Exception {
        RandomFeed one = new RandomFeed(1, 11, 120, 60);
        RandomFeed two = new RandomFeed(2, 22, 40, 20);
        FeedWorld w1 = new FeedWorld(1);
        FeedWorld w2 = new FeedWorld(2);
        WorldHub hub = new WorldHub(List.of(w1, w2), ViewScope.PUBLIC, MAPPER);
        Map<Integer, RandomFeed> feeds = Map.of(1, one, 2, two);
        Map<Integer, FeedWorld> worlds = Map.of(1, w1, 2, w2);
        List<String> secrets = List.of(RandomFeed.SECRET);

        Viewer staff = new Viewer(true);
        hub.join(Subs.of(staff.client), "token", WorldHub.FIRST);
        for (int n : List.of(1, 2)) {
            hub.publish(
                    worlds.get(n),
                    worlds.get(n).apply(MAPPER.readTree(feeds.get(n).hello()), 0));
        }

        List<Tracked> viewers = new ArrayList<>();
        List<Tracked> all = new ArrayList<>();
        Tracked first = new Tracked(new AnonymousViewer(hub, secrets));
        first.v.nextWorld();
        viewers.add(first);
        all.add(first);
        int staffSecrets = 0;

        for (int t = 1; t <= TICKS; t++) {
            boolean full = t == 1 || t % 97 == 0;
            for (int n : List.of(1, 2)) {
                hub.publish(worlds.get(n), worlds.get(n).apply(feeds.get(n).next(full), t));
            }
            for (Tracked tr : viewers) {
                check(tr, feeds.get(tr.world), t, full && t > 1);
            }
            for (Tracked a : viewers) {
                for (Tracked b : viewers) {
                    if (a != b && a.world == b.world) {
                        assertEquals(
                                cut(a.v.rows.get("players")),
                                cut(b.v.rows.get("players")),
                                "tick " + t + ": one id each for every viewer");
                    }
                }
            }
            for (String f; (f = staff.sent.poll()) != null; ) {
                staffSecrets += f.contains(RandomFeed.SECRET) ? 1 : 0;
            }

            if (t == 300) {
                Tracked late = new Tracked(new AnonymousViewer(hub, secrets));
                assertTrue(late.v.nextWorld().path("full").asBoolean());
                expect(late, feeds.get(1));
                viewers.add(late);
                all.add(late);
            }
            if (t % 100 == 50 && viewers.size() > 1) {
                Tracked mover = viewers.get(1);
                mover.world = mover.world == 1 ? 2 : 1;
                assertTrue(hub.watch(mover.v.watcher, mover.world));
                JsonNode seed = mover.v.nextWorld();
                assertTrue(seed.path("full").asBoolean(), "a world switch seeds the new world");
                mover.keys = new HashMap<>();
                mover.at = new HashMap<>();
                mover.seen = new java.util.HashSet<>();
                expect(mover, feeds.get(mover.world));
            }
            if (t == 700) {
                hub.leave(first.v.watcher);
                viewers.remove(first);
                Tracked again = new Tracked(new AnonymousViewer(hub, secrets));
                again.v.nextWorld();
                expect(again, feeds.get(1));
                viewers.add(again);
                all.add(again);
            }
            if (t % 150 == 0) {
                hub.broadcastWorlds();
                for (Tracked tr : viewers) {
                    tr.v.drainQuiet();
                    JsonNode listed = tr.v.worlds;
                    assertNotNull(listed);
                    assertEquals(2, listed.size());
                    for (JsonNode w : listed) {
                        RandomFeed feed = feeds.get(w.get("world").asInt());
                        assertEquals("W" + w.get("world").asInt(), w.get("name").asString());
                        assertEquals(feed.onlineCount(), w.get("players").asInt(), "every player online but the invisible");
                    }
                }
            }
        }
        assertTrue(staffSecrets > TICKS, "the made-up worlds do carry names and chat, which staff are sent");
        assertTrue(jumps > 10, "the walk kept ids through jumps: " + jumps);
        assertTrue(returns > 10, "and through stretches out of sight: " + returns);
        int sent = 0;
        for (Tracked tr : all) {
            sent += tr.v.playerKeys.size();
        }
        assertTrue(sent > 1_000, "the walk gave out many keys: " + sent);
    }

    /** Each row without its trailing nulls, which a patch may leave and a seed does not send. */
    private static Map<Long, List<?>> cut(Map<Long, List<@Nullable Object>> rows) {
        Map<Long, List<?>> out = new HashMap<>();
        rows.forEach((k, r) -> {
            int last = r.size() - 1;
            while (last > 0 && r.get(last) == null) {
                last--;
            }
            out.put(k, r.subList(0, last + 1));
        });
        return out;
    }

    private static @Nullable Object at(List<?> row, int col) {
        return col < row.size() ? row.get(col) : null;
    }

    /** Each id ever sent and its player's look: no id is given to two players. */
    private final Map<Long, String> owners = new HashMap<>();
    /** Each look's id: a player has one for its whole login. */
    private final Map<String, Long> idOf = new HashMap<>();

    private int jumps;
    private int returns;

    /**
     * Reads the tick's frame and holds the viewer to what its world shows the public: a player keeps the id it was
     * first sent under through a jump, a floor's change, a stretch out of sight and a full snapshot ({@code resync}),
     * and no other player is given it.
     */
    private void check(Tracked tr, RandomFeed feed, int tick, boolean resync) throws InterruptedException {
        tr.v.nextWorld();
        Map<String, Long> was = tr.keys;
        Map<String, List<?>> at = tr.at;
        expect(tr, feed);
        for (Map.Entry<String, Long> e : tr.keys.entrySet()) {
            String look = e.getKey();
            long id = e.getValue();
            String owner = owners.putIfAbsent(id, look);
            assertTrue(owner == null || owner.equals(look), "tick " + tick + ": id " + id + " of two players");
            Long first = idOf.putIfAbsent(look, id);
            assertTrue(
                    first == null || first == id,
                    "tick " + tick + ": " + look + " under " + id + ", first sent under " + first
                            + (resync ? ", through a full snapshot" : ""));
            Long before = was.get(look);
            if (before == null) {
                if (!tr.seen.add(look)) {
                    returns++;
                }
                continue;
            }
            List<?> from = at.get(look);
            List<?> to = tr.v.rows.get("players").get(id).subList(2, 4);
            if (Math.abs((Long) to.get(0) - (Long) from.get(0)) > 2
                    || Math.abs((Long) to.get(1) - (Long) from.get(1)) > 2) {
                jumps++;
            }
        }
    }

    /** The viewer's world is the public part of {@code feed}'s, and {@code tr.keys} its players' keys now. */
    private void expect(Tracked tr, RandomFeed feed) {
        Map<String, RandomFeed.Player> shown = feed.publicPlayers();
        Map<String, Long> keys = new HashMap<>();
        Map<String, List<?>> at = new HashMap<>();
        for (List<?> row : tr.v.rows.get("players").values()) {
            String look = (String) row.get(10);
            RandomFeed.Player p = shown.get(look);
            assertNotNull(p, "tick " + feed.tick + ": a player the public may not see: " + row);
            assertEquals(List.of((long) p.x, (long) p.z), row.subList(2, 4), look);
            assertEquals((long) p.dir, row.get(5), look);
            long t = feed.tick;
            // Its hits of 10 as the bar's 30 steps, only on a tick it is hit: the feed carries a hit for its tick
            // alone.
            boolean hit = t % 3 == 0;
            assertEquals(
                    Arrays.asList(
                            t % 7 == 0 ? 1L : null,
                            hit ? 3 * (1 + t % 10) : null,
                            null,
                            hit ? t % 9 : null,
                            hit ? t : null),
                    Arrays.asList(at(row, 6), at(row, 7), at(row, 8), at(row, 12), at(row, 13)),
                    "tick " + t + ": " + look + "'s combat, hits as its bar shows them and splat");
            assertFalse(keys.containsKey(look));
            keys.put(look, (Long) row.get(0));
            at.put(look, List.copyOf(row.subList(2, 4)));
        }
        assertEquals(shown.keySet(), keys.keySet(), "tick " + feed.tick + ": every player the public may see");
        assertEquals(feed.publicNpcs(), tr.v.rows.get("npcs").keySet(), "tick " + feed.tick);
        for (List<?> row : tr.v.rows.get("npcs").values()) {
            assertEquals(
                    List.of(5L, 5L, 2L),
                    Arrays.asList(at(row, 7), at(row, 8), at(row, 9)),
                    "an NPC's hits and combat level: " + row);
        }
        assertEquals(feed.publicGround(), tr.v.rows.get("ground").keySet(), "tick " + feed.tick);
        tr.keys = keys;
        tr.at = at;
    }
}
