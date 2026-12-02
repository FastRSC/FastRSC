package openrsc.gamedata.geometry;

import openrsc.gamedata.world.CollisionMap;

/**
 * The tiles the public map hides, on every floor: the {@link #DRAWN} rectangle, which it draws as hidden, and the
 * server's wilderness ({@link Wilderness#contains}: x 0 to 335 by floor rows 0 to 426), which reaches past the
 * rectangle's north and east edges. The rectangle in turn takes in a margin past the wilderness's south and west edges:
 * column 336 and rows 427 to 430. x grows westward.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/Point.java#L171-L180">Point.inWilderness</a>
 */
public final class HiddenArea {

    /** Inclusive tile bounds, {@code z} floor-local. */
    public record Tiles(int x0, int x1, int z0, int z1) {

        /** Whether the tile {@code x}, floor row {@code row} lies within. */
        public boolean covers(int x, int row) {
            return x >= x0 && x <= x1 && row >= z0 && row <= z1;
        }
    }

    /** The rectangle drawn as hidden on every floor: the wilderness's ground and its edges. */
    public static final Tiles DRAWN = new Tiles(47, 336, 95, 430);

    private HiddenArea() {}

    /** Whether the tile {@code x}, {@code z} is hidden, {@code z} on any floor. */
    public static boolean hidden(int x, int z) {
        return drawn(x, z) || Wilderness.contains(x, z);
    }

    /** Whether the tile {@code x}, {@code z} is in the {@link #DRAWN} rectangle, {@code z} on any floor. */
    public static boolean drawn(int x, int z) {
        return DRAWN.covers(x, Math.floorMod(z, CollisionMap.FLOOR_HEIGHT));
    }
}
