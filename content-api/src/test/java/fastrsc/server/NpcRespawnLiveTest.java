package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.event.GameEvent;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Collections;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * How long a killed NPC stays away, counted in ticks from the tick its removal shows to the tick it shows again, as the
 * recordings count them. On a live Uranium world over sockets, its tick at 40 ms and its durations on 640 ms ticks
 * (ServerConfiguration.scaledGameMs), one player, who kills the NPC; runs only with {@code -Dfastrsc.dataRoot}. A type the
 * recordings give Jagex's ticks stays away its base cut by the world's players, a deliberate deviation (design §2, U242),
 * where upstream's NpcDefs.json seconds stand for every type (Npc.java:840).
 */
class NpcRespawnLiveTest {

    private static final int MAN = 11;
    private static final int HOBGOBLIN = 67;
    /** A black knight of the fortress, whose recorded returns fit no base. */
    private static final int BLACK_KNIGHT = 66;

    private static Map<String, String> fast(String... more) {
        Map<String, String> m = new HashMap<>(Map.of("game_tick", "40", "duration_tick", "640"));
        for (int i = 0; i < more.length; i += 2) {
            m.put(more[i], more[i + 1]);
        }
        return m;
    }

    private static ContentLiveWorld boot(Path dir, String name, Map<String, String> overrides) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", overrides, new ContentLiveWorld.Character(name, 10, 120, 648));
    }

    /**
     * The count a killed NPC's absence is measured in: an event added before the player goes beside the NPC, so it runs
     * before the fight's and the respawn's events in each tick's event phase, and only on a tick that runs; a late tick the
     * live world skips moves the world's tick count on and runs no event (LiveTicks.java), so the count is not the world's
     * tick. Each run counts itself and reads the NPC: the run that first finds it out of the world, with the delay of the
     * pending "Respawn NPC" events that are not another NPC's (while the NPC is in the world every pending one is another's,
     * one that attacked the player and was killed), and the run that first finds it back.
     */
    private static final class Watch extends GameEvent {

        private final GameWorld world;
        private final Set<GameEvent> others = Collections.newSetFromMap(new IdentityHashMap<>());
        int index = -1;
        long runs;
        long removedAt = -1;
        long backAt = -1;
        long delay = -1;
        int pending;

        Watch(GameWorld world) {
            super(null, "NpcRespawnLiveTest watch", Dedup.ALLOW_MULTIPLE, 1);
            this.world = world;
        }

        @Override
        protected void run() {
            runs++;
            if (index < 0) {
                return;
            }
            boolean removed = world.npcs[index].removed;
            if (removedAt < 0) {
                for (GameEvent e : world.events.tracked()) {
                    if (e.name().equals("Respawn NPC") && e.running() && !others.contains(e)) {
                        if (!removed) {
                            others.add(e);
                        } else {
                            delay = e.delayTicks();
                            pending++;
                        }
                    }
                }
                if (removed) {
                    removedAt = runs;
                }
            } else if (!removed) {
                backAt = runs;
                stop();
            }
        }
    }

    /**
     * The player, at 99 in the melee stats, beside the first NPC of {@code id}, left at one hits point, attacks it until it
     * dies; then the ticks it stays away, its respawn's delay, which the ticks run from the first that finds it out of the
     * world to the first that finds it back equal.
     */
    static int awayTicks(ContentLiveWorld live, ContentLiveWorld.Client client, String name, int id) throws Exception {
        Watch watch = live.call(world -> {
            Watch w = new Watch(world);
            world.events.add(w);
            return w;
        });
        int[] at = live.besideNpc(name, id);
        assertNotNull(at, "a free tile beside an NPC " + id);
        int index = at[0];
        live.call(world -> {
            Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
            for (String s : new String[] {"Attack", "Strength", "Defense", "Hits"}) {
                int k = world.skills.index(s);
                p.level[k] = 99;
                p.maxLevel[k] = 99;
            }
            world.npcs[index].level[Npc.HITS] = 1;
            watch.index = index;
            return null;
        });
        live.ticks(1);
        client.send(190, ByteBuffer.allocate(2).putShort((short) index).array());
        long[] s;
        do {
            Thread.sleep(1);
            s = live.call(world -> new long[] {watch.runs, watch.removedAt, watch.backAt, watch.delay, watch.pending});
            assertTrue(s[0] - Math.max(s[1], 0) < 5000, "killed, then back, each within 5,000 ticks");
        } while (s[2] < 0);
        assertEquals(1, s[4], "one respawn pending at the removal");
        assertTrue(s[3] > 0, "a respawn pending at the removal");
        assertEquals(s[3], s[2] - s[1], "the ticks away, its respawn's delay");
        assertFalse(live.log().contains("plugin threw"), live.log());
        return (int) s[3];
    }

    /** The man's and the hobgoblin's ticks away. */
    private static Map<String, Integer> two(ContentLiveWorld live, ContentLiveWorld.Client client, String name) throws Exception {
        Map<String, Integer> got = new java.util.LinkedHashMap<>();
        got.put("man", awayTicks(live, client, name, MAN));
        got.put("hobgoblin", awayTicks(live, client, name, HOBGOBLIN));
        return got;
    }

    /**
     * A man and a hobgoblin stay away Jagex's ticks, 100 and 140 cut by the world's one player at respawn_population's
     * default, 99 and 139, where upstream's 61 and 84 seconds are 96 and 132 ticks.
     */
    @Test
    void aKilledNpcStaysAwayJagexsTicks(@TempDir Path dir) throws Exception {
        String name = "npcwatcher";
        try (ContentLiveWorld live = boot(dir, name, fast()); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(Map.of("man", 99, "hobgoblin", 139), two(live, client, name), "ticks away");
        }
    }

    /** {@code respawn_population: 0} takes the population's cut away: Jagex's bases, 100 and 140. */
    @Test
    void noPopulationLeavesJagexsBases(@TempDir Path dir) throws Exception {
        String name = "npcwatcher";
        try (ContentLiveWorld live = boot(dir, name, fast("respawn_population", "0")); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(Map.of("man", 100, "hobgoblin", 140), two(live, client, name), "ticks away");
        }
    }

    /** {@code respawn_population: 10} with its one player cuts Jagex's bases by a tenth: 90 and 126. */
    @Test
    void aSmallerPopulationCutsMore(@TempDir Path dir) throws Exception {
        String name = "npcwatcher";
        try (ContentLiveWorld live = boot(dir, name, fast("respawn_population", "10")); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(Map.of("man", 90, "hobgoblin", 126), two(live, client, name), "ticks away");
        }
    }

    /** {@code npc_respawn_multiplier: 0.5} takes half of Jagex's ticks after the population's cut, rounded down: 49 and 69. */
    @Test
    void theRespawnMultiplierScalesJagexsTicks(@TempDir Path dir) throws Exception {
        String name = "npcwatcher";
        try (ContentLiveWorld live = boot(dir, name, fast("npc_respawn_multiplier", "0.5")); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(Map.of("man", 49, "hobgoblin", 69), two(live, client, name), "ticks away");
        }
    }

    /** A type the recordings give no ticks keeps upstream's seconds: a black knight's 61, 96 ticks. */
    @Test
    void aTypeTheRecordingsDoNotGiveKeepsUpstreamsSeconds(@TempDir Path dir) throws Exception {
        String name = "npcwatcher";
        try (ContentLiveWorld live = boot(dir, name, fast()); ContentLiveWorld.Client client = live.logIn(name)) {
            assertEquals(96, awayTicks(live, client, name, BLACK_KNIGHT), "ticks away");
        }
    }

    /**
     * On a world whose durations are not on Jagex's 640 ms tick, Cabbage's 430 here, every type keeps upstream's seconds:
     * the ms on that tick's scale, rounded up to whole ticks.
     */
    @Test
    void aWorldOffJagexsTickKeepsUpstreamsSeconds(@TempDir Path dir) throws Exception {
        String name = "npcwatcher";
        try (ContentLiveWorld live = boot(dir, name, Map.of("game_tick", "40", "duration_tick", "430"));
                ContentLiveWorld.Client client = live.logIn(name)) {
            Map<String, Integer> upstream = new java.util.LinkedHashMap<>();
            upstream.put("man", (int) ((61_000L * 40 / 430 + 39) / 40));
            upstream.put("hobgoblin", (int) ((84_000L * 40 / 430 + 39) / 40));
            assertEquals(upstream, two(live, client, name), "ticks away");
        }
    }
}
