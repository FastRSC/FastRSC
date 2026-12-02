package fastrsc.content.api.model;

/** Upstream's {@code TimePoint} (com/openrsc/server/model/TimePoint.java): a tile and a timestamp. */
public class TimePoint extends Point {

    protected long timestamp;
    protected Point point;

    /** TimePoint.java:12-14: the coordinates taken as shorts. */
    public TimePoint(int x, int y, long timestamp) {
        this((short) x, (short) y, timestamp);
    }

    /** TimePoint.java:16-21. */
    public TimePoint(short x, short y, long timestamp) {
        this.x = x;
        this.y = y;
        this.timestamp = timestamp;
        point = Point.location(x, y);
    }

    /** TimePoint.java:23-25. */
    public final long getTimestamp() {
        return timestamp;
    }

    /** TimePoint.java:27. */
    public final Point getLocation() {
        return this.point;
    }
}
