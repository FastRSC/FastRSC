package fastrsc.content.api.model.entity;

import fastrsc.content.api.external.DoorDef;
import fastrsc.content.api.external.GameObjectDef;
import fastrsc.content.api.external.GameObjectLoc;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.world.World;
import fastrsc.server.model.WorldObject;

/**
 * Upstream's {@code GameObject} (model/entity/GameObject.java): a piece of scenery or a boundary, a view
 * over the engine's registered object.
 */
public class GameObject extends Entity {

    private final GameObjectLoc loc;
    /** The engine's object once registered; null before. */
    private WorldObject o;

    /** The view of an engine object: {@link World#gameObject} makes one per object. */
    public GameObject(World world, WorldObject o) {
        super(world);
        this.o = o;
        this.loc = new GameObjectLoc(o.id(), Point.location(o.x(), o.y()), o.direction(), o.type());
        o.content = this;
    }

    /** GameObject.java:27-34: not in the world until registered. */
    public GameObject(World world, GameObjectLoc loc) {
        super(world);
        this.loc = loc;
    }

    /** GameObject.java:36-38. */
    public GameObject(World world, Point location, int id, int direction, int type) {
        this(world, new GameObjectLoc(id, location.getX(), location.getY(), direction, type));
    }

    /** GameObject.java:40-42: with the id it stands in for, which only a retro client's rocks show (GameStateUpdater.java:1111-1121). */
    public GameObject(World world, Point location, int id, int perm_id, int direction, int type) {
        this(world, new GameObjectLoc(id, perm_id, location.getX(), location.getY(), direction, type));
    }

    /** The engine's object this views, or null while unregistered. */
    public WorldObject engine() {
        return o;
    }

    /** The engine's object {@code World.registerGameObject} made for this one. */
    public void registered(WorldObject o) {
        this.o = o;
        o.content = this;
    }

    @Override
    public int getID() {
        return loc.getId();
    }

    /** Entity.getLocation: null until registered (World.java:508). */
    @Override
    public Point getLocation() {
        return o == null ? null : Point.location(o.x(), o.y());
    }

    @Override
    public int getX() {
        return getLocation().getX();
    }

    @Override
    public int getY() {
        return getLocation().getY();
    }

    public int getDirection() {
        return loc.getDirection();
    }

    /** GameObject.java:197-199. */
    public DoorDef getDoorDef() {
        return getWorld().getServer().getEntityHandler().getDoorDef(getID());
    }

    /** GameObject.java:201-203. */
    public GameObjectDef getGameObjectDef() {
        return getWorld().getServer().getEntityHandler().getGameObjectDef(getID());
    }

    public GameObjectLoc getLoc() {
        return loc;
    }

    /** 0 scenery, 1 boundary (GameObject.java:213-215). */
    public int getType() {
        return loc.getType();
    }

    /** GameObject.java:178-183. */
    @Override
    public String toString() {
        return getType() + ":id = " + getID() + "; dir = " + getDirection() + "; location = " + getLocation().toString() + ";";
    }

    /** GameObject.java:217-219. */
    public boolean isBoundary() {
        return getType() == 1;
    }

    /** GameObject.java:221-223. */
    public boolean isScenery() {
        return getType() == 0;
    }

    /** GameObject.java:48-112: the corners of the tiles the object covers, a door's both sides. */
    public final Point[] getObjectBoundary() {
        int dir = getDirection();
        int minX = getX();
        int minY = getY();
        int maxX = minX;
        int maxY = minY;
        if (isScenery()) {
            int worldWidth;
            int worldHeight;
            if (dir != 0 && dir != 4) {
                worldWidth = getGameObjectDef().getHeight();
                worldHeight = getGameObjectDef().getWidth();
            } else {
                worldHeight = getGameObjectDef().getHeight();
                worldWidth = getGameObjectDef().getWidth();
            }
            maxX = worldWidth + getX() - 1;
            maxY = worldHeight + getY() - 1;

            if (getGameObjectDef().getType() == 2 || getGameObjectDef().getType() == 3) {
                if (dir == 0) {
                    ++worldWidth;
                    --minX;
                }
                if (dir == 2) {
                    ++worldHeight;
                }
                if (dir == 6) {
                    --minY;
                    ++worldHeight;
                }
                if (dir == 4) {
                    ++worldWidth;
                }
                maxX = worldWidth + getX() - 1;
                maxY = worldHeight + getY() - 1;
            }
        } else if (isBoundary()) {
            if (dir == 0) {
                minX = getX();
                minY = getY() - 1;
                maxX = getX();
                maxY = getY();
            } else if (dir != 1) {
                minX = getX();
                minY = getY();
                maxX = getX();
                maxY = getY();
                if (dir == 3 || dir == 2) {
                    minX = getX() - 1;
                    minY = getY() - 1;
                    maxX = getX() + 1;
                    maxY = getY() + 1;
                }
            } else {
                minX = getX() - 1;
                minY = getY();
                maxX = getX();
                maxY = getY();
            }
        }
        return new Point[]{Point.location(minX, minY), Point.location(maxX, maxY)};
    }

    /** GameObject.java:115-127. */
    private java.util.ArrayList<Point> extrapolateAllCoveredCoordinates(Point[] bounds) {
        java.util.ArrayList<Point> extrapolated = new java.util.ArrayList<>();
        int xValues = Math.abs(bounds[0].getX() - bounds[1].getX()) + 1;
        int yValues = Math.abs(bounds[0].getY() - bounds[1].getY()) + 1;
        int smallerX = Math.min(bounds[0].getX(), bounds[1].getX());
        int smallerY = Math.min(bounds[0].getY(), bounds[1].getY());
        for (int x = 0; x < xValues; x++) {
            for (int y = 0; y < yValues; y++) {
                extrapolated.add(new Point(smallerX + x, smallerY + y));
            }
        }
        return extrapolated;
    }

    /** GameObject.java:130-143. */
    public Point closestBound(Point point) {
        java.util.ArrayList<Point> objectPoints = extrapolateAllCoveredCoordinates(getObjectBoundary());
        if (objectPoints.size() == 0) return null;
        Point closest = objectPoints.get(objectPoints.size() - 1);
        int closestTotal = Math.abs(closest.getX() - point.getX()) + Math.abs(closest.getY() - point.getY());
        for (Point objectPoint : objectPoints) {
            int current = Math.abs(objectPoint.getX() - point.getX()) + Math.abs(objectPoint.getY() - point.getY());
            if (current < closestTotal) {
                closestTotal = current;
                closest = objectPoint;
            }
        }
        return closest;
    }

    /** Entity.java:116-118: never set for scenery or a ground item, so 0 (Entity.java:20). */
    @Override
    public int getIndex() {
        return 0;
    }

    /** Entity.java:163-165: taken out of the world; one not yet registered is not. */
    @Override
    public boolean isRemoved() {
        return o != null && o.removed();
    }

    /** GameObject.java:166-175. */
    @Override
    public boolean equals(Object other) {
        if (other instanceof GameObject go) {
            return go.getLocation().equals(getLocation()) && go.getID() == getID() && go.getDirection() == getDirection() && go.getType() == getType();
        }
        return false;
    }

    /** GameObject.java:44-46. */
    public GameObject(World world, Point location, int id, int direction, int type, String owner) {
        this(world, new GameObjectLoc(id, location.getX(), location.getY(), direction, type, owner));
    }

    /** GameObject.java:185-187. */
    public String getOwner() {
        return loc.getOwner();
    }
}
