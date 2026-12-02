package openrsc.mapbake;

import static org.junit.jupiter.api.Assertions.assertEquals;

import openrsc.gamedata.geometry.HiddenArea;
import openrsc.gamedata.geometry.Wilderness;
import openrsc.gamedata.world.CollisionMap;
import org.junit.jupiter.api.Test;

class HiddenAreaDrawnTest {

    /**
     * The rectangle the public map draws over the terrain ({@code api/map/floors}' {@code hidden}), on every floor, is
     * all hidden, as is every tile of the server's wilderness.
     */
    @Test
    void everythingTheMapDrawsAsHiddenAndAllTheWildernessIsHidden() {
        for (int f = 0; f < CollisionMap.FLOOR_COUNT; f++) {
            for (int x = 0; x < CollisionMap.WIDTH; x++) {
                for (int row = 0; row < CollisionMap.FLOOR_HEIGHT; row++) {
                    int z = f * CollisionMap.FLOOR_HEIGHT + row;
                    boolean drawn = HiddenArea.DRAWN.covers(x, row);
                    boolean hidden = HiddenArea.hidden(x, z);
                    if ((drawn && !hidden) || (Wilderness.contains(x, z) && !hidden)) {
                        throw new AssertionError(
                                "floor " + f + " tile " + x + "," + row + ": drawn " + drawn + ", hidden " + hidden);
                    }
                }
            }
        }
        assertEquals(new HiddenArea.Tiles(47, 336, 95, 430), HiddenArea.DRAWN);
    }
}
