package fastrsc.content.api.model.world.region;

import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code RegionManager} (com/openrsc/server/model/world/region/RegionManager.java): the world's
 * 48-tile regions, the engine's ({@code Regions}).
 */
public class RegionManager {

    private final World world;

    public RegionManager(World world) {
        this.world = world;
    }

    /** RegionManager.java:198-202. */
    public Region getRegion(int x, int y) {
        return new Region(world, x / fastrsc.world.map.WorldArea.REGION_SIZE, y / fastrsc.world.map.WorldArea.REGION_SIZE);
    }

    /** RegionManager.java:204-206. */
    public Region getRegion(Point objectCoordinates) {
        return getRegion(objectCoordinates.getX(), objectCoordinates.getY());
    }
}
