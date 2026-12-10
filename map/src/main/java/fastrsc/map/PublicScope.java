package fastrsc.map;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.gamedata.geometry.HiddenArea;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;

/**
 * What a viewer who has not logged in is sent. Nothing whose tile is in the {@link HiddenArea}, on any floor, nor
 * anything the feed flags as in the wilderness; no player who opted out and no invisible staff. Of a player its
 * position, floor, facing, look, worn items, whether it is fighting, its skull, its hit splats, its hits only as the
 * bar over its head shows them ({@link #barStep}) and only while the game's client draws that bar ({@link ScopedPool}),
 * and its action bubble (the item shown over its head as it mines, fishes and so on, which every player near it sees),
 * under an id of the public map's own ({@link PublicIds}), never its name, combat level, hits or max hits; of an NPC its
 * id, name, place, facing, hits and combat level;
 * of a ground item its id, place, amount and whether it is noted, and only of one every player sees
 * ({@link FeedWorld#PUBLIC_ITEM}): never a drop still its owner's alone, nor one the game never shows to others, and from
 * a feed that marks no item, none; of a live scenery or boundary ({@code objects}, {@code walls}: a fire, a stump, a
 * door opened) its id, place, name and direction, under the rule an NPC's row is. Over a player's or an NPC's head, the
 * line the feed marks as said for it ({@link FeedWorld#DIALOGUE}: an NPC's line, a player's side of a dialogue), never one typed in
 * public chat and never one that holds a player's name ({@link FeedWorld#NAMED}); a feed that marks no line shows none.
 * No chat at all, nor its history: no line typed in any channel, and dialogue only over heads. A teleport bubble only
 * where a row would be sent: never on a tile of the {@link HiddenArea}, nor one any of whose records gives away a player
 * the public is not sent (flagged in the wilderness, opted out or invisible, or standing in the hidden area); and
 * without its flags or that player's tile. Each live tick's time on the game thread, how late it started and what it
 * allocated, and the JVM's memory, but not the players online the feed counts with each tick. The world picker lists
 * each world's name and how many players it has: every player online, staff included, but for those gone invisible.
 */
public final class PublicScope implements ViewScope {

    /** The flags column's bits: in the wilderness, opted out, invisible staff. A row with any of them is not sent. */
    static final long HIDING_FLAGS = 1 | 2 | 4;

    private static final int X = FeedWorld.COLUMNS.indexOf("x");
    private static final int Z = FeedWorld.COLUMNS.indexOf("z");
    private static final int FLAGS = FeedWorld.COLUMNS.indexOf("flags");
    private static final int MSG = FeedWorld.COLUMNS.indexOf("msg");
    private static final int MSG_TICK = FeedWorld.COLUMNS.indexOf("msgTick");
    private static final int HP = FeedWorld.COLUMNS.indexOf("hp");
    private static final int MAX_HP = FeedWorld.COLUMNS.indexOf("maxHp");

    /**
     * The steps of the hits bar the game's client draws over a player's head: 30 px wide, the first
     * {@code hits * 30 / max} of them green.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6803">mudclient: healthCurrent * 30 / healthMax</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L2800-L2802">mudclient: the bar's 30 px</a>
     */
    static final int BAR_STEPS = 30;

    /** The columns each class is sent; every other column is null. */
    private static final Map<String, int[]> SENT = Map.of(
            "players",
                    columns(
                            "key",
                            "id",
                            "x",
                            "z",
                            "dir",
                            "inCombat",
                            "hp",
                            "appearance",
                            "skulled",
                            "dmg",
                            "dmgTick",
                            "msg",
                            "msgTick",
                            "bubble",
                            "bubbleTick",
                            "worn"),
            "npcs",
                    columns(
                            "key",
                            "id",
                            "x",
                            "z",
                            "name",
                            "dir",
                            "inCombat",
                            "hp",
                            "maxHp",
                            "combatLvl",
                            "dmg",
                            "dmgTick",
                            "msg",
                            "msgTick"),
            "ground", columns("key", "id", "x", "z", "group|amount", "noted"),
            "objects", columns("key", "id", "x", "z", "name", "dir"),
            "walls", columns("key", "id", "x", "z", "name", "dir"));

    @Override
    public @Nullable List<@Nullable Object> row(String cls, List<@Nullable Object> row) {
        return hidden(row) ? null : shown(cls, row);
    }

    /**
     * {@code row} as the public is sent a row of {@code cls} wherever it stands: its public columns, a player's hits as
     * the bar's steps ({@link #barStep}), a line over its head only when said for it; null for a class the public is
     * sent nothing of, and for a ground item not every player sees.
     */
    static @Nullable List<@Nullable Object> shown(String cls, List<@Nullable Object> row) {
        int[] sent = SENT.get(cls);
        if (sent == null || ("ground".equals(cls) && !seenByAll(row))) {
            return null;
        }
        Row in = row instanceof Row r ? r : Row.of(row);
        Row out = new Row(Row.WIDTH);
        for (int col : sent) {
            out.copyAt(in, col);
        }
        if (!said(in)) {
            out.clear(MSG);
            out.clear(MSG_TICK);
        }
        if ("players".equals(cls)) {
            long bar = barStep(in.num(HP, NO_BAR), in.num(MAX_HP, NO_BAR));
            if (bar == NO_BAR) {
                out.clear(HP);
            } else {
                out.setNum(HP, bar);
            }
        }
        return out;
    }

    /** No bar step: hits or max hits not known. */
    private static final long NO_BAR = Long.MIN_VALUE;

    /** {@link #barStep(Object, Object)} of numbers, {@link #NO_BAR} standing for none. */
    private static long barStep(long hits, long max) {
        if (hits == NO_BAR || max == NO_BAR || max <= 0) {
            return NO_BAR;
        }
        return Math.clamp(hits * BAR_STEPS / max, 0, BAR_STEPS);
    }

    /** {@code hits} of {@code max} as the bar shows them, 0 to {@link #BAR_STEPS}; null when either is not known. */
    static @Nullable Long barStep(@Nullable Object hits, @Nullable Object max) {
        if (!(hits instanceof Long h) || !(max instanceof Long m) || m <= 0) {
            return null;
        }
        return (long) Math.clamp(h * BAR_STEPS / m, 0, BAR_STEPS);
    }

    /** Whether a row holds its hits as the bar's steps ({@link #barStep}): its hits without its max hits. */
    static boolean barOnly(List<@Nullable Object> row) {
        if (row instanceof Row r) {
            return r.has(HP) && !r.has(MAX_HP);
        }
        return at(row, HP) != null && at(row, MAX_HP) == null;
    }

    /** Whether the row's line over its head was said for it and names no player: the only line the public is shown. */
    static boolean said(List<@Nullable Object> row) {
        long flags = flags(row);
        return (flags & (FeedWorld.DIALOGUE | FeedWorld.NAMED)) == FeedWorld.DIALOGUE;
    }

    /** Whether a ground item's row says every player sees it; a feed that does not say so has it private. */
    static boolean seenByAll(List<@Nullable Object> row) {
        long flags = flags(row);
        return (flags & FeedWorld.PUBLIC_ITEM) != 0;
    }

    /** Whether a row is not sent: flagged, in the hidden area, or without a place on the map to check. */
    static boolean hidden(List<@Nullable Object> row) {
        if (!placed(row)) {
            return true;
        }
        long flags = flags(row);
        if (row instanceof Row r) {
            return (flags & HIDING_FLAGS) != 0 || hiddenTile(r.num(X), r.num(Z));
        }
        return (flags & HIDING_FLAGS) != 0 || hiddenTile((Long) row.get(X), (Long) row.get(Z));
    }

    /** Whether a row stands on a tile of the map: its place two whole numbers, each 0 or more. */
    static boolean placed(List<@Nullable Object> row) {
        if (row instanceof Row r) {
            if (!r.has(X) || !r.has(Z)) {
                return false;
            }
            long x = r.num(X);
            long z = r.num(Z);
            return x >= 0 && x == (int) x && z >= 0 && z == (int) z;
        }
        return at(row, X) instanceof Long x
                && at(row, Z) instanceof Long z
                && x >= 0
                && x == x.intValue()
                && z >= 0
                && z == z.intValue();
    }

    /** Whether a row's flags hide it from the public wherever it stands: opted out, or invisible staff. */
    static boolean withheld(List<@Nullable Object> row) {
        long flags = flags(row);
        return (flags & (FeedWorld.OPTED_OUT | FeedWorld.HIDDEN_STAFF)) != 0;
    }

    /** Whether a row is a player gone invisible ({@code ::invisible}). */
    static boolean invisible(List<@Nullable Object> row) {
        return (flags(row) & FeedWorld.HIDDEN_STAFF) != 0;
    }

    /** The row's flags; 0 for none. */
    private static long flags(List<@Nullable Object> row) {
        if (row instanceof Row r) {
            return r.num(FLAGS, 0);
        }
        return at(row, FLAGS) instanceof Long f ? f : 0;
    }

    /** Whether the tile {@code x}, {@code z} is one the public is sent nothing on. */
    public static boolean hiddenTile(long x, long z) {
        return x < 0 || x != (int) x || z < 0 || z != (int) z || HiddenArea.hidden((int) x, (int) z);
    }

    @Override
    public WorldWire.@Nullable Bubble bubble(List<WorldWire.Bubble> records) {
        for (WorldWire.Bubble b : records) {
            if ((b.flags() & HIDING_FLAGS) != 0 || hiddenTile(b.x(), b.z()) || hiddenTile(b.aboutX(), b.aboutZ())) {
                return null;
            }
        }
        WorldWire.Bubble b = records.getFirst();
        return new WorldWire.Bubble(b.x(), b.z(), b.kind(), 0, b.x(), b.z());
    }

    @Override
    public List<WorldWire.TickTime> ticks(List<WorldWire.TickTime> ticks) {
        List<WorldWire.TickTime> out = new ArrayList<>(ticks.size());
        for (WorldWire.TickTime t : ticks) {
            out.add(new WorldWire.TickTime(t.tick(), t.micros(), t.lateMicros(), t.allocatedKib(), -1));
        }
        return out;
    }

    @Override
    public List<WorldWire.Memory> memory(List<WorldWire.Memory> memory) {
        List<WorldWire.Memory> out = new ArrayList<>(memory.size());
        for (WorldWire.Memory m : memory) {
            out.add(new WorldWire.Memory(
                    m.tick(), m.usedKib(), m.committedKib(), m.collections(), m.pausedMs(), m.lastPauseMs()));
        }
        return out;
    }

    /** No line: the public is shown dialogue over heads ({@link #row}) and nothing in a chat log. */
    @Override
    public boolean hears(ChatLine line, @Nullable List<@Nullable Object> sender) {
        return false;
    }

    @Override
    public boolean distant(ChatLine line) {
        return false;
    }

    @Override
    public ViewScope rows() {
        return this;
    }

    @Override
    public Map<String, Object> listing(FeedWorld world) {
        synchronized (world) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("world", world.number());
            o.put("name", world.name() != null ? world.name() : String.valueOf(world.number()));
            o.put("live", world.live());
            o.put("players", world.count("players", r -> !invisible(r)));
            // World-wide totals, the wilderness's included: a count places nothing.
            o.put("npcs", world.count("npcs"));
            o.put("ground", world.count("ground"));
            return o;
        }
    }

    @Override
    public boolean ownIds(String cls) {
        return "players".equals(cls);
    }

    @Override
    public boolean details(List<@Nullable Object> row) {
        return false;
    }

    private static @Nullable Object at(List<@Nullable Object> row, int col) {
        return col < row.size() ? row.get(col) : null;
    }

    private static int[] columns(String... names) {
        int[] out = new int[names.length];
        for (int i = 0; i < names.length; i++) {
            int col = FeedWorld.COLUMNS.indexOf(names[i]);
            if (col < 0) {
                throw new IllegalArgumentException("no column " + names[i]);
            }
            out[i] = col;
        }
        return out;
    }
}
