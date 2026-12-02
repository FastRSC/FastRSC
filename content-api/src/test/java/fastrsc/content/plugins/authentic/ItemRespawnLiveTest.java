package fastrsc.content.plugins.authentic;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.event.GameEvent;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Regions;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * How long a world spawn's ground item stays gone once taken, counted in ticks from the tick it is gone to the tick it
 * shows again, as the recordings count them. On a live Uranium world over sockets, its tick at 40 ms and its durations on
 * 640 ms ticks, one player; runs only with {@code -Dfastrsc.dataRoot}.
 */
class ItemRespawnLiveTest {

    /** Spawns of Jagex's 2001 map, by its respawn class: {x, y, item, class, upstream's seconds}. */
    private static final int[][] SPAWNS = {
        {79, 540, 236, 54, 6}, {119, 603, 19, 207, 25}, {121, 465, 251, 311, 37}, {118, 452, 10, 511, 61}, {137, 600, 18, 1022, 123}};

    private static Map<String, String> fast(String... more) {
        Map<String, String> m = new HashMap<>(Map.of("game_tick", "40", "duration_tick", "640"));
        for (int i = 0; i < more.length; i += 2) {
            m.put(more[i], more[i + 1]);
        }
        return m;
    }

    /** The world's tick, whether the spawn's item lies on its tile, and 1 if the taker is busy, read together. */
    private static long[] tile(ContentLiveWorld live, String name, int[] s) throws Exception {
        return live.call(world -> new long[] {world.tick(), there(world, s) ? 1 : 0, busy(world, name) ? 1 : 0});
    }

    private static boolean there(GameWorld world, int[] s) {
        return world.regions.items(Regions.regionOf(s[0], s[1])).stream()
                .anyMatch(g -> g.id == s[2] && g.x == s[0] && g.y == s[1] && !g.removed);
    }

    private static boolean busy(GameWorld world, String name) {
        Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
        return p != null && p.busy;
    }

    /**
     * The count the item's absence is measured in: an event added before the take, so it runs before the respawn's event
     * in each tick's event phase, and only on a tick that runs; a late tick the live world skips moves the world's tick
     * count on and runs no event (LiveTicks.java), so the count is not the world's tick. Each run counts itself and reads
     * the tile: the run that first finds the item gone and the run that first finds it back, each a tick after the take
     * and the respawn.
     */
    private static final class Watch extends GameEvent {

        private final GameWorld world;
        private final int[] spawn;
        long runs;
        long goneAt = -1;
        long backAt = -1;

        Watch(GameWorld world, int[] spawn) {
            super(null, "ItemRespawnLiveTest watch", Dedup.ALLOW_MULTIPLE, 1);
            this.world = world;
            this.spawn = spawn;
        }

        @Override
        protected void run() {
            runs++;
            boolean there = there(world, spawn);
            if (goneAt < 0) {
                if (!there) {
                    goneAt = runs;
                }
            } else if (there) {
                backAt = runs;
                stop();
            }
        }
    }

    /** The taker on the spawn's tile takes its item; then the ticks run until it is back. */
    static int goneTicks(ContentLiveWorld live, ContentLiveWorld.Client client, String name, int[] s) throws Exception {
        assertEquals(1, tile(live, name, s)[1], "the item " + s[2] + " at " + s[0] + "," + s[1]);
        live.call(world -> {
            Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
            p.inventory.clear();
            p.x = s[0];
            p.y = s[1];
            world.regions.moved(p);
            return null;
        });
        live.ticks(2);
        Watch watch = live.call(world -> {
            Watch w = new Watch(world, s);
            world.events.add(w);
            return w;
        });
        long sent = -10;
        int takes = 0;
        while (true) {
            long[] t = tile(live, name, s);
            if (t[1] == 0) {
                break;
            }
            if (t[0] - sent >= 4 && t[2] == 0) {
                assertTrue(++takes <= 5, "the item taken within 5 tries");
                client.send(247, ByteBuffer.allocate(6).putShort((short) s[0]).putShort((short) s[1]).putShort((short) s[2]).array());
                sent = t[0];
            }
        }
        long beat = -1;
        long[] w;
        do {
            Thread.sleep(1);
            w = live.call(world -> new long[] {world.tick(), watch.runs, watch.goneAt, watch.backAt});
            assertTrue(w[1] - Math.max(w[2], 0) < 20_000, "the item back within 20,000 ticks");
            if (w[0] / 100 != beat) {
                // A heartbeat (custom opcode 67) now and then, so a long wait does not log the taker out.
                client.send(67);
                beat = w[0] / 100;
            }
        } while (w[3] < 0);
        return (int) (w[3] - w[2]);
    }

    private static Map<Integer, Integer> all(ContentLiveWorld live, ContentLiveWorld.Client client, String name) throws Exception {
        Map<Integer, Integer> got = new LinkedHashMap<>();
        for (int[] s : SPAWNS) {
            got.put(s[3], goneTicks(live, client, name, s));
        }
        assertFalse(live.log().contains("plugin threw"), live.log());
        return got;
    }

    /** Each class's ticks with one player in the world, raw × (N − 1) / (5 × N) rounded down, then {@code percent} of that. */
    private static Map<Integer, Integer> jagex(int population, int percent) {
        Map<Integer, Integer> m = new LinkedHashMap<>();
        for (int[] s : SPAWNS) {
            long t = population == 0 ? s[3] / 5 : (long) s[3] * (population - 1) / (5L * population);
            m.put(s[3], (int) Math.max(1, t * percent / 100));
        }
        return m;
    }

    /**
     * A taken spawn comes back after its 2001 class's ticks cut by the world's one player, 10, 41, 62, 102 and 204,
     * a deliberate deviation (design §2, U239), where upstream's seconds of GroundItems.json, 6, 25, 37, 61 and 123, are
     * 10, 40, 58, 96 and 193 ticks (GroundItem.java:135-136).
     */
    @Test
    void aTakenSpawnComesBackOnItsJagexClass(@TempDir Path dir) throws Exception {
        String name = "itemtaker";
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", fast(), new ContentLiveWorld.Character(name, 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(jagex(fastrsc.server.Settings.JAGEX_RESPAWN_POPULATION, 100), all(live, client, name), "ticks gone");
        }
    }

    /** {@code item_respawn_percent: 50} halves the ticks, rounded down, after the population's cut. */
    @Test
    void halfTheItemRespawnPercentHalvesThem(@TempDir Path dir) throws Exception {
        String name = "itemtaker";
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", fast("item_respawn_percent", "50"),
                new ContentLiveWorld.Character(name, 10, 120, 648)); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(jagex(fastrsc.server.Settings.JAGEX_RESPAWN_POPULATION, 50), all(live, client, name), "ticks gone");
        }
    }

    /** On a world off Jagex's tick, Cabbage's 430 ms here, upstream's seconds on the world's own tick, rounded up. */
    @Test
    void aWorldOffJagexsTickKeepsUpstreamsSeconds(@TempDir Path dir) throws Exception {
        String name = "itemtaker";
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("game_tick", "40", "duration_tick", "430"),
                new ContentLiveWorld.Character(name, 10, 120, 648)); ContentLiveWorld.Client client = live.logIn(name)) {
            Map<Integer, Integer> upstream = new LinkedHashMap<>();
            for (int[] s : SPAWNS) {
                upstream.put(s[3], (s[4] * 1000 + 39) / 40);
            }
            Map<Integer, Integer> got = new LinkedHashMap<>();
            for (int[] s : new int[][] {SPAWNS[0], SPAWNS[1]}) {
                got.put(s[3], goneTicks(live, client, name, s));
            }
            assertEquals(Map.of(54, upstream.get(54), 207, upstream.get(207)), got, "ticks gone");
        }
    }
}
