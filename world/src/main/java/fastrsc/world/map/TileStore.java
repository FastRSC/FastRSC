package fastrsc.world.map;

import java.util.Arrays;

/**
 * The tiles while a world loads: upstream's {@code RegionManager} of {@code Region}s, each holding a
 * {@code TileValue} per tile, held as flat cell arrays instead.
 *
 * <p>A region exists once something asks for it ({@code RegionManager.java:185-196}), with every tile
 * fully blocked and nothing else set ({@code TileValue.java}). A region collapsed by
 * {@code Region.checkRegionValues} answers every one of its tiles with the same {@code TileValue}
 * ({@code Region.java:250-283}); here it answers with its first cell, so a write to any of its tiles
 * changes all of them, as upstream's does.
 */
final class TileStore {

    /** {@code CollisionFlag.FULL_BLOCK}: a new tile's traversal mask. */
    static final byte FULL_BLOCK = 0x70;
    static final int PROJECTILE_ALLOWED = 1;
    static final int ORIGINAL_PROJECTILE_ALLOWED = 2;

    final int[] regionCell = new int[WorldArea.REGIONS];
    final boolean[] collapsed = new boolean[WorldArea.REGIONS];
    byte[] mask = new byte[0];
    byte[] flags = new byte[0];
    byte[] overlay = new byte[0];
    byte[] elevation = new byte[0];
    byte[] horizontalWall = new byte[0];
    byte[] verticalWall = new byte[0];
    short[] diagonalWall = new short[0];
    int cells;

    TileStore() {
        Arrays.fill(regionCell, -1);
    }

    /**
     * {@code RegionManager.getRegion}: the region of a tile, made if it does not exist yet. Outside the
     * world upstream makes a region no tile reads; here nothing is made, and -1 comes back.
     */
    int region(int x, int y) {
        if (!WorldArea.withinWorld(x, y)) {
            return -1;
        }
        int r = WorldArea.region(x, y);
        if (regionCell[r] < 0) {
            create(r);
        }
        return r;
    }

    /**
     * {@code RegionManager.getTile}: the cell holding a tile's values, or -1 outside the world, where
     * upstream answers null.
     */
    int cell(int x, int y) {
        if (!WorldArea.withinWorld(x, y)) {
            return -1;
        }
        int r = region(x, y);
        return collapsed[r] ? regionCell[r] : regionCell[r] + WorldArea.local(x, y);
    }

    /** {@link #cell} where upstream dereferences the tile without a null check. */
    int cellOrThrow(int x, int y) {
        int c = cell(x, y);
        if (c < 0) {
            throw new IllegalStateException("upstream dereferences the null tile at " + x + "," + y);
        }
        return c;
    }

    private void create(int region) {
        int base = cells;
        int need = base + WorldArea.TILES_PER_REGION;
        if (need > mask.length) {
            // Every region at once: the loader makes nearly all of them, and copies of a growing store cost more.
            int size = WorldArea.REGIONS * WorldArea.TILES_PER_REGION;
            mask = Arrays.copyOf(mask, size);
            flags = Arrays.copyOf(flags, size);
            overlay = Arrays.copyOf(overlay, size);
            elevation = Arrays.copyOf(elevation, size);
            horizontalWall = Arrays.copyOf(horizontalWall, size);
            verticalWall = Arrays.copyOf(verticalWall, size);
            diagonalWall = Arrays.copyOf(diagonalWall, size);
        }
        Arrays.fill(mask, base, need, FULL_BLOCK);
        cells = need;
        regionCell[region] = base;
    }

    /**
     * {@code Region.checkRegionValues} ({@code Region.java:270-283}): a region whose tiles are all equal
     * in every field keeps only the first. Upstream only ever runs it once per region, on regions not
     * yet collapsed.
     */
    void checkRegionValues(int region) {
        int base = regionCell[region];
        for (int i = 1; i < WorldArea.TILES_PER_REGION; i++) {
            int c = base + i;
            if (mask[c] != mask[base] || flags[c] != flags[base] || overlay[c] != overlay[base]
                    || elevation[c] != elevation[base] || horizontalWall[c] != horizontalWall[base]
                    || verticalWall[c] != verticalWall[base] || diagonalWall[c] != diagonalWall[base]) {
                return;
            }
        }
        collapsed[region] = true;
    }

    void orMask(int cell, int bits) {
        mask[cell] = (byte) (mask[cell] | bits);
    }

    /** {@code traversalMask &= bits}, as upstream's compound assignment narrows it back to a byte. */
    void andMask(int cell, int bits) {
        mask[cell] = (byte) (mask[cell] & bits);
    }

    void setFlag(int cell, int flag, boolean on) {
        flags[cell] = (byte) (on ? flags[cell] | flag : flags[cell] & ~flag);
    }

    boolean flag(int cell, int flag) {
        return (flags[cell] & flag) != 0;
    }
}
