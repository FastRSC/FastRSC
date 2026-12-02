package fastrsc.world.map;

import java.util.Arrays;

/**
 * A realm's tiles as upstream leaves them once a world has booted: the landscape, with scenery and
 * boundaries applied to the collision ({@code io/WorldLoader.java:452-556},
 * {@code database/WorldPopulator.java:45-186}). Immutable; a world's changes belong in an overlay of
 * its own.
 *
 * <p>Layout: per region (see {@link WorldArea}), the index of its first cell, or -1 for a region
 * upstream never made. A region upstream collapsed to one shared {@code TileValue} is <em>shared</em>:
 * all its tiles answer from that one cell, and so a write to any one of its tiles, which upstream
 * makes to the shared object, changes every tile of the region. Any other region has a cell per tile,
 * at {@code (x % 48) * 48 + y % 48}.
 *
 * <p>Per cell, the fields of upstream's {@code TileValue}:
 * <ul>
 *   <li>{@code traversalMask}: the collision bits of {@code util/rsc/CollisionFlag.java}. Changes at
 *       run time.</li>
 *   <li>{@code projectileAllowed}, which changes at run time, and {@code originalProjectileAllowed},
 *       which a removed object restores it to.</li>
 *   <li>The terrain, fixed once loaded: ground overlay, elevation, and the three wall ids.</li>
 * </ul>
 * A region upstream never made reads as one that was just made: fully blocked, everything else zero.
 */
public final class Landscape {

    private final int[] regionCell;
    private final boolean[] shared;
    private final byte[] mask;
    private final byte[] flags;
    private final byte[] overlay;
    private final byte[] elevation;
    private final byte[] horizontalWall;
    private final byte[] verticalWall;
    private final short[] diagonalWall;

    private Landscape(int[] regionCell, boolean[] shared, byte[] mask, byte[] flags, byte[] overlay, byte[] elevation,
            byte[] horizontalWall, byte[] verticalWall, short[] diagonalWall) {
        this.regionCell = regionCell;
        this.shared = shared;
        this.mask = mask;
        this.flags = flags;
        this.overlay = overlay;
        this.elevation = elevation;
        this.horizontalWall = horizontalWall;
        this.verticalWall = verticalWall;
        this.diagonalWall = diagonalWall;
    }

    /** The tiles of {@code store}, with a shared region's unused cells dropped. */
    static Landscape freeze(TileStore store) {
        int cells = 0;
        for (int r = 0; r < WorldArea.REGIONS; r++) {
            if (store.regionCell[r] >= 0) {
                cells += store.collapsed[r] ? 1 : WorldArea.TILES_PER_REGION;
            }
        }
        int[] regionCell = new int[WorldArea.REGIONS];
        byte[] mask = new byte[cells];
        byte[] flags = new byte[cells];
        byte[] overlay = new byte[cells];
        byte[] elevation = new byte[cells];
        byte[] horizontalWall = new byte[cells];
        byte[] verticalWall = new byte[cells];
        short[] diagonalWall = new short[cells];
        int at = 0;
        for (int r = 0; r < WorldArea.REGIONS; r++) {
            int from = store.regionCell[r];
            if (from < 0) {
                regionCell[r] = -1;
                continue;
            }
            int n = store.collapsed[r] ? 1 : WorldArea.TILES_PER_REGION;
            regionCell[r] = at;
            System.arraycopy(store.mask, from, mask, at, n);
            System.arraycopy(store.flags, from, flags, at, n);
            System.arraycopy(store.overlay, from, overlay, at, n);
            System.arraycopy(store.elevation, from, elevation, at, n);
            System.arraycopy(store.horizontalWall, from, horizontalWall, at, n);
            System.arraycopy(store.verticalWall, from, verticalWall, at, n);
            System.arraycopy(store.diagonalWall, from, diagonalWall, at, n);
            at += n;
        }
        return new Landscape(regionCell, store.collapsed.clone(), mask, flags, overlay, elevation, horizontalWall,
                verticalWall, diagonalWall);
    }

    /** Whether upstream made this region at boot. */
    public boolean exists(int region) {
        return regionCell[region] >= 0;
    }

    /** Whether every tile of this region is one shared cell. */
    public boolean shared(int region) {
        return shared[region];
    }

    /** The cell holding a tile's values, or -1 when its region was never made. */
    public int cell(int x, int y) {
        if (!WorldArea.withinWorld(x, y)) {
            throw new IndexOutOfBoundsException("outside the world: " + x + "," + y);
        }
        int r = WorldArea.region(x, y);
        int base = regionCell[r];
        if (base < 0) {
            return -1;
        }
        return shared[r] ? base : base + WorldArea.local(x, y);
    }

    public int traversalMask(int x, int y) {
        int c = cell(x, y);
        return c < 0 ? TileStore.FULL_BLOCK : mask[c] & 0xFF;
    }

    public boolean projectileAllowed(int x, int y) {
        int c = cell(x, y);
        return c >= 0 && (flags[c] & TileStore.PROJECTILE_ALLOWED) != 0;
    }

    public boolean originalProjectileAllowed(int x, int y) {
        int c = cell(x, y);
        return c >= 0 && (flags[c] & TileStore.ORIGINAL_PROJECTILE_ALLOWED) != 0;
    }

    /** {@code TileValue.overlay}, a signed byte as upstream keeps it. */
    public byte overlay(int x, int y) {
        int c = cell(x, y);
        return c < 0 ? 0 : overlay[c];
    }

    public byte elevation(int x, int y) {
        int c = cell(x, y);
        return c < 0 ? 0 : elevation[c];
    }

    public byte horizontalWall(int x, int y) {
        int c = cell(x, y);
        return c < 0 ? 0 : horizontalWall[c];
    }

    public byte verticalWall(int x, int y) {
        int c = cell(x, y);
        return c < 0 ? 0 : verticalWall[c];
    }

    public short diagonalWall(int x, int y) {
        int c = cell(x, y);
        return c < 0 ? 0 : diagonalWall[c];
    }

    public int cells() {
        return mask.length;
    }

    /** Bytes held by the arrays. */
    public long bytes() {
        return 4L * regionCell.length + shared.length + 6L * mask.length + 2L * diagonalWall.length;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof Landscape l && Arrays.equals(regionCell, l.regionCell) && Arrays.equals(shared, l.shared)
                && Arrays.equals(mask, l.mask) && Arrays.equals(flags, l.flags) && Arrays.equals(overlay, l.overlay)
                && Arrays.equals(elevation, l.elevation) && Arrays.equals(horizontalWall, l.horizontalWall)
                && Arrays.equals(verticalWall, l.verticalWall) && Arrays.equals(diagonalWall, l.diagonalWall);
    }

    @Override
    public int hashCode() {
        return Arrays.hashCode(mask) * 31 + Arrays.hashCode(regionCell);
    }
}
