package fastrsc.world.spawn;

import java.util.Arrays;
import java.util.Map;

/**
 * {@code World.sceneryLocs}: the scenery id last registered on each tile, by packed tile, held as
 * sorted arrays ({@code World.java:1065-1071}).
 */
public final class SceneryIds {

    private final int[] tiles;
    private final int[] ids;

    private SceneryIds(int[] tiles, int[] ids) {
        this.tiles = tiles;
        this.ids = ids;
    }

    public static SceneryIds of(Map<Integer, Integer> byTile) {
        int[] tiles = byTile.keySet().stream().mapToInt(Integer::intValue).sorted().toArray();
        int[] ids = new int[tiles.length];
        for (int i = 0; i < tiles.length; i++) {
            ids[i] = byTile.get(tiles[i]);
        }
        return new SceneryIds(tiles, ids);
    }

    /** {@code World.getSceneryLoc}: the id on {@code tile}, or -1. */
    public int get(int tile) {
        int i = Arrays.binarySearch(tiles, tile);
        return i < 0 ? -1 : ids[i];
    }

    public int size() {
        return tiles.length;
    }

    /** The {@code i}th tile in tile order. */
    public int tile(int i) {
        return tiles[i];
    }

    public int id(int i) {
        return ids[i];
    }
}
