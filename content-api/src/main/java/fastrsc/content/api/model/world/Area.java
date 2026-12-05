package fastrsc.content.api.model.world;

import fastrsc.content.api.model.Point;

/** Upstream's {@code Area} (model/world/Area.java): a box, its bounds exclusive. */
public class Area {

    private final int minX;
    private final int maxX;
    private final int minY;
    private final int maxY;
    private final String name;

    /** Area.java:11-16. */
    public Area(int minX, int maxX, int minY, int maxY) {
        this(minX, maxX, minY, maxY, null);
    }

    /** Area.java:18-24. */
    public Area(int minX, int maxX, int minY, int maxY, String areaName) {
        this.minX = minX;
        this.maxX = maxX;
        this.minY = minY;
        this.maxY = maxY;
        this.name = areaName;
    }

    public String getName() {
        return name;
    }

    public int getMinX() {
        return minX;
    }

    public int getMaxX() {
        return maxX;
    }

    public int getMinY() {
        return minY;
    }

    public int getMaxY() {
        return maxY;
    }

    /** Area.java:62-68. */
    public boolean inBounds(Point p) {
        int x = p.getX();
        int y = p.getY();
        return x > minX && x < maxX && y > minY && y < maxY;
    }
}
