package fastrsc.server.model;

import fastrsc.world.map.WorldArea;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BiConsumer;

/** The world's ground items, per tile in placement order (Region.java:156-167). */
public final class GroundItems {

    private final Map<Integer, List<GroundItem>> byTile = new LinkedHashMap<>();
    private long count;
    /**
     * The items placed, taken or restacked since the world feed last took them, in that order, an item once for each;
     * null while the world has no feed ({@code fastrsc.server.feed.FeedRecorder}). Game thread.
     */
    public List<GroundItem> journal;

    public void add(GroundItem item) {
        byTile.computeIfAbsent(WorldArea.pack(item.x, item.y), t -> new ArrayList<>(2)).add(item);
        count++;
        touched(item);
    }

    /** {@code item}'s amount changed where it lies: the world feed takes it again. */
    public void touched(GroundItem item) {
        if (journal != null) {
            journal.add(item);
        }
    }

    /** Out of its tile, the tile gone once empty. */
    public void remove(GroundItem item) {
        int tile = WorldArea.pack(item.x, item.y);
        List<GroundItem> l = byTile.get(tile);
        if (l != null && l.remove(item)) {
            count--;
            if (l.isEmpty()) {
                byTile.remove(tile);
            }
            touched(item);
        }
    }

    /** The tile's items in placement order, which is their order in the tile's region too; empty for none. */
    public List<GroundItem> at(int x, int y) {
        List<GroundItem> l = byTile.get(WorldArea.pack(x, y));
        return l == null ? List.of() : l;
    }

    public long count() {
        return count;
    }

    /** Visits every tile holding items, with its items in placement order. */
    public void forEachTile(BiConsumer<Integer, List<GroundItem>> visitor) {
        byTile.forEach(visitor);
    }
}
