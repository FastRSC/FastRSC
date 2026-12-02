package fastrsc.web.map;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;

/**
 * What one audience of the map is sent of a world: each row of the feed as that audience sees it, which chat lines it
 * hears, which teleport bubbles it sees, what of the ticks' times it is sent, and how the world is listed to it. The service filters before sending, so nothing a scope leaves out reaches
 * that audience's browsers. Implementations are pure functions of their arguments, called on any thread: the worlds'
 * feed threads, the service's upkeep thread and the viewers' socket threads; all but one that sees what its world's rows
 * say ({@link #resight}), which is one world's alone and called only under that world's monitor.
 */
public interface ViewScope {

    /**
     * {@code row} as the audience is sent it, or null when it is not sent at all. {@code cls} is {@code players},
     * {@code npcs} or {@code ground}; {@code row} holds the feed's columns ({@link FeedWorld#COLUMNS}), and must not be
     * changed.
     */
    @Nullable
    List<@Nullable Object> row(String cls, List<@Nullable Object> row);

    /** Whether the audience hears {@code line}; {@code sender} is its sender's row, null when the world has none. */
    boolean hears(ChatLine line, @Nullable List<@Nullable Object> sender);

    /**
     * Whether a line the audience hears is sent marked as reaching none of the audience's own characters
     * ({@link ChatLine#reaches}); false for an audience without characters of its own.
     */
    boolean distant(ChatLine line);

    /**
     * The scope whose audience this one's viewers share frames with, each frame's chat as this one hears it: itself,
     * unless it differs from that one in its chat alone ({@link OwnChatScope}).
     */
    ViewScope rows();

    /**
     * A staff member's of {@code login}'s group and reads ({@link StaffScope#of}), whose own characters are the
     * login's: each line its group may read, and each that reaches one of its characters, those that reach none of them
     * marked {@link #distant}.
     */
    static ViewScope staff(StaffLogins.Login login) {
        return staff(StaffScope.of(login.group(), login.reads()), Set.copyOf(login.characters()));
    }

    /**
     * {@code rows}' audience's, a staff scope ({@link #EVERYTHING} or a {@link StaffScope}), for a staff member whose own
     * characters, by their names ({@link ChatLine#name}), are {@code own}: each line {@code rows} hears, and each that
     * reaches one of them, those that reach none of them marked {@link #distant}.
     */
    static ViewScope staff(ViewScope rows, Set<String> own) {
        return new OwnChatScope(rows, own, true);
    }

    /**
     * {@code rows}' audience's, for a login whose own characters, by their names ({@link ChatLine#name}), are
     * {@code own}: of the chat only the lines that reach them.
     */
    static ViewScope owner(ViewScope rows, Set<String> own) {
        return new OwnChatScope(rows, own, false);
    }

    /**
     * One teleport bubble as the audience is sent it, or null when it is not sent. {@code records} are the feed's of the
     * bubble, one tile and kind, at least one: a bubble the server sends a player at a time is a record for each.
     */
    WorldWire.@Nullable Bubble bubble(List<WorldWire.Bubble> records);

    /** The live ticks timed as the audience is sent them; empty for none. */
    List<WorldWire.TickTime> ticks(List<WorldWire.TickTime> ticks);

    /** The memory read as the audience is sent it; empty for none. */
    List<WorldWire.Memory> memory(List<WorldWire.Memory> memory);

    /** {@code world}'s entry in the audience's world picker, or null when the audience is not shown the world. */
    @Nullable
    Map<String, Object> listing(FeedWorld world);

    /**
     * Whether the audience is sent the class's rows under ids of its own ({@link PublicIds}), in place of the feed's
     * keys: ids every viewer of the audience shares, one per login, kept through every stretch out of sight and
     * replaced only by another login at the key.
     */
    boolean ownIds(String cls);

    /**
     * Before each change of {@code world} is applied to the audience's rows, under the world's monitor: the keys, per
     * class, of rows the audience may be sent otherwise than before though the change left them as they were, since what
     * the scope sees of the world moved; empty for a scope whose rows depend on nothing but themselves.
     */
    Map<String, Set<Long>> resight(FeedWorld world);

    /**
     * Whether the audience is sent what the player of {@code row}, a {@code players} row of the feed's, holds: its
     * inventory and bank ({@link WorldWire.PlayerDetails}).
     */
    boolean details(List<@Nullable Object> row);

    /**
     * A staff member's: every player's inventory and bank, every row as the feed sends it, a ground item the feed does not mark public with
     * {@link FeedWorld#PRIVATE_ITEM} added to its flags; every line, every teleport bubble with its records' flags
     * joined and its first record's player tile, every tick timed and memory read as the feed sends them, and each
     * world's counts.
     */
    ViewScope EVERYTHING = new ViewScope() {
        @Override
        public List<@Nullable Object> row(String cls, List<@Nullable Object> row) {
            if (!"ground".equals(cls) || PublicScope.seenByAll(row)) {
                return row;
            }
            List<@Nullable Object> out = new ArrayList<>(row);
            while (out.size() <= WorldWire.FLAGS) {
                out.add(null);
            }
            long flags = out.get(WorldWire.FLAGS) instanceof Long f ? f : 0;
            out.set(WorldWire.FLAGS, flags | FeedWorld.PRIVATE_ITEM);
            return out;
        }

        @Override
        public boolean hears(ChatLine line, @Nullable List<@Nullable Object> sender) {
            return true;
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
        public WorldWire.Bubble bubble(List<WorldWire.Bubble> records) {
            WorldWire.Bubble first = records.getFirst();
            long flags = 0;
            for (WorldWire.Bubble b : records) {
                flags |= b.flags();
            }
            return new WorldWire.Bubble(first.x(), first.z(), first.kind(), flags, first.aboutX(), first.aboutZ());
        }

        @Override
        public List<WorldWire.TickTime> ticks(List<WorldWire.TickTime> ticks) {
            return ticks;
        }

        @Override
        public List<WorldWire.Memory> memory(List<WorldWire.Memory> memory) {
            return memory;
        }

        @Override
        public Map<String, Object> listing(FeedWorld world) {
            synchronized (world) {
                Map<String, Object> o = new LinkedHashMap<>();
                o.put("world", world.number());
                o.put("name", world.name() != null ? world.name() : String.valueOf(world.number()));
                o.put("live", world.live());
                o.put("tick", world.tick());
                for (String cls : FeedWorld.CLASSES) {
                    o.put(cls, world.count(cls));
                }
                return o;
            }
        }

        @Override
        public boolean ownIds(String cls) {
            return false;
        }

        @Override
        public boolean details(List<@Nullable Object> row) {
            return true;
        }

        @Override
        public Map<String, Set<Long>> resight(FeedWorld world) {
            return Map.of();
        }
    };

    /** Nothing at all, not even the worlds. */
    ViewScope NOTHING = new ViewScope() {
        @Override
        public @Nullable List<@Nullable Object> row(String cls, List<@Nullable Object> row) {
            return null;
        }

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
        public WorldWire.@Nullable Bubble bubble(List<WorldWire.Bubble> records) {
            return null;
        }

        @Override
        public List<WorldWire.TickTime> ticks(List<WorldWire.TickTime> ticks) {
            return List.of();
        }

        @Override
        public List<WorldWire.Memory> memory(List<WorldWire.Memory> memory) {
            return List.of();
        }

        @Override
        public @Nullable Map<String, Object> listing(FeedWorld world) {
            return null;
        }

        @Override
        public boolean ownIds(String cls) {
            return false;
        }

        @Override
        public boolean details(List<@Nullable Object> row) {
            return false;
        }

        @Override
        public Map<String, Set<Long>> resight(FeedWorld world) {
            return Map.of();
        }
    };

    /** The public map's, for a viewer who has not logged in ({@link PublicScope}). */
    ViewScope PUBLIC = new PublicScope();
}
