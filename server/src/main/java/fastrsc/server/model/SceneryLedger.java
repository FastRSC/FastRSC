package fastrsc.server.model;

import fastrsc.server.digest.Canon;
import fastrsc.server.digest.Digest;
import fastrsc.world.spawn.SceneryLoc;

/**
 * The digest's scenery category (record/replay §10.6): the wrapping sum of a term per object
 * registered minus per object unregistered since boot, and the net count.
 */
public final class SceneryLedger {

    private final Canon canon = new Canon();
    private long sum;
    private long count;
    private boolean kept = true;

    /** Keeps nothing from now on: a world without the test capability has no digest to keep it for. */
    public void off() {
        kept = false;
    }

    public void registered(SceneryLoc o) {
        if (kept) {
            sum += term(o);
            count++;
        }
    }

    public void unregistered(SceneryLoc o) {
        if (kept) {
            sum -= term(o);
            count--;
        }
    }

    /** {@code XXH64(11, x, y, type, id, direction)}, the object's own location. */
    private long term(SceneryLoc o) {
        canon.reset();
        canon.writeVarint(o.x());
        canon.writeVarint(o.y());
        canon.writeVarint(o.type());
        canon.writeVarint(o.id());
        canon.writeVarint(o.direction());
        return canon.hash(Digest.SCENERY);
    }

    public long sum() {
        return sum;
    }

    public long count() {
        return count;
    }
}
