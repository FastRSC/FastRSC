package fastrsc.content.api.external;

import fastrsc.content.api.model.Point;

/** Upstream's {@code GameObjectLoc} (external/GameObjectLoc.java): where a piece of scenery or a boundary stands. */
public class GameObjectLoc {

    public int direction;
    public int id;
    /** The id normally at the place, when this replaces it. */
    public int perm_id;
    /** 0 scenery, 1 boundary. */
    public int type;
    public Point location;

    private String owner = null;

    public GameObjectLoc() {}

    public GameObjectLoc(int id, Point location, int direction, int type) {
        this(id, location, direction, type, null);
    }

    public GameObjectLoc(int id, int x, int y, int direction, int type) {
        this(id, x, y, direction, type, null);
    }

    public GameObjectLoc(int id, int perm_id, int x, int y, int direction, int type) {
        this(id, perm_id, new Point(x, y), direction, type, null);
    }

    public GameObjectLoc(int id, int x, int y, int direction, int type, String owner) {
        this(id, new Point(x, y), direction, type, owner);
    }

    public GameObjectLoc(int id, Point location, int direction, int type, String owner) {
        this(id, id, location, direction, type, owner);
    }

    public GameObjectLoc(int id, int perm_id, Point location, int direction, int type, String owner) {
        this.id = id;
        this.perm_id = perm_id;
        this.location = location;
        this.direction = direction;
        this.type = type;
        this.owner = owner;
    }

    public final String getOwner() {
        return owner;
    }

    public final int getDirection() {
        return direction;
    }

    public final int getId() {
        return id;
    }

    public final int getPermId() {
        return perm_id;
    }

    public final int getType() {
        return type;
    }

    public final Point getLocation() {
        return location;
    }

    public final int getX() {
        return location.getX();
    }

    public final int getY() {
        return location.getY();
    }
}
