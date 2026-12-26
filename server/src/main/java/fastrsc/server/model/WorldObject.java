package fastrsc.server.model;

import fastrsc.world.spawn.SceneryLoc;

/**
 * A registered scenery or boundary, upstream's {@code GameObject}. Identity matters: a player's view
 * holds the objects it has been sent, and an object registered again at the same place is another one.
 */
public final class WorldObject {

    public final SceneryLoc loc;
    /**
     * Upstream's {@code GameObjectLoc.perm_id}: the id of the object this one replaced in content's {@code changeloc}
     * (Functions.java:591-596), else its own; what a client before 157 is shown of a depleted rock
     * (GameStateUpdater.java:1110-1122).
     */
    public int permId;
    private boolean removed;
    /** The content module's view of this object, made the first time content reaches it. */
    public Object content;

    public WorldObject(SceneryLoc loc) {
        this(loc, false);
    }

    public WorldObject(SceneryLoc loc, boolean temporary) {
        this.loc = loc;
        this.permId = loc.id();
        this.temporary = temporary;
    }

    /** Whether it has been unregistered ({@link SceneryChanges#unregister}): out of its region, gone from the world. */
    public boolean removed() {
        return removed;
    }

    /** Marks it unregistered; only {@link SceneryChanges}, which holds the {@code hook}. */
    void unregistered(SceneryChanges.Hook hook) {
        java.util.Objects.requireNonNull(hook);
        removed = true;
    }

    public int x() {
        return loc.x();
    }

    public int y() {
        return loc.y();
    }

    public int id() {
        return loc.id();
    }

    public int direction() {
        return loc.direction();
    }

    /** 0 scenery, 1 boundary. */
    public int type() {
        return loc.type();
    }

    /**
     * Registered after the world's boot on a tile where it booted no object of its kind (a boundary: and side), as a fire
     * is: a view past its client's list is shown these last, a deliberate deviation (design §2, U257).
     */
    public final boolean temporary;
}
