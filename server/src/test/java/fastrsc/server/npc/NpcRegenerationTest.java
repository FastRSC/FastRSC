package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * An NPC's hits come back one point a cycle, a tick into each cycle from its (re)spawn (StatRestorationEvent.java:79-83). The
 * cycle is 100 ticks for every NPC upstream (StatRestorationEvent.java:60); as the recordings show, the demons, the dragons
 * and the quests' demon bosses regain a point every 20 ticks, the unicorns, the imp, the wolves, the hellhound, the guard dog,
 * the bouncer, the rowdy guard and the mercenary captain every 50, and the chicken every 150,
 * a deliberate deviation (design §2, U194).
 * Runs only with {@code -Dfastrsc.dataRoot}.
 */
class NpcRegenerationTest {

    private static final int UNICORN = 0;
    private static final int CHICKEN = 3;
    private static final int MAN = 11;
    private static final int LESSER_DEMON = 22;
    private static final int ZOMBIE = 41;
    private static final int GHOST = 53;
    private static final int IMP = 114;
    private static final int LESSER_DEMON_WMAZEKEY = 181;
    private static final int GREATER_DEMON = 184;
    private static final int CHAOS_DWARF = 190;
    private static final int DRAGON = 196;
    private static final int RED_DRAGON = 201;
    private static final int BLUE_DRAGON = 202;
    private static final int BABY_BLUE_DRAGON = 203;
    private static final int GREY_WOLF = 243;
    private static final int WHITE_WOLF = 248;
    private static final int PACK_LEADER = 249;
    private static final int GUARD_DOG = 262;
    private static final int BLACK_DEMON = 290;
    private static final int BLACK_DRAGON = 291;
    private static final int HELLHOUND = 294;
    private static final int BLACK_UNICORN = 296;
    private static final int CHRONOZON = 315;
    private static final int BOUNCER = 388;
    private static final int KING_BLACK_DRAGON = 477;
    private static final int BLACK_DEMON_GRANDTREE = 568;
    private static final int OTHAINIAN = 645;
    private static final int DOOMION = 646;
    private static final int HOLTHION = 647;
    private static final int MERCENARY = 668;
    private static final int MERCENARY_CAPTAIN = 669;
    private static final int ROWDY_GUARD = 716;
    private static final int KOLODION_DEMON = 760;
    private static final int NEZIKCHENED = 769;
    private static final int KARAMJA_WOLF = 775;

    private static Npc first(GameWorld world, int id) {
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n != null && n.id == id) {
                return n;
            }
        }
        return null;
    }

    /** The ticks after the cycle's sync at which each NPC's hits rose, over {@code ticks} ticks from 30 points down, or from 1. */
    private static Map<Integer, List<Integer>> healTicks(int ticks, int... ids) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        Map<Integer, Npc> npcs = new LinkedHashMap<>();
        for (int id : ids) {
            Npc n = first(world, id);
            assertNotNull(n, "an NPC " + id + " in the world");
            npcs.put(id, n);
        }
        NpcStatRestore restore = new NpcStatRestore(world);
        Map<Integer, List<Integer>> heals = new LinkedHashMap<>();
        for (var e : npcs.entrySet()) {
            Npc n = e.getValue();
            restore.spawned(n);
            n.level[Npc.HITS] = Math.max(1, n.maxLevel[Npc.HITS] - 30);
            heals.put(e.getKey(), new ArrayList<>());
        }
        for (int t = 1; t <= ticks; t++) {
            Map<Integer, Integer> before = new LinkedHashMap<>();
            npcs.forEach((id, n) -> before.put(id, n.level[Npc.HITS]));
            world.advanceTick();
            restore.process();
            for (var e : npcs.entrySet()) {
                if (e.getValue().level[Npc.HITS] > before.get(e.getKey())) {
                    heals.get(e.getKey()).add(t);
                }
            }
        }
        return heals;
    }

    @Test
    void demonsRegainAPointEveryTwentyTicksAndGuardDogsAndRowdyGuardsEveryFifty() throws Exception {
        Map<Integer, List<Integer>> heals = healTicks(205, LESSER_DEMON, BLACK_DEMON, GUARD_DOG, ROWDY_GUARD);
        List<Integer> twenty = List.of(1, 21, 41, 61, 81, 101, 121, 141, 161, 181, 201);
        List<Integer> fifty = List.of(1, 51, 101, 151, 201);
        assertEquals(twenty, heals.get(LESSER_DEMON), "a lesser demon");
        assertEquals(twenty, heals.get(BLACK_DEMON), "a black demon");
        assertEquals(fifty, heals.get(GUARD_DOG), "a guard dog");
        assertEquals(fifty, heals.get(ROWDY_GUARD), "a rowdy guard");
    }

    @Test
    void theGreaterDemonsAndTheFourDragonsRegainAPointEveryTwentyTicks() throws Exception {
        int[] ids = {LESSER_DEMON_WMAZEKEY, GREATER_DEMON, DRAGON, RED_DRAGON, BLUE_DRAGON, BABY_BLUE_DRAGON};
        Map<Integer, List<Integer>> heals = healTicks(205, ids);
        for (int id : ids) {
            assertEquals(List.of(1, 21, 41, 61, 81, 101, 121, 141, 161, 181, 201), heals.get(id), "NPC " + id);
        }
    }

    @Test
    void unicornsImpsAndWolvesRegainAPointEveryFiftyTicks() throws Exception {
        int[] ids = {UNICORN, IMP, GREY_WOLF, WHITE_WOLF};
        Map<Integer, List<Integer>> heals = healTicks(205, ids);
        for (int id : ids) {
            assertEquals(List.of(1, 51, 101, 151, 201), heals.get(id), "NPC " + id);
        }
    }

    @Test
    void chickensRegainAPointEveryHundredAndFiftyTicks() throws Exception {
        assertEquals(List.of(1, 151), healTicks(305, CHICKEN).get(CHICKEN), "a chicken, from 1 of its 3 hits");
    }

    @Test
    void theBlackDragonsAndTheQuestsDemonsRegainAPointEveryTwentyTicks() throws Exception {
        int[] ids = {BLACK_DRAGON, KING_BLACK_DRAGON, CHRONOZON, OTHAINIAN, DOOMION, HOLTHION};
        Map<Integer, List<Integer>> heals = healTicks(205, ids);
        for (int id : ids) {
            assertEquals(List.of(1, 21, 41, 61, 81, 101, 121, 141, 161, 181, 201), heals.get(id), "NPC " + id);
        }
    }

    @Test
    void blackUnicornsHellhoundsMercenaryCaptainsAndKaramjaWolvesRegainAPointEveryFiftyTicks() throws Exception {
        int[] ids = {BLACK_UNICORN, HELLHOUND, MERCENARY_CAPTAIN, KARAMJA_WOLF};
        Map<Integer, List<Integer>> heals = healTicks(205, ids);
        for (int id : ids) {
            assertEquals(List.of(1, 51, 101, 151, 201), heals.get(id), "NPC " + id);
        }
    }

    /** The types only a plugin spawns: their cycle as {@link NpcStatRestore#hitsPeriod} gives it. */
    @Test
    void thePluginSpawnedDemonsAndTheBouncerTakeTheirTypesCycles() {
        for (int id : new int[] {BLACK_DEMON_GRANDTREE, KOLODION_DEMON, NEZIKCHENED}) {
            assertEquals(20, NpcStatRestore.hitsPeriod(id), "NPC " + id);
        }
        assertEquals(50, NpcStatRestore.hitsPeriod(BOUNCER), "the bouncer");
    }

    @Test
    void everyOtherNpcKeepsUpstreamsHundredTicks() throws Exception {
        int[] ids = {MAN, ZOMBIE, GHOST, CHAOS_DWARF, PACK_LEADER, MERCENARY};
        Map<Integer, List<Integer>> heals = healTicks(205, ids);
        for (int id : ids) {
            assertEquals(List.of(1, 101, 201), heals.get(id), "NPC " + id);
        }
    }
}
