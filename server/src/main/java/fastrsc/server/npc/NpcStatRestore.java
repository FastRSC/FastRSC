package fastrsc.server.npc;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;

/**
 * Each NPC's {@code StatRestorationEvent}, one per NPC in index order, every tick
 * (StatRestorationEvent.java:30-135): a stat away from its maximum moves one level towards it every 100
 * ticks; hits only on the NPC's own heal cycle, synced at (re)spawn, of {@link #hitsPeriod} ticks. With
 * every stat full it does nothing.
 */
public final class NpcStatRestore {

    private final GameWorld world;
    private final long[] lastStat;
    private final long[] lastHit;
    private final boolean[] restoringHits;
    /** Per NPC and skill: restoring (1), finished (0, kept until the restore pass removes it), or absent (-1). */
    private final byte[][] restoring;

    public NpcStatRestore(GameWorld world) {
        this.world = world;
        int n = world.npcs.length;
        lastStat = new long[n];
        lastHit = new long[n];
        restoringHits = new boolean[n];
        restoring = new byte[n][];
        long now = world.gameTime();
        for (int i = 0; i < n; i++) {
            lastStat[i] = now;
            lastHit[i] = now;
        }
    }

    /** A new NPC's {@code StatRestorationEvent}: both cycles from now, nothing restoring. */
    public void spawned(Npc n) {
        int i = n.index;
        long now = world.gameTime();
        lastStat[i] = now;
        lastHit[i] = now;
        restoringHits[i] = false;
        restoring[i] = null;
    }

    /** {@code tryResyncHit} (StatRestorationEvent.java:185-192): with its hits full, the heal cycle starts over now. */
    public void respawned(Npc n) {
        if (n.level[Npc.HITS] == n.maxLevel[Npc.HITS]) {
            lastHit[n.index] = world.gameTime();
            restoringHits[n.index] = false;
        }
    }

    /** {@code tryResyncStat} (StatRestorationEvent.java:179-183): with no stat restoring, the stat cycle starts over now. */
    public void resyncStat(Npc n) {
        byte[] r = restoring[n.index];
        if (r == null || r[0] < 0 && r[1] < 0 && r[2] < 0 && r[3] < 0) {
            lastStat[n.index] = world.gameTime();
        }
    }

    public void process() {
        process(n -> false);
    }

    /** {@link #process}, the NPCs {@code asleep} skipped: each one {@link #idle}, whose pass would change nothing. */
    public void process(java.util.function.Predicate<Npc> asleep) {
        long now = world.gameTime();
        long delay = 100L * world.gameTick;
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            if (n != null && !asleep.test(n)) {
                run(n, now, delay);
            }
        }
    }

    /** Whether the NPC's pass would change nothing: every stat at its maximum, and none restoring or kept as finished. */
    public boolean idle(Npc n) {
        int i = n.index;
        if (restoringHits[i]) {
            return false;
        }
        byte[] r = restoring[i];
        if (r != null && (r[0] >= 0 || r[1] >= 0 || r[2] >= 0 || r[3] >= 0)) {
            return false;
        }
        for (int skill = 0; skill < Npc.RESTORED_SKILLS; skill++) {
            if (n.level[skill] != n.maxLevel[skill]) {
                return false;
            }
        }
        return true;
    }

    /** The NPC's pass at game time {@code now}, a stat's restoration {@code delay} ms apart. */
    private void run(Npc n, long now, long delay) {
        int i = n.index;
        for (int skill = 0; skill < Npc.RESTORED_SKILLS; skill++) {
            boolean away = n.level[skill] != n.maxLevel[skill];
            if (skill == Npc.HITS) {
                if (!restoringHits[i] && away) {
                    restoringHits[i] = true;
                }
            } else if (away) {
                byte[] r = restoring(i);
                if (r[skill] < 0) {
                    r[skill] = 1;
                }
            }
        }
        if (restoringHits[i]) {
            long hitsDelay = hitsPeriod(n.id) * world.gameTick;
            long deltaCycles = (now - lastHit[i]) / hitsDelay;
            // An NPC's hits come back on its own cycle, a tick into it (StatRestorationEvent.java:79-83).
            if ((now - (lastHit[i] + deltaCycles * hitsDelay)) / world.gameTick == 1) {
                normalize(n, Npc.HITS);
            }
        }
        boolean restoredStats = false;
        byte[] r = restoring[i];
        if (r != null) {
            for (int skill = 0; skill < Npc.RESTORED_SKILLS; skill++) {
                if (r[skill] < 0 || now - lastStat[i] <= delay) {
                    continue;
                }
                normalize(n, skill);
                restoredStats = true;
                if (r[skill] == 0) {
                    r[skill] = -1;
                }
            }
        }
        if (restoredStats) {
            lastStat[i] = now;
        }
    }

    /**
     * The ticks between an NPC's hits points, as the recordings show: 20 for the demons, the dragons, the King Black
     * Dragon, Chronozon, Othainian, Doomion, Holthion, Kolodion's demon
     * and Nezikchened, 50 for the unicorns, the imp, the grey, white and Karamja wolves, the hellhound, the guard dog, the
     * bouncer, the rowdy guard and the mercenary captain, and 150 for the chicken,
     * a deliberate deviation (design §2, U194).
     * The other stats keep 100, and so does every type the recordings do not pin.
     */
    static long hitsPeriod(int npcId) {
        return switch (npcId) {
            case LESSER_DEMON, LESSER_DEMON_WMAZEKEY, GREATER_DEMON, BLACK_DEMON, BLACK_DEMON_GRANDTREE,
                    DRAGON, RED_DRAGON, BLUE_DRAGON, BABY_BLUE_DRAGON, BLACK_DRAGON, KING_BLACK_DRAGON,
                    CHRONOZON, OTHAINIAN, DOOMION, HOLTHION, KOLODION_DEMON, NEZIKCHENED -> 20;
            case UNICORN, BLACK_UNICORN, IMP, GREY_WOLF, WHITE_WOLF, KARAMJA_WOLF, HELLHOUND, GUARD_DOG, BOUNCER, ROWDY_GUARD,
                    MERCENARY_CAPTAIN -> 50;
            case CHICKEN -> 150;
            default -> 100;
        };
    }

    private static final int UNICORN = 0;
    private static final int CHICKEN = 3;
    private static final int LESSER_DEMON = 22;
    private static final int IMP = 114;
    private static final int LESSER_DEMON_WMAZEKEY = 181;
    private static final int GREATER_DEMON = 184;
    private static final int DRAGON = 196;
    private static final int RED_DRAGON = 201;
    private static final int BLUE_DRAGON = 202;
    private static final int BABY_BLUE_DRAGON = 203;
    private static final int GREY_WOLF = 243;
    private static final int WHITE_WOLF = 248;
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
    private static final int MERCENARY_CAPTAIN = 669;
    private static final int ROWDY_GUARD = 716;
    private static final int KOLODION_DEMON = 760;
    private static final int NEZIKCHENED = 769;
    private static final int KARAMJA_WOLF = 775;

    private byte[] restoring(int i) {
        if (restoring[i] == null) {
            restoring[i] = new byte[] {-1, -1, -1, -1};
        }
        return restoring[i];
    }

    /** {@code normalizeLevel}: one level towards the maximum (StatRestorationEvent.java:143-162). */
    private void normalize(Npc n, int skill) {
        int cur = n.level[skill];
        int norm = n.maxLevel[skill];
        if (cur > norm) {
            cur--;
        } else if (cur < norm) {
            cur++;
        }
        n.level[skill] = cur;
        if (cur == norm) {
            if (skill == Npc.HITS) {
                restoringHits[n.index] = false;
            } else {
                restoring(n.index)[skill] = 0;
            }
        }
    }
}
