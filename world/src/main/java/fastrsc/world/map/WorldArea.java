package fastrsc.world.map;

/**
 * Upstream's world geometry ({@code constants/Constants.java:77-104}). One coordinate space holds every
 * plane: plane {@code p} is the band of rows from {@code p * 944}, and the world runs past the fourth
 * plane to row 4031. Regions are 48 by 48 tiles and do not line up with planes (944 is not a multiple
 * of 48), so a region can straddle two planes.
 */
public final class WorldArea {

    public static final int WIDTH = 1008;
    public static final int HEIGHT = 4032;
    public static final int PLANE_HEIGHT = 944;
    public static final int REGION_SIZE = 48;
    public static final int REGIONS_X = WIDTH / REGION_SIZE;
    public static final int REGIONS_Y = HEIGHT / REGION_SIZE;
    public static final int REGIONS = REGIONS_X * REGIONS_Y;
    public static final int TILES_PER_REGION = REGION_SIZE * REGION_SIZE;

    private WorldArea() {}

    /** {@code RegionManager.withinWorld} ({@code RegionManager.java:211-213}). */
    public static boolean withinWorld(int x, int y) {
        return x >= 0 && x < WIDTH && y >= 0 && y < HEIGHT;
    }

    /** The region holding a tile inside the world. */
    public static int region(int x, int y) {
        return (x / REGION_SIZE) * REGIONS_Y + y / REGION_SIZE;
    }

    public static int regionX(int region) {
        return region / REGIONS_Y;
    }

    public static int regionY(int region) {
        return region % REGIONS_Y;
    }

    /** A tile's place within its region, as upstream indexes {@code tiles[x % 48][y % 48]}. */
    public static int local(int x, int y) {
        return (x % REGION_SIZE) * REGION_SIZE + y % REGION_SIZE;
    }

    /** A tile coordinate packed into an int: {@code y << 10 | x}. */
    public static int pack(int x, int y) {
        return y << 10 | x;
    }

    public static int x(int packed) {
        return packed & 0x3FF;
    }

    public static int y(int packed) {
        return packed >>> 10;
    }
}
