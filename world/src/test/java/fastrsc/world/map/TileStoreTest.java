package fastrsc.world.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class TileStoreTest {

    /** A tile's mask; the cell first, since asking for it can grow the arrays. */
    private static int mask(TileStore t, int x, int y) {
        int c = t.cell(x, y);
        return t.mask[c];
    }

    @Test
    void aNewRegionIsFullyBlocked() {
        TileStore t = new TileStore();
        assertEquals(TileStore.FULL_BLOCK, mask(t, 100, 100));
        assertEquals(-1, t.cell(-1, 0));
        assertEquals(-1, t.cell(WorldArea.WIDTH, 0));
    }

    @Test
    void aWriteToASharedRegionChangesEveryTileInIt() {
        TileStore t = new TileStore();
        int r = t.region(48, 48);
        t.checkRegionValues(r);
        assertTrue(t.collapsed[r]);
        t.orMask(t.cell(50, 60), 0x01);
        for (int x = 48; x < 96; x++) {
            for (int y = 48; y < 96; y++) {
                assertEquals(TileStore.FULL_BLOCK | 0x01, mask(t, x, y), x + "," + y);
            }
        }
        // The region next door is its own.
        assertEquals(TileStore.FULL_BLOCK, mask(t, 47, 60));
        Landscape l = Landscape.freeze(t);
        assertTrue(l.shared(r));
        assertEquals(TileStore.FULL_BLOCK | 0x01, l.traversalMask(95, 95));
        assertEquals(TileStore.FULL_BLOCK, l.traversalMask(47, 60));
    }

    @Test
    void aRegionWithOneDifferentTileDoesNotCollapse() {
        TileStore t = new TileStore();
        int r = t.region(0, 0);
        int corner = t.cell(47, 47);
        t.elevation[corner] = 1;
        t.checkRegionValues(r);
        assertFalse(t.collapsed[r]);
        t.orMask(t.cell(1, 1), 0x02);
        assertEquals(TileStore.FULL_BLOCK, mask(t, 2, 2));
    }

    @Test
    void sharingCrossesPlanes() {
        // Region row 19 holds rows 912..959: the end of plane 0 and the start of plane 1.
        TileStore t = new TileStore();
        int r = t.region(0, 920);
        t.checkRegionValues(r);
        t.orMask(t.cell(0, 920), 0x04);
        assertEquals(TileStore.FULL_BLOCK | 0x04, mask(t, 0, 950));
        assertEquals(1, 950 / WorldArea.PLANE_HEIGHT);
    }

    @Test
    void neverMadeRegionsReadAsNewOnes() {
        Landscape l = Landscape.freeze(new TileStore());
        assertFalse(l.exists(0));
        assertEquals(-1, l.cell(10, 10));
        assertEquals(TileStore.FULL_BLOCK, l.traversalMask(10, 10));
        assertFalse(l.projectileAllowed(10, 10));
    }

    @Test
    void packedCoordinates() {
        int p = WorldArea.pack(1007, 4031);
        assertEquals(1007, WorldArea.x(p));
        assertEquals(4031, WorldArea.y(p));
        assertEquals(20 * WorldArea.REGIONS_Y + 83, WorldArea.region(1007, 4031));
    }
}
