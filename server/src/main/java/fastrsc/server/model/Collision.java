package fastrsc.server.model;

import fastrsc.world.map.Landscape;
import fastrsc.world.map.WorldArea;

/**
 * A world's collision over the realm's shared {@link Landscape}: the two {@code TileValue} fields that
 * change after boot, {@code traversalMask} and {@code projectileAllowed} (world-image.md, Overlays).
 * A region is copied the first time it is written: one cell for a region upstream collapsed to a shared
 * tile, so a write to any of its tiles changes all of them as upstream's does; a cell per tile
 * otherwise; and for a region the image never made, a fresh one, fully blocked.
 */
public final class Collision {

    /** {@code TileValue}'s mask in a region upstream makes on demand: fully blocked (world/map/TileStore.java). */
    private static final int FRESH_MASK = 0x70;

    private Landscape base;
    private final int[][] mask = new int[WorldArea.REGIONS][];
    private final boolean[][] projectile = new boolean[WorldArea.REGIONS][];
    private final boolean[][] originalProjectile = new boolean[WorldArea.REGIONS][];

    public Collision(Landscape base) {
        this.base = base;
    }

    /** Every tile back to {@code landscape}'s, this world's writes dropped. */
    public void rebase(Landscape landscape) {
        base = landscape;
        java.util.Arrays.fill(mask, null);
        java.util.Arrays.fill(projectile, null);
        java.util.Arrays.fill(originalProjectile, null);
    }

    private int cell(int r, int x, int y) {
        return mask[r].length == 1 ? 0 : WorldArea.local(x, y);
    }

    private void copy(int r, int x, int y) {
        if (mask[r] != null) {
            return;
        }
        boolean made = base.exists(r);
        int n = made && base.shared(r) ? 1 : WorldArea.TILES_PER_REGION;
        int[] m = new int[n];
        boolean[] p = new boolean[n];
        boolean[] o = new boolean[n];
        int x0 = x - x % WorldArea.REGION_SIZE;
        int y0 = y - y % WorldArea.REGION_SIZE;
        for (int lx = 0; lx < WorldArea.REGION_SIZE; lx++) {
            for (int ly = 0; ly < WorldArea.REGION_SIZE; ly++) {
                int c = n == 1 ? 0 : lx * WorldArea.REGION_SIZE + ly;
                if (!made) {
                    m[c] = FRESH_MASK;
                } else {
                    m[c] = base.traversalMask(x0 + lx, y0 + ly);
                    p[c] = base.projectileAllowed(x0 + lx, y0 + ly);
                    o[c] = base.originalProjectileAllowed(x0 + lx, y0 + ly);
                }
            }
        }
        mask[r] = m;
        projectile[r] = p;
        originalProjectile[r] = o;
    }

    public int traversalMask(int x, int y) {
        int r = WorldArea.region(x, y);
        return mask[r] == null ? base.traversalMask(x, y) : mask[r][cell(r, x, y)];
    }

    public boolean projectileAllowed(int x, int y) {
        int r = WorldArea.region(x, y);
        return mask[r] == null ? base.projectileAllowed(x, y) : projectile[r][cell(r, x, y)];
    }

    /** {@code traversalMask |= bits}. */
    public void set(int x, int y, int bits) {
        int r = WorldArea.region(x, y);
        copy(r, x, y);
        mask[r][cell(r, x, y)] |= bits;
    }

    /** {@code traversalMask &= keep}. */
    public void keep(int x, int y, int keep) {
        int r = WorldArea.region(x, y);
        copy(r, x, y);
        mask[r][cell(r, x, y)] &= keep;
    }

    /** {@code projectileAllowed = true}. */
    public void allowProjectiles(int x, int y) {
        int r = WorldArea.region(x, y);
        copy(r, x, y);
        projectile[r][cell(r, x, y)] = true;
    }

    /** {@code projectileAllowed = originalProjectileAllowed}. */
    public void restoreProjectiles(int x, int y) {
        int r = WorldArea.region(x, y);
        copy(r, x, y);
        int c = cell(r, x, y);
        projectile[r][c] = originalProjectile[r][c];
    }
}
