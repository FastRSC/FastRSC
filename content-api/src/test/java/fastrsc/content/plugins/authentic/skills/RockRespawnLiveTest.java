package fastrsc.content.plugins.authentic.skills;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.event.GameEvent;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * How long a rock stays empty, counted in ticks from the tick its emptying shows to the tick the rock shows again, as the
 * recordings count them. On a live Uranium world over sockets, its tick at 40 ms and its durations on 640 ms ticks
 * (ServerConfiguration.scaledGameMs), one miner; runs only with {@code -Dfastrsc.dataRoot}.
 */
class RockRespawnLiveTest {

    private static final int RUNE_PICKAXE = 1262;
    private static final int EMPTY_ROCK = 98;

    /** Ticks of 40 ms, the world's times on 640 ms ticks (ServerConfiguration.scaledGameMs). */
    private static Map<String, String> fast(String... more) {
        Map<String, String> m = new HashMap<>(Map.of("game_tick", "40", "duration_tick", "640"));
        for (int i = 0; i < more.length; i += 2) {
            m.put(more[i], more[i + 1]);
        }
        return m;
    }

    /** The world's tick, the id of the scenery on the tile (-1 for none) and 1 if the miner is busy, read together on the game thread. */
    private static long[] tile(ContentLiveWorld live, String name, int x, int y) throws Exception {
        return live.call(world -> new long[] {world.tick(), sceneryAt(world, x, y), busy(world, name) ? 1 : 0});
    }

    private static int sceneryAt(GameWorld world, int x, int y) {
        int id = -1;
        for (WorldObject o : world.regions.objects(fastrsc.server.model.Regions.regionOf(x, y))) {
            if (o.x() == x && o.y() == y && o.type() == 0) {
                id = o.id();
            }
        }
        return id;
    }

    private static boolean busy(GameWorld world, String name) {
        Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
        return p != null && p.busy;
    }

    /**
     * The count the rock's emptiness is measured in: an event added before the first click, so it runs before the
     * respawn's event in each tick's event phase, and only on a tick that runs; a late tick the live world skips moves the
     * world's tick count on and runs no event (LiveTicks.java), so the count is not the world's tick. Each run counts
     * itself and reads the tile: the run that first finds the empty rock and the run that first finds the rock again, each
     * a tick after the emptying and the respawn.
     */
    private static final class Watch extends GameEvent {

        private final GameWorld world;
        private final int x;
        private final int y;
        private final int rock;
        long runs;
        long emptiedAt = -1;
        long backAt = -1;
        int seenWhileEmpty = EMPTY_ROCK;

        Watch(GameWorld world, int x, int y, int rock) {
            super(null, "RockRespawnLiveTest watch", Dedup.ALLOW_MULTIPLE, 1);
            this.world = world;
            this.x = x;
            this.y = y;
            this.rock = rock;
        }

        @Override
        protected void run() {
            runs++;
            int id = sceneryAt(world, x, y);
            if (emptiedAt < 0) {
                if (id == EMPTY_ROCK) {
                    emptiedAt = runs;
                }
            } else if (id == rock) {
                backAt = runs;
                stop();
            } else if (id != EMPTY_ROCK) {
                seenWhileEmpty = id;
            }
        }
    }

    /**
     * The miner at level 99 with the rune pickaxe, beside the rock at x,y, clicking it until it empties; then the ticks it
     * stays empty, counted in ticks that run: from the first that finds the empty rock to the first that finds the rock
     * again.
     */
    static int emptyTicks(ContentLiveWorld live, ContentLiveWorld.Client client, String name, int x, int y, int rock)
            throws Exception {
        assertEquals(rock, tile(live, name, x, y)[1], "the rock at " + x + "," + y);
        live.call(world -> {
            Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
            int mining = world.skills.index("Mining");
            p.level[mining] = 99;
            p.maxLevel[mining] = 99;
            p.fatigue = 0;
            p.inventory.clear();
            p.inventory.add(new Item(RUNE_PICKAXE, 1, false, false));
            return null;
        });
        assertNotNull(live.besideTile(name, x, y), "a tile beside the rock");
        live.ticks(1);
        Watch watch = live.call(world -> {
            Watch w = new Watch(world, x, y, rock);
            world.events.add(w);
            return w;
        });
        long clickedAt = -10;
        int clicks = 0;
        while (true) {
            long[] t = tile(live, name, x, y);
            if (t[1] == EMPTY_ROCK) {
                break;
            }
            assertEquals(rock, t[1], "the rock until it empties");
            if (t[0] - clickedAt >= 3 && t[2] == 0) {
                assertTrue(++clicks <= 60, "the rock empty within 60 clicks");
                client.send(136, ByteBuffer.allocate(4).putShort((short) x).putShort((short) y).array());
                clickedAt = t[0];
            }
        }
        long[] w;
        do {
            Thread.sleep(1);
            w = live.call(world -> new long[] {watch.runs, watch.emptiedAt, watch.backAt, watch.seenWhileEmpty});
            assertTrue(w[0] - Math.max(w[1], 0) < 5000, "the rock back within 5,000 ticks");
        } while (w[2] < 0);
        assertEquals(EMPTY_ROCK, w[3], "the empty rock until the rock is back");
        return (int) (w[2] - w[1]);
    }

    private static ContentLiveWorld boot(Path dir, String name, Map<String, String> overrides) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", overrides, new ContentLiveWorld.Character(name, 10, 120, 648));
    }

    /** The four rocks' ticks empty: Rimmington's copper, iron and clay and Barbarian Village's coal (100, 102, 114, 110). */
    private static Map<String, Integer> fourRocks(ContentLiveWorld live, ContentLiveWorld.Client client, String name) throws Exception {
        Map<String, Integer> got = new java.util.LinkedHashMap<>();
        got.put("copper", emptyTicks(live, client, name, 309, 635, 100));
        got.put("iron", emptyTicks(live, client, name, 318, 640, 102));
        got.put("clay", emptyTicks(live, client, name, 306, 639, 114));
        got.put("coal", emptyTicks(live, client, name, 225, 504, 110));
        assertFalse(live.log().contains("plugin threw"), live.log());
        return got;
    }

    /**
     * Jagex's ticks at {@code population} with one player in the world: base × (population − 1) / population, rounded
     * down, the base copper 10, iron 20, clay 5 and coal 100; then {@code percent} of that, rounded down.
     */
    private static Map<String, Integer> jagex(int population, int percent) {
        Map<String, Integer> m = new java.util.LinkedHashMap<>();
        String[] rocks = {"copper", "iron", "clay", "coal"};
        int[] base = {10, 20, 5, 100};
        for (int i = 0; i < 4; i++) {
            int t = population == 0 ? base[i] : (int) ((long) base[i] * (population - 1) / population);
            m.put(rocks[i], Math.max(1, t * percent / 100));
        }
        return m;
    }

    /**
     * Copper, iron, clay and coal stay empty Jagex's ticks, 10, 20, 5 and 100 cut by the world's one player
     * (respawn_population's default), a deliberate deviation (design §2, U235), where upstream's 4, 7, 2 and 25
     * seconds of ObjectMining.xml are 8, 12, 5 and 41 ticks (Mining.java:293): the ms rounded up to whole ticks, and a tick
     * more for the spawn's queued event.
     */
    @Test
    void aRockStaysEmptyForJagexsTicks(@TempDir Path dir) throws Exception {
        String name = "rockwatcher";
        try (ContentLiveWorld live = boot(dir, name, fast()); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(jagex(fastrsc.server.Settings.JAGEX_RESPAWN_POPULATION, 100), fourRocks(live, client, name), "ticks empty");
        }
    }

    /** {@code respawn_population: 0} takes the population's cut away: Jagex's bases, 10, 20, 5 and 100. */
    @Test
    void noPopulationLeavesJagexsBases(@TempDir Path dir) throws Exception {
        String name = "rockwatcher";
        try (ContentLiveWorld live = boot(dir, name, fast("respawn_population", "0")); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(Map.of("copper", 10, "iron", 20, "clay", 5, "coal", 100), fourRocks(live, client, name), "ticks empty");
        }
    }

    /**
     * On a world whose durations are not on Jagex's 640 ms tick, Cabbage's 430 here, the rocks keep upstream's seconds:
     * the ms on that tick's scale, rounded up to whole ticks, and a tick more for the spawn's queued event.
     */
    @Test
    void aWorldOffJagexsTickKeepsUpstreamsSeconds(@TempDir Path dir) throws Exception {
        String name = "rockwatcher";
        try (ContentLiveWorld live = boot(dir, name, Map.of("game_tick", "40", "duration_tick", "430"));
                ContentLiveWorld.Client client = live.logIn(name)) {
            Map<String, Integer> upstream = new java.util.LinkedHashMap<>();
            String[] rocks = {"copper", "iron", "clay", "coal"};
            int[] seconds = {4, 7, 2, 25};
            for (int i = 0; i < 4; i++) {
                long ms = seconds[i] * 1000L * 40 / 430;
                upstream.put(rocks[i], (int) ((ms + 39) / 40) + 1);
            }
            assertEquals(upstream, fourRocks(live, client, name), "ticks empty");
        }
    }

    /** {@code rock_respawn_percent: 50} halves Jagex's ticks after the population's cut, rounded down. */
    @Test
    void halfTheRespawnPercentHalvesJagexsTicks(@TempDir Path dir) throws Exception {
        String name = "rockwatcher";
        try (ContentLiveWorld live = boot(dir, name, fast("rock_respawn_percent", "50")); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(jagex(fastrsc.server.Settings.JAGEX_RESPAWN_POPULATION, 50), fourRocks(live, client, name), "ticks empty");
        }
    }

    /** {@code respawn_population: 10} with its one player cuts Jagex's bases by a tenth: 9, 18, 4 and 90. */
    @Test
    void aSmallerPopulationCutsMore(@TempDir Path dir) throws Exception {
        String name = "rockwatcher";
        try (ContentLiveWorld live = boot(dir, name, fast("respawn_population", "10")); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(Map.of("copper", 9, "iron", 18, "clay", 4, "coal", 90), fourRocks(live, client, name), "ticks empty");
        }
    }

    /** On a world off Jagex's tick, {@code rock_respawn_percent: 50} halves upstream's ms, which round up to whole ticks. */
    @Test
    void halfTheRespawnPercentHalvesUpstreamsTimeOffJagexsTick(@TempDir Path dir) throws Exception {
        String name = "rockwatcher";
        try (ContentLiveWorld live = boot(dir, name, Map.of("game_tick", "40", "duration_tick", "430", "rock_respawn_percent", "50"));
                ContentLiveWorld.Client client = live.logIn(name)) {
            Map<String, Integer> half = new java.util.LinkedHashMap<>();
            String[] rocks = {"copper", "iron", "clay", "coal"};
            int[] seconds = {4, 7, 2, 25};
            for (int i = 0; i < 4; i++) {
                long ms = seconds[i] * 1000L * 40 / 430 * 50 / 100;
                half.put(rocks[i], (int) ((ms + 39) / 40) + 1);
            }
            assertEquals(half, fourRocks(live, client, name), "ticks empty");
        }
    }
}
