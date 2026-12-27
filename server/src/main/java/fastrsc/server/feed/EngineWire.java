package fastrsc.server.feed;

import fastrsc.server.net.EngineFrames;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The world feed's second encoding, for the hosted engine (docs/hosted-engine.md §6): each sample the recorder takes
 * ({@link FeedRecorder}) written as the WORLD section of the world's TICK frame. A sample gives a delta against the sample
 * before; a full one a snapshot as well, for the links that wait for one, its delta's gone things those it no longer
 * holds. The map's encoding ({@link FeedWire}) reads the same samples on the feed's thread; this one runs on the game
 * thread as the sample is handed over, so the section goes in the tick's own frame. It keeps what it last wrote of each
 * player, NPC, ground item and place, and writes only what changed. It reads the sample alone.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
public final class EngineWire {

    /** The section's kinds. */
    public static final int NONE = 0;
    public static final int DELTA = 1;
    public static final int SNAPSHOT = 2;

    /**
     * A player's or an NPC's parts: new at its index (every part but the events follows), its tile, sprite, state, hits,
     * last move; and this tick's events, which hold for its tick alone: its chat line, the damage it took.
     */
    static final int NEW = 1;
    static final int TILE = 2;
    static final int SPRITE = 4;
    static final int STATE = 8;
    static final int HITS = 16;
    static final int MOVE = 32;
    static final int LINE = 64;
    static final int DAMAGE = 128;
    static final int ALL = NEW | TILE | SPRITE | STATE | HITS | MOVE;

    /** A mob's state flags. */
    static final int IN_COMBAT = 1;
    static final int SKULLED = 2;
    /** A player made invisible ({@code invisible} in its cache), which those of a higher group do not see. */
    static final int INVISIBLE = 4;
    static final int TELEPORTING = 8;
    static final int RESPAWNING = 16;
    /** A player's: it took a step this tick; it shares its party's loot; it is not logged in. */
    static final int MOVED = 16;
    static final int SHARES_LOOT = 32;
    static final int LOGGED_OUT = 64;
    /**
     * A player's events of its tick, among its state flags, which carry them in a tick that has them whether its state
     * changed or not: its hits sent to those who see it apart from a hit (a party member's restore), its appearance sent
     * to those who hold it, its action bubble, its projectile: what puts it in its viewers' player updates.
     */
    static final int HITS_SHOWN = 128;
    static final int LOOK_SENT = 256;
    static final int BUBBLED = 512;
    static final int SHOT = 1024;

    /** A chat line's flags: muted, said by a plugin, said to a player or to an NPC (an index follows), from Tutorial Island. */
    static final int LINE_MUTED = 1;
    static final int LINE_PLUGIN = 2;
    static final int LINE_TO_PLAYER = 4;
    static final int LINE_TO_NPC = 8;
    static final int LINE_TUTORIAL = 16;

    /** A ground item's flags, each of {@link #OWNED} to {@link #PUBLIC_LATER} with its u64 after the item's fields. */
    static final int NOTED = 1;
    static final int OWNED = 2;
    static final int KILLER = 4;
    static final int KILLED_BY = 8;
    /** An owned one every player sees from the game time that follows; without it or {@link #OWNER_ONLY}, at once. */
    static final int PUBLIC_LATER = 16;
    /** Its id is only ever its owner's to see: members' on a free world, or untradable ({@code ViewUpdater.itemOwnerOnly}). */
    static final int OWNER_ONLY = 32;

    /** The chat kinds. */
    static final int CHAT_PUBLIC = 0;
    static final int CHAT_PRIVATE = 1;
    static final int CHAT_CLAN = 2;
    static final int CHAT_GLOBAL = 3;

    /**
     * A mob's fields as written: x, y, sprite, state (flags, and a player's group and iron man mode above them), hits
     * (packed), a player's party, its opponent, a player's appearance's bytes.
     */
    private static final int W = 8;

    /** What was last written of each player and NPC by index, of each ground item by key, and of each place. */
    private static final class Mobs {
        boolean[] has = new boolean[64];
        int[] last = new int[64 * W];
        long[] move = new long[64];
        int[] seen = new int[64];

        void fit(int i) {
            if (i >= has.length) {
                int n = Math.max(i + 1, has.length * 2);
                has = Arrays.copyOf(has, n);
                last = Arrays.copyOf(last, n * W);
                move = Arrays.copyOf(move, n);
                seen = Arrays.copyOf(seen, n);
            }
        }
    }

    private final Mobs players = new Mobs();
    private final Mobs npcs = new Mobs();
    /** By key: id, x, y, amount, flags, spawned, owner, killer, killed by, public from. */
    private final Map<Integer, long[]> items = new HashMap<>();
    /** By {@link #placeKey}: the object there now and the one booted there. */
    private final Map<Long, long[]> places = new HashMap<>();
    private int generation;

    private final EngineFrames.Out delta = new EngineFrames.Out(4096);
    private final EngineFrames.Out snapshot = new EngineFrames.Out(4096);
    /** A list's records while they are counted. */
    private final EngineFrames.Out rec = new EngineFrames.Out(4096);
    private boolean hasDelta;
    private boolean hasSnapshot;
    /** Whether the samples' chat is written: a bot on a link cares about it. */
    private boolean chat = true;
    private long lastTick = -1;
    private long samples;
    private long deltaBytes;
    private long snapshotBytes;
    private long nanos;
    private long lastNanos;

    /**
     * Whether the next samples' chat lines are written, or none: no link's bot cares about chat (the {@code CHAT} interest),
     * and the engine keeps none of them. A list of events alone, so it may stop and start between any two samples.
     */
    public void chat(boolean on) {
        chat = on;
    }

    /** Whether the last sample gave a delta, for the links holding the world as of the sample before. */
    public boolean hasDelta() {
        return hasDelta;
    }

    /** Whether the last sample gave a snapshot: a full one. */
    public boolean hasSnapshot() {
        return hasSnapshot;
    }

    /** Appends the last sample's delta to {@code o}. */
    public void appendDelta(EngineFrames.Out o) {
        delta.appendTo(o);
    }

    /** Appends the last sample's snapshot to {@code o}. */
    public void appendSnapshot(EngineFrames.Out o) {
        snapshot.appendTo(o);
    }

    /** The sections are sent: the next tick has none until a sample comes. */
    public void sent() {
        hasDelta = false;
        hasSnapshot = false;
    }

    /** Samples written, their deltas' and snapshots' bytes, and their time on the game thread in ns, since the start. */
    public long samples() {
        return samples;
    }

    public long deltaBytes() {
        return deltaBytes;
    }

    public long snapshotBytes() {
        return snapshotBytes;
    }

    public long nanos() {
        return nanos;
    }

    /** The last sample's time on the game thread, in ns. */
    public long lastNanos() {
        return lastNanos;
    }

    /** Sample {@code t}, just filled: its delta, unless no sample came before it, and for a full sample its snapshot. */
    void sample(FeedTick t) {
        long t0 = System.nanoTime();
        hasDelta = false;
        hasSnapshot = false;
        if (!t.full && lastTick < 0) {
            // Nothing to build on: a link's wait for a snapshot has the recorder's next sample full.
            return;
        }
        generation++;
        EngineFrames.Out o = delta;
        o.reset();
        o.u8(DELTA).u32(lastTick & 0xFFFFFFFFL).u64(t.gameTime);
        players(o, t);
        npcs(o, t);
        ground(o, t);
        scenery(o, t);
        chat(o, t);
        projectiles(o, t);
        hasDelta = lastTick >= 0;
        if (t.full) {
            snapshot(t);
            hasSnapshot = true;
            snapshotBytes += snapshot.size();
        }
        if (hasDelta) {
            deltaBytes += delta.size();
        }
        lastTick = t.tick;
        samples++;
        lastNanos = System.nanoTime() - t0;
        nanos += lastNanos;
    }

    /** A sample failed: nothing of it is sent, and the next is full. */
    void failed() {
        hasDelta = false;
        hasSnapshot = false;
        lastTick = -1;
    }

    // ---- a sample's rows, as written ----

    private static int playerFlags(int bits) {
        return ((bits & FeedTick.IN_COMBAT) != 0 ? IN_COMBAT : 0) | ((bits & FeedTick.SKULLED) != 0 ? SKULLED : 0)
                | ((bits & FeedTick.HIDDEN) != 0 ? INVISIBLE : 0) | ((bits & FeedTick.TELEPORTING) != 0 ? TELEPORTING : 0)
                | ((bits & FeedTick.MOVED) != 0 ? MOVED : 0) | ((bits & FeedTick.SHARES_LOOT) != 0 ? SHARES_LOOT : 0)
                | ((bits & FeedTick.LOGGED_OUT) != 0 ? LOGGED_OUT : 0);
    }

    /** A player's events among its state flags, of {@link FeedTick#P_BITS}'. */
    private static int playerEvents(int bits) {
        return ((bits & FeedTick.HITS_SHOWN) != 0 ? HITS_SHOWN : 0) | ((bits & FeedTick.LOOK_SENT) != 0 ? LOOK_SENT : 0)
                | ((bits & FeedTick.BUBBLED) != 0 ? BUBBLED : 0) | ((bits & FeedTick.SHOT) != 0 ? SHOT : 0);
    }

    /** A chat line's flags as written, of {@link FeedTick#P_LINE}'s; -1 for no line. */
    private static int lineFlags(int bits) {
        if ((bits & FeedTick.LINE) == 0) {
            return -1;
        }
        return ((bits & FeedTick.LINE_MUTED) != 0 ? LINE_MUTED : 0) | ((bits & FeedTick.LINE_PLUGIN) != 0 ? LINE_PLUGIN : 0)
                | ((bits & FeedTick.LINE_TO_PLAYER) != 0 ? LINE_TO_PLAYER : 0) | ((bits & FeedTick.LINE_TO_NPC) != 0 ? LINE_TO_NPC : 0)
                | ((bits & FeedTick.LINE_TUTORIAL) != 0 ? LINE_TUTORIAL : 0);
    }

    /** The events of a mob's row: {@link #LINE} and {@link #DAMAGE} as it has them. */
    private static int events(int lineBits, int damage) {
        return ((lineBits & FeedTick.LINE) != 0 ? LINE : 0) | (damage != fastrsc.server.model.Mob.NO_DAMAGE ? DAMAGE : 0);
    }

    private static void line(EngineFrames.Out out, int bits, int to, Object text) {
        int flags = lineFlags(bits);
        out.u8(flags);
        if ((flags & (LINE_TO_PLAYER | LINE_TO_NPC)) != 0) {
            out.u16(to);
        }
        out.str(text(text));
    }

    private static int npcFlags(int bits) {
        return ((bits & FeedTick.IN_COMBAT) != 0 ? IN_COMBAT : 0) | ((bits & FeedTick.TELEPORTING) != 0 ? TELEPORTING : 0)
                | ((bits & FeedTick.RESPAWNING) != 0 ? RESPAWNING : 0);
    }

    /** Player {@code k} of the sample as {@link Mobs#last} holds it, into {@code f}. */
    private static void player(FeedTick t, int k, int[] f) {
        int o = k * FeedTick.PLAYER;
        int[] r = t.player;
        int combat = r[o + FeedTick.P_COMBAT];
        f[0] = r[o + FeedTick.P_X];
        f[1] = r[o + FeedTick.P_Y];
        f[2] = r[o + FeedTick.P_SPRITE];
        f[3] = playerFlags(r[o + FeedTick.P_BITS]) | (r[o + FeedTick.P_GROUP] & 0xFF) << 8 | u8(r[o + FeedTick.P_IRON_MAN]) << 16;
        f[4] = u8(r[o + FeedTick.P_HITS]) | u8(r[o + FeedTick.P_MAX_HITS]) << 8 | (combat < 0 ? 255 : u8(combat)) << 16;
        f[5] = r[o + FeedTick.P_PARTY];
        f[6] = r[o + FeedTick.P_OPPONENT];
        f[7] = r[o + FeedTick.P_LOOK_BYTES];
    }

    private static void npc(FeedTick t, int k, int[] f) {
        int o = k * FeedTick.NPC;
        int[] r = t.npc;
        f[0] = r[o + FeedTick.N_X];
        f[1] = r[o + FeedTick.N_Y];
        f[2] = r[o + FeedTick.N_SPRITE];
        f[3] = npcFlags(r[o + FeedTick.N_BITS]);
        f[4] = u8(r[o + FeedTick.N_HITS]) | u8(r[o + FeedTick.N_MAX_HITS]) << 8;
        f[5] = 0;
        f[6] = r[o + FeedTick.N_OPPONENT];
        f[7] = 0;
    }

    private final int[] f = new int[W];

    private void writePlayer(EngineFrames.Out out, FeedTick t, int k, int index, int parts, long move) {
        out.u16(index).u8(parts);
        if ((parts & NEW) != 0) {
            out.u64(t.playerLong[k * FeedTick.PLAYER_LONGS + FeedTick.PL_HASH]);
            Object name = t.playerRefs[k * FeedTick.PLAYER_REFS];
            out.str(name == null ? "" : (String) name);
        }
        tile(out, parts);
        if ((parts & STATE) != 0) {
            int events = playerEvents(t.player[k * FeedTick.PLAYER + FeedTick.P_BITS]);
            out.var((f[3] & 0xFF) | events).u8(f[3] >>> 8 & 0xFF).u8(f[3] >>> 16).var(f[5] & 0xFFFFFFFFL).var(f[6]).u16(f[7]);
        }
        if ((parts & HITS) != 0) {
            out.u8(f[4] & 0xFF).u8(f[4] >>> 8 & 0xFF).u8(f[4] >>> 16);
        }
        if ((parts & MOVE) != 0) {
            out.var(move);
        }
        int[] r = t.player;
        int o = k * FeedTick.PLAYER;
        if ((parts & LINE) != 0) {
            line(out, r[o + FeedTick.P_LINE], r[o + FeedTick.P_LINE_TO], t.playerRefs[k * FeedTick.PLAYER_REFS + 2]);
        }
        if ((parts & DAMAGE) != 0) {
            out.u8(u8(r[o + FeedTick.P_DAMAGE]));
        }
    }

    private void writeNpc(EngineFrames.Out out, FeedTick t, int k, int index, int parts, long move) {
        out.u16(index).u8(parts);
        if ((parts & NEW) != 0) {
            out.u16(t.npc[k * FeedTick.NPC + FeedTick.N_ID]);
        }
        tile(out, parts);
        if ((parts & STATE) != 0) {
            out.u8(f[3]).var(f[6]);
        }
        if ((parts & HITS) != 0) {
            out.u8(f[4] & 0xFF).u8(f[4] >>> 8);
        }
        if ((parts & MOVE) != 0) {
            out.var(move);
        }
        int[] r = t.npc;
        int o = k * FeedTick.NPC;
        if ((parts & LINE) != 0) {
            line(out, r[o + FeedTick.N_LINE], r[o + FeedTick.N_LINE_TO], t.npcRefs[k * FeedTick.NPC_REFS + 1]);
        }
        if ((parts & DAMAGE) != 0) {
            out.u8(u8(r[o + FeedTick.N_DAMAGE]));
        }
    }

    private void tile(EngineFrames.Out out, int parts) {
        if ((parts & TILE) != 0) {
            out.u16(f[0]).u16(f[1]);
        }
        if ((parts & SPRITE) != 0) {
            out.u8(f[2]);
        }
    }

    /** The parts of a mob at {@code i} that differ from what was last written of it, its fields in {@link #f}. */
    private int parts(Mobs m, int i, boolean fresh, long move) {
        if (!m.has[i] || fresh) {
            return ALL;
        }
        int b = i * W;
        int[] l = m.last;
        return (l[b] != f[0] || l[b + 1] != f[1] ? TILE : 0) | (l[b + 2] != f[2] ? SPRITE : 0)
                | (l[b + 3] != f[3] || l[b + 5] != f[5] || l[b + 6] != f[6] || l[b + 7] != f[7] ? STATE : 0) | (l[b + 4] != f[4] ? HITS : 0) | (m.move[i] != move ? MOVE : 0);
    }

    private void keep(Mobs m, int i, long move) {
        m.has[i] = true;
        System.arraycopy(f, 0, m.last, i * W, W);
        m.move[i] = move;
    }

    /**
     * The gone of a delta: those {@code gone} names that were written, and from a full sample those it lacks, its
     * {@code n} rows of {@code stride} keeping their indices at {@code at}; no longer written.
     */
    private void gone(EngineFrames.Out out, Mobs m, int[] gone, int count, boolean full, int[] rows, int stride, int at, int n) {
        for (int k = 0; k < n; k++) {
            int i = rows[k * stride + at];
            m.fit(i);
            m.seen[i] = generation;
        }
        List<Integer> out2 = new ArrayList<>();
        for (int k = 0; k < count; k++) {
            int i = gone[k];
            if (i < m.has.length && m.has[i]) {
                m.has[i] = false;
                out2.add(i);
            }
        }
        if (full) {
            for (int i = 0; i < m.has.length; i++) {
                if (m.has[i] && m.seen[i] != generation) {
                    m.has[i] = false;
                    out2.add(i);
                }
            }
        }
        out.var(out2.size());
        for (int i : out2) {
            out.u16(i);
        }
    }

    private void players(EngineFrames.Out o, FeedTick t) {
        gone(o, players, t.playerGone, t.playersGone, t.full, t.player, FeedTick.PLAYER, FeedTick.P_INDEX, t.players);
        rec.reset();
        int n = 0;
        for (int k = 0; k < t.players; k++) {
            int i = t.player[k * FeedTick.PLAYER + FeedTick.P_INDEX];
            player(t, k, f);
            long move = t.playerLong[k * FeedTick.PLAYER_LONGS + FeedTick.PL_MOVE];
            int o2 = k * FeedTick.PLAYER;
            int parts = parts(players, i, (t.player[o2 + FeedTick.P_BITS] & FeedTick.NEW) != 0, move)
                    | events(t.player[o2 + FeedTick.P_LINE], t.player[o2 + FeedTick.P_DAMAGE])
                    | (playerEvents(t.player[o2 + FeedTick.P_BITS]) != 0 ? STATE : 0);
            if (parts != 0) {
                writePlayer(rec, t, k, i, parts, (parts & NEW) != 0 ? move : move - players.move[i]);
                keep(players, i, move);
                n++;
            }
        }
        o.var(n);
        rec.appendTo(o);
    }

    private void npcs(EngineFrames.Out o, FeedTick t) {
        gone(o, npcs, t.npcGone, t.npcsGone, t.full, t.npc, FeedTick.NPC, FeedTick.N_INDEX, t.npcs);
        rec.reset();
        int n = 0;
        for (int k = 0; k < t.npcs; k++) {
            int i = t.npc[k * FeedTick.NPC + FeedTick.N_INDEX];
            npc(t, k, f);
            long move = t.npcLong[k * FeedTick.NPC_LONGS];
            int o2 = k * FeedTick.NPC;
            int parts = parts(npcs, i, (t.npc[o2 + FeedTick.N_BITS] & FeedTick.NEW) != 0, move)
                    | events(t.npc[o2 + FeedTick.N_LINE], t.npc[o2 + FeedTick.N_DAMAGE]);
            if (parts != 0) {
                writeNpc(rec, t, k, i, parts, (parts & NEW) != 0 ? move : move - npcs.move[i]);
                keep(npcs, i, move);
                n++;
            }
        }
        o.var(n);
        rec.appendTo(o);
    }

    /** Item {@code k} of the sample as {@link #items} holds it. */
    private static long[] item(FeedTick t, int k) {
        int o = k * FeedTick.ITEM;
        int lo = k * FeedTick.ITEM_LONGS;
        int[] r = t.item;
        long[] l = t.itemLong;
        long owner = l[lo + FeedTick.GL_OWNER];
        long killer = l[lo + FeedTick.GL_KILLER];
        long killedBy = l[lo + FeedTick.GL_KILLED_BY];
        long from = l[lo + FeedTick.GL_PUBLIC_FROM];
        int flags = (r[o + FeedTick.G_NOTED] != 0 ? NOTED : 0) | (owner != 0 ? OWNED : 0) | (killer != -1 ? KILLER : 0)
                | (killedBy != -1 ? KILLED_BY : 0) | (r[o + FeedTick.G_OWNER_ONLY] != 0 ? OWNER_ONLY : 0)
                | (from == Long.MAX_VALUE || from == Long.MIN_VALUE ? 0 : PUBLIC_LATER);
        return new long[] {r[o + FeedTick.G_ID], r[o + FeedTick.G_X], r[o + FeedTick.G_Y], r[o + FeedTick.G_AMOUNT] & 0xFFFFFFFFL,
                flags, l[lo + FeedTick.GL_SPAWNED], owner, killer, killedBy, from};
    }

    private static void writeItem(EngineFrames.Out out, int key, long[] g) {
        int flags = (int) g[4];
        out.var(key & 0xFFFFFFFFL).u16((int) g[0]).u16((int) g[1]).u16((int) g[2]).u32(g[3]).u8(flags).u64(g[5]);
        if ((flags & OWNED) != 0) {
            out.u64(g[6]);
        }
        if ((flags & KILLER) != 0) {
            out.u64(g[7]);
        }
        if ((flags & KILLED_BY) != 0) {
            out.u64(g[8]);
        }
        if ((flags & PUBLIC_LATER) != 0) {
            out.u64(g[9]);
        }
    }

    private void ground(EngineFrames.Out o, FeedTick t) {
        List<Integer> gone = new ArrayList<>();
        for (int k = 0; k < t.itemsGone; k++) {
            if (items.remove(t.itemGone[k]) != null) {
                gone.add(t.itemGone[k]);
            }
        }
        if (t.full) {
            Set<Integer> held = new HashSet<>();
            for (int k = 0; k < t.items; k++) {
                held.add(t.item[k * FeedTick.ITEM + FeedTick.G_KEY]);
            }
            List<Integer> lacked = new ArrayList<>();
            for (Integer key : items.keySet()) {
                if (!held.contains(key)) {
                    lacked.add(key);
                }
            }
            lacked.sort(null);
            for (Integer key : lacked) {
                items.remove(key);
                gone.add(key);
            }
        }
        o.var(gone.size());
        for (int key : gone) {
            o.var(key & 0xFFFFFFFFL);
        }
        rec.reset();
        int n = 0;
        for (int k = 0; k < t.items; k++) {
            int key = t.item[k * FeedTick.ITEM + FeedTick.G_KEY];
            long[] g = item(t, k);
            if (!Arrays.equals(items.put(key, g), g)) {
                writeItem(rec, key, g);
                n++;
            }
        }
        o.var(n);
        rec.appendTo(o);
    }

    private static long placeKey(int kind, int x, int y, int side) {
        return (long) kind << 40 | (long) side << 32 | (long) (x & 0xFFFF) << 16 | (y & 0xFFFF);
    }

    private static void writePlace(EngineFrames.Out out, long key, long now, long baked) {
        out.u8((int) (key >>> 40)).u16((int) (key >>> 16 & 0xFFFF)).u16((int) (key & 0xFFFF)).u8((int) (key >>> 32 & 0xFF))
                .u32(now & 0xFFFFFFFFL).u32(baked & 0xFFFFFFFFL);
    }

    private void scenery(EngineFrames.Out o, FeedTick t) {
        int[] r = t.scenery;
        rec.reset();
        int n = 0;
        Set<Long> held = t.full ? new HashSet<>() : null;
        for (int k = 0; k < t.sceneries; k++) {
            int b = k * FeedTick.SCENERY;
            long key = placeKey(r[b + FeedTick.S_KIND], r[b + FeedTick.S_X], r[b + FeedTick.S_Y], r[b + FeedTick.S_SIDE]);
            long now = r[b + FeedTick.S_NOW];
            long baked = r[b + FeedTick.S_BAKED];
            long[] was = now == baked ? places.remove(key) : places.put(key, new long[] {now, baked});
            if (held != null) {
                held.add(key);
            }
            if (was == null ? now != baked : was[0] != now || was[1] != baked) {
                writePlace(rec, key, now, baked);
                n++;
            }
        }
        if (held != null) {
            List<Long> lacked = new ArrayList<>();
            for (Long key : places.keySet()) {
                if (!held.contains(key)) {
                    lacked.add(key);
                }
            }
            lacked.sort(null);
            for (Long key : lacked) {
                long[] was = places.remove(key);
                writePlace(rec, key, was[1], was[1]);
                n++;
            }
        }
        o.var(n);
        rec.appendTo(o);
    }

    private void chat(EngineFrames.Out o, FeedTick t) {
        int chats = chat ? t.chats : 0;
        o.var(chats);
        for (int c = 0; c < chats; c++) {
            int b = c * FeedTick.CHAT_REFS;
            String kind = (String) t.chat[b];
            int code = switch (kind) {
                case FeedTick.PRIVATE -> CHAT_PRIVATE;
                case FeedTick.CLAN -> CHAT_CLAN;
                case FeedTick.GLOBAL -> CHAT_GLOBAL;
                default -> CHAT_PUBLIC;
            };
            int from = t.chatFrom[c];
            o.u8(code).u16(from < 0 ? 0xFFFF : from).str(text(t.chat[b + 1])).str(text(t.chat[b + 2])).str(text(t.chat[b + 3]));
        }
    }

    /** Full sample {@code t} whole, as {@link #sample}'s delta of it has left what was written. */
    private void snapshot(FeedTick t) {
        EngineFrames.Out o = snapshot;
        o.reset();
        o.u8(SNAPSHOT).u32(0).u64(t.gameTime);
        o.var(0).var(t.players);
        for (int k = 0; k < t.players; k++) {
            player(t, k, f);
            int b = k * FeedTick.PLAYER;
            writePlayer(o, t, k, t.player[b + FeedTick.P_INDEX], ALL | events(t.player[b + FeedTick.P_LINE], t.player[b + FeedTick.P_DAMAGE]),
                    t.playerLong[k * FeedTick.PLAYER_LONGS + FeedTick.PL_MOVE]);
        }
        o.var(0).var(t.npcs);
        for (int k = 0; k < t.npcs; k++) {
            npc(t, k, f);
            int b = k * FeedTick.NPC;
            writeNpc(o, t, k, t.npc[b + FeedTick.N_INDEX], ALL | events(t.npc[b + FeedTick.N_LINE], t.npc[b + FeedTick.N_DAMAGE]),
                    t.npcLong[k * FeedTick.NPC_LONGS]);
        }
        o.var(0).var(t.items);
        for (int k = 0; k < t.items; k++) {
            writeItem(o, t.item[k * FeedTick.ITEM + FeedTick.G_KEY], item(t, k));
        }
        int[] r = t.scenery;
        int n = 0;
        rec.reset();
        for (int k = 0; k < t.sceneries; k++) {
            int b = k * FeedTick.SCENERY;
            if (r[b + FeedTick.S_NOW] != r[b + FeedTick.S_BAKED]) {
                writePlace(rec, placeKey(r[b + FeedTick.S_KIND], r[b + FeedTick.S_X], r[b + FeedTick.S_Y], r[b + FeedTick.S_SIDE]),
                        r[b + FeedTick.S_NOW], r[b + FeedTick.S_BAKED]);
                n++;
            }
        }
        o.var(n);
        rec.appendTo(o);
        chat(o, t);
        projectiles(o, t);
    }

    /** The tick's projectiles whose caster and victim are both in the world: each its kinds, caster and victim. */
    private static void projectiles(EngineFrames.Out o, FeedTick t) {
        o.var(t.projectiles);
        for (int k = 0; k < t.projectiles; k++) {
            int b = k * FeedTick.PROJECTILE;
            o.u8(t.projectile[b + FeedTick.R_KINDS]).u16(t.projectile[b + FeedTick.R_FROM]).u16(t.projectile[b + FeedTick.R_TO]);
        }
    }

    private static String text(Object s) {
        return s == null ? "" : (String) s;
    }

    private static int u8(int v) {
        return Math.max(0, Math.min(255, v));
    }
}
