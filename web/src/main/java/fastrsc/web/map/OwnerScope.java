package fastrsc.web.map;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Comparator;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;

/**
 * What a logged-in viewer who is not staff is sent of one world: the public map ({@link PublicScope}), and besides it
 * every character the viewer owns in full, its name, combat level and flags included, wherever it stands, its inventory
 * and bank ({@link #details}), and what those characters see in the hidden area: a player or an NPC within an own
 * character's view of mobs ({@link #seesMob}), a ground item every player sees within its view of the ground
 * ({@link #seesGround}), each as the public is sent it outside the hidden area. Never a player who opted out nor
 * invisible staff, whoever sees them; no chat, as the public hears none.
 *
 * <p>Characters are owned by name, in any case: the names the session's login was given. Its rows depend on where its
 * characters stood at the last {@link #resight}, so one scope is one session's view of one world, and only the holder
 * of that world's monitor calls it.
 */
public final class OwnerScope implements ViewScope {

    /**
     * How far a player sees players and NPCs, in tiles: {@code (int) sqrt(dx² + dz²)} at most {@code view_distance * 8 -
     * 1}, with {@code view_distance} 2 in every stock conf, and at most 15 for the authentic client.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/entity/Mob.java#L367-L372">Mob.withinRange</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/entity/Mob.java#L377-L385">Mob.withinAuthenticRangeAdditionally</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/Point.java#L210-L217">Point.withinRange</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/Point.java#L408-L410">Point.getDistancePythagoras</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/default.conf#L103">default.conf: view_distance</a>
     */
    public static final int MOB_VIEW = 15;

    /**
     * How far a player sees ground items and scenery, in cells of 8 by 8 tiles: the cell it stands in and
     * {@code view_distance} cells about it, each way.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/Point.java#L219-L225">Point.withinGridRange</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/entity/Mob.java#L387-L392">Mob.withinGridRange</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/GameStateUpdater.java#L1135">GameStateUpdater: ground items in grid range</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/world/region/RegionManager.java#L85-L92">RegionManager: scenery and boundaries in view_distance's grid range</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/GameStateUpdater.java#L1061">GameStateUpdater: scenery in grid range</a>
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/GameStateUpdater.java#L1236-L1237">GameStateUpdater: boundaries in grid range</a>
     */
    public static final int GROUND_VIEW_CELLS = 2;

    private final Set<String> owned;
    /** The tiles of the characters owned in the world at the last {@link #resight}, ordered. */
    private List<long[]> sight = List.of();

    /** The scope of a session owning the characters named {@code characters}. */
    public OwnerScope(Collection<String> characters) {
        Set<String> names = new HashSet<>();
        for (String c : characters) {
            names.add(c.toLowerCase(Locale.ROOT));
        }
        this.owned = Set.copyOf(names);
    }

    /** Whether {@code name} is one of the characters owned. */
    public boolean owns(@Nullable Object name) {
        return name instanceof String s && owned.contains(s.toLowerCase(Locale.ROOT));
    }

    /** Whether the player of a {@code players} row of the feed's is one of the characters owned. */
    public boolean ownsRow(List<@Nullable Object> row) {
        return row.size() > WorldWire.NAME && owns(row.get(WorldWire.NAME));
    }

    /** Whether a character owned sees a player or an NPC at {@code x}, {@code z}, as of the last {@link #resight}. */
    public boolean seesMob(long x, long z) {
        for (long[] at : sight) {
            long dx = x - at[0];
            long dz = z - at[1];
            if ((long) Math.sqrt((double) (dx * dx + dz * dz)) <= MOB_VIEW) {
                return true;
            }
        }
        return false;
    }

    /** Whether a character owned sees a ground item at {@code x}, {@code z}, as of the last {@link #resight}. */
    public boolean seesGround(long x, long z) {
        for (long[] at : sight) {
            if (withinGrid(at, x, z)) {
                return true;
            }
        }
        return false;
    }

    /**
     * Whether a character owned sees a row of {@code cls} at {@code x}, {@code z}, as of the last {@link #resight}: a
     * ground item, a scenery or a boundary in the grid range, a mob in its view.
     */
    public boolean sees(String cls, long x, long z) {
        return switch (cls) {
            case "ground", "objects", "walls" -> seesGround(x, z);
            default -> seesMob(x, z);
        };
    }

    /** The tiles the characters owned stood on at the last {@link #resight}, each {@code {x, z}}. */
    public List<long[]> sight() {
        List<long[]> out = new ArrayList<>(sight.size());
        for (long[] at : sight) {
            out.add(at.clone());
        }
        return out;
    }

    private static boolean withinGrid(long[] at, long x, long z) {
        return Math.abs((x >> 3) - (at[0] >> 3)) <= GROUND_VIEW_CELLS
                && Math.abs((z >> 3) - (at[1] >> 3)) <= GROUND_VIEW_CELLS;
    }

    @Override
    public Map<String, Set<Long>> resight(FeedWorld world) {
        List<long[]> now = new ArrayList<>();
        for (long key : world.keys("players")) {
            List<@Nullable Object> r = world.row("players", key);
            if (r != null && ownsRow(r) && PublicScope.placed(r)) {
                now.add(new long[] {(Long) r.get(WorldWire.X), (Long) r.get(WorldWire.Z)});
            }
        }
        now.sort(Comparator.<long[]>comparingLong(a -> a[0]).thenComparingLong(a -> a[1]));
        if (same(now, sight)) {
            return Map.of();
        }
        List<long[]> before = sight;
        sight = List.copyOf(now);
        // Every row either sight sees: the grid range holds the mobs' circle, whose radius is under two cells.
        Map<String, Set<Long>> again = new LinkedHashMap<>();
        for (String cls : FeedWorld.CLASSES) {
            Set<Long> keys = new HashSet<>();
            for (long key : world.keys(cls)) {
                List<@Nullable Object> r = world.row(cls, key);
                if (r != null && PublicScope.placed(r) && (near(before, r) || near(now, r))) {
                    keys.add(key);
                }
            }
            if (!keys.isEmpty()) {
                again.put(cls, keys);
            }
        }
        return again;
    }

    private static boolean near(List<long[]> tiles, List<@Nullable Object> row) {
        long x = (Long) row.get(WorldWire.X);
        long z = (Long) row.get(WorldWire.Z);
        for (long[] at : tiles) {
            if (withinGrid(at, x, z)) {
                return true;
            }
        }
        return false;
    }

    private static boolean same(List<long[]> a, List<long[]> b) {
        if (a.size() != b.size()) {
            return false;
        }
        for (int i = 0; i < a.size(); i++) {
            if (a.get(i)[0] != b.get(i)[0] || a.get(i)[1] != b.get(i)[1]) {
                return false;
            }
        }
        return true;
    }

    @Override
    public @Nullable List<@Nullable Object> row(String cls, List<@Nullable Object> row) {
        if ("players".equals(cls) && ownsRow(row) && PublicScope.placed(row)) {
            return row;
        }
        List<@Nullable Object> open = ViewScope.PUBLIC.row(cls, row);
        if (open != null) {
            return open;
        }
        if (!PublicScope.placed(row) || PublicScope.withheld(row)) {
            return null;
        }
        return sees(cls, (Long) row.get(WorldWire.X), (Long) row.get(WorldWire.Z)) ? PublicScope.shown(cls, row) : null;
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

    @Override
    public boolean hears(ChatLine line, @Nullable List<@Nullable Object> sender) {
        return ViewScope.PUBLIC.hears(line, sender);
    }

    @Override
    public WorldWire.@Nullable Bubble bubble(List<WorldWire.Bubble> records) {
        return ViewScope.PUBLIC.bubble(records);
    }

    @Override
    public List<WorldWire.TickTime> ticks(List<WorldWire.TickTime> ticks) {
        return ViewScope.PUBLIC.ticks(ticks);
    }

    @Override
    public List<WorldWire.Memory> memory(List<WorldWire.Memory> memory) {
        return ViewScope.PUBLIC.memory(memory);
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
