package fastrsc.web.map;

import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;

/**
 * The layer a logged-in viewer who is not staff is sent over the public map ({@link WorldHub}): what the game client of
 * each of its characters online in the world is sent, the server's own view of that player ({@link FeedWorld.View}).
 * Each player, NPC and ground item in a character's local lists, each live scenery and boundary row in the cells about
 * it within which its client holds them, and the character itself, wherever it stands, the wilderness included. A row
 * as the client learns it: a player's name, combat level, hits and the line over its head, typed or said, a ground item
 * that is the character's alone; never a player's group, nor the flags the map's own rules set (opted out, invisible
 * staff). Of the chat, the lines that reach a character ({@link ChatLine#reaches}). Of the teleport bubbles, those the
 * public is not sent within a character's view of mobs. Nothing else: no row outside the views, no tick timed, no
 * memory read, which the public map carries.
 *
 * <p>Characters are owned by name, folded as the game folds one ({@link ChatLine#name}): the names the session's login was given. Its rows depend on the views
 * as they stood at the last {@link #resight}, so one scope is one session's layer at one world, and only the holder of
 * that world's monitor calls it.
 */
public final class OwnerScope implements ViewScope {

    /**
     * How far a player sees players and NPCs, in tiles: {@code (int) sqrt(dx² + dz²)} at most {@code view_distance * 8 -
     * 1}, with {@code view_distance} 2 in every stock conf. The teleport bubbles a character's client is sent are those
     * within it.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/entity/Mob.java#L367-L372">Mob.withinRange</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/Point.java#L210-L217">Point.withinRange</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/default.conf#L103">default.conf: view_distance</a>
     */
    public static final int MOB_VIEW = 15;

    /** The classes a view names by key; the scenery's go by their tile. */
    private static final List<String> KEYED = List.of("players", "npcs", "ground");

    private static final long HIDDEN_BY_MAP = FeedWorld.OPTED_OUT | FeedWorld.HIDDEN_STAFF;
    /** A player's group: the column a ground item's amount is in. */
    private static final int GROUP = WorldWire.AMOUNT;

    /** The characters' names as {@link ChatLine#name} folds them. */
    private final Set<String> owned;
    /** The keys of the characters owned in the world at the last {@link #resight}. */
    private Set<Long> own = Set.of();
    /** Per class the views name by key, the keys the layer holds. */
    private Map<String, Set<Long>> seen = empty();
    /** Each character's tile and scenery cells, {@code {x, z, cells}}, for one whose view came. */
    private List<long[]> sight = List.of();

    /** The scope of a session owning the characters named {@code characters}. */
    public OwnerScope(Collection<String> characters) {
        Set<String> names = new HashSet<>();
        for (String c : characters) {
            names.add(ChatLine.name(c));
        }
        this.owned = Set.copyOf(names);
    }

    private static Map<String, Set<Long>> empty() {
        Map<String, Set<Long>> out = new LinkedHashMap<>();
        for (String cls : KEYED) {
            out.put(cls, Set.of());
        }
        return out;
    }

    /** Whether {@code name} is one of the characters owned. */
    public boolean owns(@Nullable Object name) {
        return name instanceof String s && owned.contains(ChatLine.name(s));
    }

    /** Whether the player of a {@code players} row of the feed's is one of the characters owned. */
    public boolean ownsRow(List<@Nullable Object> row) {
        return row.size() > WorldWire.NAME && owns(row.get(WorldWire.NAME));
    }

    /** The keys of the characters owned in the world at the last {@link #resight}, whose views the layer wants. */
    public Set<Long> own() {
        return own;
    }

    /**
     * Whether a character's view held {@code row}, a row of {@code cls} of the feed's, by its key, or a scenery row by its
     * tile, as of the last {@link #resight}.
     */
    public boolean sees(String cls, List<@Nullable Object> row) {
        Set<Long> keys = seen.get(cls);
        if (keys != null) {
            return row.getFirst() instanceof Long k && keys.contains(k);
        }
        return PublicScope.placed(row) && near(sight, (Long) row.get(WorldWire.X), (Long) row.get(WorldWire.Z));
    }

    /** Whether {@code x}, {@code z} lies in the cells about a character within which its client holds the scenery. */
    private static boolean near(List<long[]> tiles, long x, long z) {
        for (long[] at : tiles) {
            if (Math.abs((x >> 3) - (at[0] >> 3)) <= at[2] && Math.abs((z >> 3) - (at[1] >> 3)) <= at[2]) {
                return true;
            }
        }
        return false;
    }

    @Override
    public @Nullable Set<Long> interest(String cls) {
        return seen.get(cls);
    }

    @Override
    public Map<String, Set<Long>> resight(FeedWorld world) {
        Set<Long> mine = new HashSet<>();
        Map<String, Set<Long>> now = new LinkedHashMap<>();
        for (String cls : KEYED) {
            now.put(cls, new HashSet<>());
        }
        List<long[]> tiles = new ArrayList<>();
        Map<String, Long> byName = world.playersByName();
        for (String name : owned) {
            Long key = byName.get(name);
            List<@Nullable Object> r = key == null ? null : world.row("players", key);
            if (r == null || !PublicScope.placed(r)) {
                continue;
            }
            mine.add(key);
            now.get("players").add(key);
            FeedWorld.View v = world.view(key);
            if (v == null) {
                continue;
            }
            for (long k : v.players()) {
                now.get("players").add(k);
            }
            for (long k : v.npcs()) {
                now.get("npcs").add(k);
            }
            for (long k : v.ground()) {
                now.get("ground").add(k);
            }
            tiles.add(new long[] {(Long) r.get(WorldWire.X), (Long) r.get(WorldWire.Z), v.cells()});
        }
        Map<String, Set<Long>> again = new LinkedHashMap<>();
        for (String cls : KEYED) {
            Set<Long> before = seen.get(cls);
            Set<Long> after = now.get(cls);
            Set<Long> moved = new HashSet<>();
            for (long k : after) {
                if (!before.contains(k)) {
                    moved.add(k);
                }
            }
            for (long k : before) {
                if (!after.contains(k)) {
                    moved.add(k);
                }
            }
            if (!moved.isEmpty()) {
                again.put(cls, moved);
            }
        }
        if (!sameTiles(tiles, sight)) {
            for (String cls : WorldWire.SCENERY) {
                Set<Long> moved = new HashSet<>();
                for (long key : world.keys(cls)) {
                    List<@Nullable Object> r = world.row(cls, key);
                    if (r != null && PublicScope.placed(r)) {
                        long x = (Long) r.get(WorldWire.X);
                        long z = (Long) r.get(WorldWire.Z);
                        if (near(sight, x, z) != near(tiles, x, z)) {
                            moved.add(key);
                        }
                    }
                }
                if (!moved.isEmpty()) {
                    again.put(cls, moved);
                }
            }
        }
        own = Set.copyOf(mine);
        seen = now;
        sight = List.copyOf(tiles);
        return again;
    }

    /** Whether two lists of tiles hold the same scenery cells: each tile's cell and cells about it, in any order. */
    private static boolean sameTiles(List<long[]> a, List<long[]> b) {
        return cells(a).equals(cells(b));
    }

    private static Set<List<Long>> cells(List<long[]> tiles) {
        Set<List<Long>> out = new HashSet<>();
        for (long[] at : tiles) {
            out.add(List.of(at[0] >> 3, at[1] >> 3, at[2]));
        }
        return out;
    }

    @Override
    public @Nullable List<@Nullable Object> row(String cls, List<@Nullable Object> row) {
        if (!sees(cls, row)) {
            return null;
        }
        if (!"players".equals(cls)) {
            return row;
        }
        List<@Nullable Object> out = new ArrayList<>(row);
        if (out.size() > GROUP) {
            out.set(GROUP, null);
        }
        if (out.size() > WorldWire.FLAGS && out.get(WorldWire.FLAGS) instanceof Long f) {
            out.set(WorldWire.FLAGS, f & ~HIDDEN_BY_MAP);
        }
        return out;
    }

    /** The lines that reach a character owned. */
    @Override
    public boolean hears(ChatLine line, @Nullable List<@Nullable Object> sender) {
        return line.reaches(owned);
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
    public boolean details(List<@Nullable Object> row) {
        return ownsRow(row);
    }

    /** A bubble the public is not sent, shown within a character's view of mobs, as the public is sent one. */
    @Override
    public WorldWire.@Nullable Bubble bubble(List<WorldWire.Bubble> records) {
        if (ViewScope.PUBLIC.bubble(records) != null) {
            return null;
        }
        WorldWire.Bubble b = records.getFirst();
        for (long[] at : sight) {
            long dx = b.x() - at[0];
            long dz = b.z() - at[1];
            if ((long) Math.sqrt((double) (dx * dx + dz * dz)) <= MOB_VIEW) {
                return new WorldWire.Bubble(b.x(), b.z(), b.kind(), 0, b.x(), b.z());
            }
        }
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
        return ViewScope.PUBLIC.listing(world);
    }

    @Override
    public boolean ownIds(String cls) {
        return ViewScope.PUBLIC.ownIds(cls);
    }
}
