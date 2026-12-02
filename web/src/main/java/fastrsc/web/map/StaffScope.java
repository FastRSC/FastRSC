package fastrsc.web.map;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;

/**
 * What a staff member of group {@code group} is sent: {@link ViewScope#EVERYTHING} but for what the group's capabilities
 * ({@code fastrsc.server.staff.StaffRules}, the reads a session holds: {@link StaffLogins.Reads}) keep from it.
 *
 * <ul>
 *   <li>Invisible staff of a senior group (a lower number) are hidden, as the game hides them from a junior one
 *       ({@code isInvisibleTo}, Player.java:3683-3685, {@code hasHigherRankThan}, :3666-3677): their rows, each public
 *       line one of them said while invisible, their part in the world picker's count, and the online count of each
 *       tick. A teleport bubble's records name no group, so below the most senior group a record of any invisible staff
 *       member is left out.
 *   <li>Public, global and clan lines only with {@code chat} ({@code logs_chat}), and without it no typed line over a
 *       head, only one said for it ({@link PublicScope#said}); private lines only with {@code pms} ({@code see_private}).
 *   <li>A player's inventory and bank ({@link #details}) only with {@code details} ({@code character}).
 * </ul>
 *
 * Its rows depend on nothing but themselves, so every staff member of one group and one set of reads shares one
 * audience: two such scopes are equal.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/entity/player/Player.java#L3666-L3685">Player.hasHigherRankThan, isInvisibleTo</a>
 */
record StaffScope(int group, boolean chat, boolean pms, boolean details) implements ViewScope {

    /** The most senior group, which no invisible staff member is hidden from ({@code Group.OWNER}). */
    static final int OWNER = 0;

    private static final int GROUP = FeedWorld.COLUMNS.indexOf("group|amount");
    private static final int MSG = FeedWorld.COLUMNS.indexOf("msg");
    private static final int MSG_TICK = FeedWorld.COLUMNS.indexOf("msgTick");

    /**
     * The scope of a staff member of {@code group} holding {@code reads}: {@link ViewScope#EVERYTHING} itself when
     * nothing is kept from it.
     */
    static ViewScope of(int group, StaffLogins.Reads reads) {
        return group <= OWNER && reads.chat() && reads.pms() && reads.details()
                ? EVERYTHING
                : new StaffScope(group, reads.chat(), reads.pms(), reads.details());
    }

    /** Whether the player of a {@code players} row is invisible staff the group may not see. */
    boolean hides(List<@Nullable Object> row) {
        long flags = row.size() > WorldWire.FLAGS && row.get(WorldWire.FLAGS) instanceof Long f ? f : 0;
        if ((flags & FeedWorld.HIDDEN_STAFF) == 0) {
            return false;
        }
        // A row that names no group is taken for the most senior's.
        long theirs = GROUP < row.size() && row.get(GROUP) instanceof Long g ? g : OWNER;
        return theirs < group;
    }

    @Override
    public @Nullable List<@Nullable Object> row(String cls, List<@Nullable Object> row) {
        if ("players".equals(cls) && hides(row)) {
            return null;
        }
        List<@Nullable Object> out = EVERYTHING.row(cls, row);
        if (!chat && MSG < out.size() && out.get(MSG) != null && !PublicScope.said(row)) {
            // A typed line over a head is a public line of the chat.
            out = new ArrayList<>(out);
            out.set(MSG, null);
            if (MSG_TICK < out.size()) {
                out.set(MSG_TICK, null);
            }
        }
        return out;
    }

    @Override
    public boolean hears(ChatLine line, @Nullable List<@Nullable Object> sender) {
        if ("private".equals(line.kind())) {
            return pms;
        }
        if (!chat) {
            return false;
        }
        return !"public".equals(line.kind()) || line.invisibleGroup() < 0 || line.invisibleGroup() >= group;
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
    public WorldWire.@Nullable Bubble bubble(List<WorldWire.Bubble> records) {
        if (group <= OWNER) {
            return EVERYTHING.bubble(records);
        }
        List<WorldWire.Bubble> seen = new ArrayList<>(records.size());
        for (WorldWire.Bubble b : records) {
            if ((b.flags() & FeedWorld.HIDDEN_STAFF) == 0) {
                seen.add(b);
            }
        }
        return seen.isEmpty() ? null : EVERYTHING.bubble(seen);
    }

    @Override
    public List<WorldWire.TickTime> ticks(List<WorldWire.TickTime> ticks) {
        if (group <= OWNER) {
            return ticks;
        }
        List<WorldWire.TickTime> out = new ArrayList<>(ticks.size());
        for (WorldWire.TickTime t : ticks) {
            out.add(new WorldWire.TickTime(t.tick(), t.micros(), t.lateMicros(), t.allocatedKib(), -1));
        }
        return out;
    }

    @Override
    public List<WorldWire.Memory> memory(List<WorldWire.Memory> memory) {
        return memory;
    }

    @Override
    public Map<String, Object> listing(FeedWorld world) {
        synchronized (world) {
            Map<String, Object> o = new LinkedHashMap<>(EVERYTHING.listing(world));
            o.put("players", world.count("players", r -> !hides(r)));
            return o;
        }
    }

    @Override
    public boolean ownIds(String cls) {
        return false;
    }

    @Override
    public boolean details(List<@Nullable Object> row) {
        return details && !hides(row);
    }

    @Override
    public Map<String, Set<Long>> resight(FeedWorld world) {
        return Map.of();
    }
}
