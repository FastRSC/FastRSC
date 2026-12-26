package fastrsc.server.view;

import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import java.util.Arrays;
import java.util.List;

/**
 * What a viewer's client draws over the mobs in its lists, and the chat lines waiting for room, so that no frame holds
 * more entries of a kind than the client's {@code ClientProfile.overheadSlots}, nor more projectiles in flight than its
 * {@code projectileSlots}. Game thread.
 * Deliberate deviations (design §2, U254, U255, U256, U261).
 *
 * <p>The client keeps a timer per mob for each kind, a health bar, an action bubble, a chat line, a projectile, set by the
 * update that shows it and counted down each logic cycle while the mob is in its lists, and each frame draws an entry for
 * each mob in them whose timer runs, the viewer's own among them. A mob that leaves the lists keeps what is left of its timers, and
 * the client keys its mobs by index, so whoever comes back under that index takes them up. So an entry here, by index,
 * holds the ticks its timer may still run: counted down each tick its mob is in view, held while it is out of view, live
 * only in view. A mob whose held entries find no room is not taken back into the view until they do. The viewer's own
 * takes one slot of each kind, always.
 */
final class Overheads {

    /** By index, the update a mark was last set in: a scratch of the update's, which grows to the index. */
    static final class Stamps {
        private long[] at = new long[64];

        long get(int k) {
            return k < at.length ? at[k] : 0;
        }

        void set(int k, long stamp) {
            if (k >= at.length) {
                at = Arrays.copyOf(at, Math.max(k + 1, at.length * 2));
            }
            at[k] = stamp;
        }
    }

    static final int BARS = 0;
    static final int BUBBLES = 1;
    static final int CHAT = 2;
    static final int PROJECTILES = 3;
    private static final int KINDS = 4;

    /**
     * Each kind's window in ticks: the client's timer, 200 logic cycles of 20 ms for a health bar, 150 for a bubble or a
     * chat line and 40 for a projectile, in 640 ms ticks rounded up, and three more for a client whose logic runs behind.
     */
    static final int[] WINDOW = {10, 8, 8, 5};

    /**
     * The slots of a health bar, of a chat line and of a projectile that only the pinned take: a bar of the viewer's own
     * fight, a line said to the viewer, a projectile aimed at it. More than the opponents a fight's three rounds before a
     * retreat let one viewer have in a bar's window.
     */
    static final int PINNED = 4;

    /** An entry's flag: its mob is in view, in the kind's live list. Below it, the ticks its timer may still run. */
    private static final int LIVE = 0x40;
    private static final int LEFT = 0x3F;

    /** By kind, each player's and each NPC's entry, by index. */
    private final byte[][] players = new byte[KINDS][0];
    private final byte[][] npcs = new byte[KINDS][0];
    /** By kind, the live entries' players' indices and NPCs. */
    private final int[][] livePlayers = new int[KINDS][0];
    private final int[] livePlayerCount = new int[KINDS];
    private final Npc[][] liveNpcs = new Npc[KINDS][0];
    /** By kind, each live NPC's index when its entry went live: an NPC that has left the world since has none. */
    private final int[][] liveNpcIndices = new int[KINDS][0];
    private final int[] liveNpcCount = new int[KINDS];
    private long playersTicked = Long.MIN_VALUE;
    private long npcsTicked = Long.MIN_VALUE;
    /** This tick's update of the players, or of the NPCs, is a further one: content's own, mid-tick. */
    private boolean playersAgain;
    private boolean npcsAgain;

    /** The chat lines waiting for room, oldest first: each one's speaker, its index then and its line. */
    private Mob[] waiting = new Mob[0];
    private int[] waitingIndex = new int[0];
    private Mob.ChatLine[] waitingLine = new Mob.ChatLine[0];
    private int waitingCount;

    /** The entries live of {@code kind}, the viewer's own not counted. */
    int live(int kind) {
        return livePlayerCount[kind] + liveNpcCount[kind];
    }

    /** The slots of {@code kind} the client of {@code profile} has. */
    static int slots(int kind, ClientProfile profile) {
        return kind == PROJECTILES ? profile.projectileSlots() : profile.overheadSlots();
    }

    /** The chat lines waiting. */
    int waiting() {
        return waitingCount;
    }

    /** Whether one more of {@code kind} fits {@code slots}, the viewer's own slot kept, and the pinned ones' unless pinned. */
    private boolean room(int kind, boolean pinned, int slots) {
        int reserve = pinned || kind == BUBBLES ? 0 : PINNED;
        return live(kind) < slots - 1 - reserve;
    }

    /** How many more of {@code kind} not pinned fit {@code slots}. */
    int room(int kind, int slots) {
        return Math.max(0, slots - 1 - (kind == BUBBLES ? 0 : PINNED) - live(kind));
    }

    /**
     * The tick's count down of the players' entries, once a tick, against {@code view} as this tick's update leaves it:
     * one in view loses a tick, one out of it is held.
     */
    void tickPlayers(LocalPlayers view, long tick) {
        playersAgain = tick == playersTicked;
        if (playersAgain) {
            return;
        }
        playersTicked = tick;
        for (int kind = 0; kind < KINDS; kind++) {
            int[] l = livePlayers[kind];
            byte[] e = players[kind];
            int w = 0;
            for (int i = 0, n = livePlayerCount[kind]; i < n; i++) {
                int k = l[i];
                int left = e[k] & LEFT;
                if (!view.holds(k)) {
                    e[k] = (byte) left;
                } else if (left > 1) {
                    e[k] = (byte) (LIVE | (left - 1));
                    l[w++] = k;
                } else {
                    e[k] = 0;
                }
            }
            livePlayerCount[kind] = w;
        }
    }

    /** {@link #tickPlayers} for the NPCs' entries. */
    void tickNpcs(LocalNpcs view, long tick) {
        npcsAgain = tick == npcsTicked;
        if (npcsAgain) {
            return;
        }
        npcsTicked = tick;
        for (int kind = 0; kind < KINDS; kind++) {
            Npc[] l = liveNpcs[kind];
            int[] at = liveNpcIndices[kind];
            byte[] e = npcs[kind];
            int w = 0;
            for (int i = 0, n = liveNpcCount[kind]; i < n; i++) {
                Npc npc = l[i];
                int k = at[i];
                int left = e[k] & LEFT;
                if (!view.contains(npc)) {
                    e[k] = (byte) left;
                } else if (left > 1) {
                    e[k] = (byte) (LIVE | (left - 1));
                    at[w] = k;
                    l[w++] = npc;
                } else {
                    e[k] = 0;
                }
            }
            Arrays.fill(l, w, liveNpcCount[kind], null);
            liveNpcCount[kind] = w;
        }
    }

    /**
     * Shows {@code kind} for the player of index {@code k}, in view: one live already is shown again, its window from now;
     * another takes a slot if there is one. Whether it is shown.
     */
    boolean showPlayer(int kind, int k, boolean pinned, int slots) {
        byte[] e = players[kind] = fit(players[kind], k);
        if ((e[k] & LIVE) == 0) {
            if (!room(kind, pinned, slots)) {
                return false;
            }
            livePlayer(kind, k);
        }
        e[k] = (byte) (LIVE | WINDOW[kind]);
        return true;
    }

    /** {@link #showPlayer} for an NPC. */
    boolean showNpc(int kind, Npc n, boolean pinned, int slots) {
        byte[] e = npcs[kind] = fit(npcs[kind], n.index);
        if ((e[n.index] & LIVE) == 0) {
            if (!room(kind, pinned, slots)) {
                return false;
            }
            liveNpc(kind, n);
        }
        e[n.index] = (byte) (LIVE | WINDOW[kind]);
        return true;
    }

    /** Whether {@code kind} of the player of index {@code k} is live. */
    boolean isLivePlayer(int kind, int k) {
        byte[] e = players[kind];
        return k < e.length && (e[k] & LIVE) != 0;
    }

    /** Whether {@code kind} of {@code n} is live. */
    boolean isLiveNpc(int kind, Npc n) {
        byte[] e = npcs[kind];
        return n.index < e.length && (e[n.index] & LIVE) != 0;
    }

    /**
     * Whether the player of index {@code k} may come into view: each of its held entries finds a slot of {@code profile}'s,
     * which it then takes, a bar of the viewer's fight ({@code fight}) a pinned one.
     */
    boolean mayAddPlayer(int k, boolean fight, ClientProfile profile) {
        for (int kind = 0; kind < KINDS; kind++) {
            byte[] e = players[kind];
            if (k < e.length && e[k] != 0 && (e[k] & LIVE) == 0 && !room(kind, fight && kind == BARS, slots(kind, profile))) {
                return false;
            }
        }
        for (int kind = 0; kind < KINDS; kind++) {
            byte[] e = players[kind];
            if (k < e.length && e[k] != 0 && (e[k] & LIVE) == 0) {
                e[k] |= LIVE;
                livePlayer(kind, k);
            }
        }
        return true;
    }

    /** {@link #mayAddPlayer} for an NPC. */
    boolean mayAddNpc(Npc n, boolean fight, ClientProfile profile) {
        int k = n.index;
        for (int kind = 0; kind < KINDS; kind++) {
            byte[] e = npcs[kind];
            if (k < e.length && e[k] != 0 && (e[k] & LIVE) == 0 && !room(kind, fight && kind == BARS, slots(kind, profile))) {
                return false;
            }
        }
        for (int kind = 0; kind < KINDS; kind++) {
            byte[] e = npcs[kind];
            if (k < e.length && e[k] != 0 && (e[k] & LIVE) == 0) {
                e[k] |= LIVE;
                liveNpc(kind, n);
            }
        }
        return true;
    }

    private void livePlayer(int kind, int k) {
        int n = livePlayerCount[kind];
        if (n == livePlayers[kind].length) {
            livePlayers[kind] = Arrays.copyOf(livePlayers[kind], Math.max(16, n * 2));
        }
        livePlayers[kind][n] = k;
        livePlayerCount[kind] = n + 1;
    }

    private void liveNpc(int kind, Npc npc) {
        int n = liveNpcCount[kind];
        if (n == liveNpcs[kind].length) {
            liveNpcs[kind] = Arrays.copyOf(liveNpcs[kind], Math.max(16, n * 2));
            liveNpcIndices[kind] = Arrays.copyOf(liveNpcIndices[kind], Math.max(16, n * 2));
        }
        liveNpcs[kind][n] = npc;
        liveNpcIndices[kind][n] = npc.index;
        liveNpcCount[kind] = n + 1;
    }

    private static byte[] fit(byte[] e, int k) {
        return k < e.length ? e : Arrays.copyOf(e, Math.max(k + 1, Math.max(64, e.length * 2)));
    }

    /**
     * The players' lines waiting that find a slot now, in their order, into {@code speakers} and {@code lines}, each
     * speaker's at most once ({@code shown} marks it with {@code stamp}); a waiting line's speaker no longer in {@code view}
     * has its line dropped. A speaker one of whose lines still waits is marked in {@code held}, so that its later ones
     * wait behind it.
     */
    void showWaitingPlayers(Player viewer, LocalPlayers view, int slots, List<Player> speakers, List<Mob.ChatLine> lines,
            Stamps shown, Stamps held, long stamp) {
        int w = 0;
        for (int i = 0, n = waitingCount; i < n; i++) {
            Mob s = waiting[i];
            int k = waitingIndex[i];
            Mob.ChatLine line = waitingLine[i];
            if (s instanceof Player q) {
                if (!view.contains(q, k)) {
                    continue;
                }
                if (shown.get(k) != stamp && held.get(k) != stamp && showPlayer(CHAT, k, line.recipient() == viewer, slots)) {
                    shown.set(k, stamp);
                    speakers.add(q);
                    lines.add(line);
                    continue;
                }
                held.set(k, stamp);
            }
            waiting[w] = s;
            waitingIndex[w] = k;
            waitingLine[w++] = line;
        }
        Arrays.fill(waiting, w, waitingCount, null);
        Arrays.fill(waitingLine, w, waitingCount, null);
        waitingCount = w;
    }

    /** {@link #showWaitingPlayers} for the NPCs' lines. */
    void showWaitingNpcs(Player viewer, LocalNpcs view, int slots, List<Npc> speakers, List<Mob.ChatLine> lines, Stamps shown,
            Stamps held, long stamp) {
        int w = 0;
        for (int i = 0, n = waitingCount; i < n; i++) {
            Mob s = waiting[i];
            int k = waitingIndex[i];
            Mob.ChatLine line = waitingLine[i];
            if (s instanceof Npc q) {
                if (!view.contains(q) || q.index != k) {
                    continue;
                }
                if (shown.get(k) != stamp && held.get(k) != stamp && showNpc(CHAT, q, line.recipient() == viewer, slots)) {
                    shown.set(k, stamp);
                    speakers.add(q);
                    lines.add(line);
                    continue;
                }
                held.set(k, stamp);
            }
            waiting[w] = s;
            waitingIndex[w] = k;
            waitingLine[w++] = line;
        }
        Arrays.fill(waiting, w, waitingCount, null);
        Arrays.fill(waitingLine, w, waitingCount, null);
        waitingCount = w;
    }

    /**
     * {@code s}'s {@code line}, its index {@code k}, waits at the end, unless a further update in the tick finds it waiting
     * already. A queue of {@code slots} lines drops its oldest for it.
     */
    void hold(Mob s, int k, Mob.ChatLine line, int slots) {
        if (s instanceof Npc ? npcsAgain : playersAgain) {
            for (int i = 0; i < waitingCount; i++) {
                if (waitingLine[i] == line && waiting[i] == s) {
                    return;
                }
            }
        }
        if (waitingCount == slots) {
            System.arraycopy(waiting, 1, waiting, 0, waitingCount - 1);
            System.arraycopy(waitingIndex, 1, waitingIndex, 0, waitingCount - 1);
            System.arraycopy(waitingLine, 1, waitingLine, 0, waitingCount - 1);
            waitingCount--;
        }
        if (waitingCount == waiting.length) {
            int grown = Math.min(slots, Math.max(8, waitingCount * 2));
            waiting = Arrays.copyOf(waiting, grown);
            waitingIndex = Arrays.copyOf(waitingIndex, grown);
            waitingLine = Arrays.copyOf(waitingLine, grown);
        }
        waiting[waitingCount] = s;
        waitingIndex[waitingCount] = k;
        waitingLine[waitingCount++] = line;
    }
}
