package fastrsc.server.player;

import fastrsc.server.event.GameEvent;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;

/**
 * A player's {@code StatRestorationEvent} (reference event/rsc/impl/StatRestorationEvent.java), every
 * tick: a stat away from its maximum moves one level towards it once 100 ticks have passed since the
 * last restoration, hits on a cycle of its own that comes round every 101 ticks from the login; a stat back to normal
 * says so. Rapid restore halves the
 * stats' cycle and rapid heal the hits' (StatRestorationEvent.java:59-99).
 */
public final class PlayerStatRestore extends GameEvent {

    /** {@code Skill.PRAYER}. */
    private static final int PRAYER = 5;
    /** {@code Prayers.RAPID_RESTORE} and {@code RAPID_HEAL} (Prayers.java:7). */
    private static final int RAPID_RESTORE = 6;
    private static final int RAPID_HEAL = 7;

    /**
     * {@code restoringStats}, a {@code HashMap<Integer, Integer>}, by skill: whether each is in it, its value, and when it
     * went in. The map iterates by bucket ({@code key & (capacity - 1)}), then by insertion within a bucket; the table
     * grows from 16 to 32 buckets past twelve entries and never shrinks.
     */
    private final boolean[] restoring;
    private final int[] value;
    private final long[] since;
    private int size;
    private int capacity = 16;
    private long sequence;
    /** The skills in the map's order, for a pass that restores. */
    private final int[] order;
    private boolean restoringHits;
    private long lastStatRestoration;
    private long lastHitRestoration;

    private final GameWorld world;
    private final SkillTable skills;

    PlayerStatRestore(GameWorld world, Player owner, SkillTable skills) {
        super(owner, "StatRestorationEvent", Dedup.ALLOW_MULTIPLE, 1);
        this.world = world;
        this.skills = skills;
        this.restoring = new boolean[skills.count()];
        this.value = new int[skills.count()];
        this.since = new long[skills.count()];
        this.order = new int[skills.count()];
        lastStatRestoration = world.gameTime();
        lastHitRestoration = world.gameTime();
    }

    private void put(int skill, int v) {
        value[skill] = v;
        if (restoring[skill]) {
            return;
        }
        restoring[skill] = true;
        since[skill] = sequence++;
        if (++size > capacity * 3 / 4) {
            capacity *= 2;
        }
    }

    private void remove(int skill) {
        restoring[skill] = false;
        size--;
    }

    @Override
    protected void run() {
        Player p = player();
        if (p.removed) {
            stop();
            return;
        }
        boolean lacksPrayers = world.config.retro().lacksPrayers();
        for (int skill = 0; skill < skills.count(); skill++) {
            if (skill == PRAYER && !lacksPrayers) {
                continue;
            }
            boolean away = p.level[skill] != p.maxLevel[skill];
            if (skill == SkillTable.HITS) {
                if (!restoringHits && away) {
                    restoringHits = true;
                }
            } else if (away && !restoring[skill]) {
                put(skill, 1);
            }
        }
        long now = world.gameTime();
        boolean restoredHits = false;
        boolean restoredStats = false;
        long hitsDelay = (p.prayers[RAPID_HEAL] ? 50L : 100L) * world.gameTick;
        // The hits cycle comes round whether or not hits are restoring, so it keeps the phase it had from the login, a
        // deliberate deviation (design §2, U201). Upstream's moves only when a point is restored (:68, :113-115), so
        // the first hit after a stretch at full is given a point back on the next tick.
        boolean hitsCycle = now - lastHitRestoration > hitsDelay;
        if (restoringHits && hitsCycle) {
            normalize(p, SkillTable.HITS);
            restoredHits = true;
            // A party member's hits shown to those who see it, and the party list to its members (StatRestorationEvent.java:71-78).
            if (p.party != null) {
                p.hpUpdate = p.index;
                if (world.config.party().wantParties()) {
                    Parties.update(world, p);
                }
            }
        }
        long delay = (p.prayers[RAPID_RESTORE] ? 50L : 100L) * world.gameTick;
        // The test stands for the whole pass: nothing in it moves the time or the last restoration.
        if (size > 0 && now - lastStatRestoration > delay) {
            int n = 0;
            int mask = capacity - 1;
            for (int skill = 0; skill < restoring.length; skill++) {
                if (!restoring[skill]) {
                    continue;
                }
                int at = n++;
                while (at > 0 && before(skill, order[at - 1], mask)) {
                    order[at] = order[at - 1];
                    at--;
                }
                order[at] = skill;
            }
            for (int i = 0; i < n; i++) {
                int skill = order[i];
                normalize(p, skill);
                restoredStats = true;
                if (value[skill] == 0) {
                    remove(skill);
                    Items.message(p, "Your " + skills.shortNames().get(skill).toLowerCase() + " ability has returned to normal.");
                }
            }
        }
        if (hitsCycle) {
            lastHitRestoration = now;
        }
        if (restoredStats) {
            lastStatRestoration = now;
        }
        // A client without single stat updates is sent every stat once for a pass that restored any
        // (StatRestorationEvent.java:119-121).
        if (!p.profile.skillUpdatePacket() && (restoredHits || restoredStats)) {
            Experience.sendStats(world, p);
        }
    }

    /**
     * {@code normalizeLevel}: one level towards the maximum, sent to a client that takes a single stat update
     * (StatRestorationEvent.java:56, ClientLimitations.java:181-183). Upstream's prayer points follow prayer (:130-151), which
     * only a world without prayers restores, where nothing drains them.
     */
    private void normalize(Player p, int skill) {
        int cur = p.level[skill];
        int norm = p.maxLevel[skill];
        if (cur != norm) {
            cur += cur > norm ? -1 : 1;
            p.level[skill] = Math.max(cur, 0);
            if (p.profile.skillUpdatePacket()) {
                p.send(new Outbound.Stat(skill, p.level[skill], p.maxLevel[skill], p.xp[skill]));
            }
        }
        if (cur == norm) {
            if (skill == SkillTable.HITS) {
                restoringHits = false;
            } else {
                put(skill, 0);
            }
        }
    }

    /** Whether skill {@code a} comes before {@code b} in the map's order: by bucket, then by when it went in. */
    private boolean before(int a, int b, int mask) {
        int ba = a & mask;
        int bb = b & mask;
        return ba < bb || ba == bb && since[a] < since[b];
    }

    /** {@code tryResyncStat}: the stat cycle starts over while nothing is restoring (StatRestorationEvent.java:179-183). */
    public void tryResyncStat() {
        if (size == 0) {
            lastStatRestoration = world.gameTime();
        }
    }
}
