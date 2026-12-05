package fastrsc.content.api.model.entity;

import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.model.world.region.Region;
import java.util.HashMap;
import java.util.Map;

/**
 * Upstream's {@code Entity} (model/entity/Entity.java), as ported content reaches it: the world and the
 * attributes, which are content's state alone. A view's subclass supplies the location from the engine.
 */
public abstract class Entity {

    private final World world;
    private final Map<String, Object> attributes;


    protected Entity(World world) {
        this(world, new HashMap<>());
    }

    /** An entity whose attributes are the engine mob's, which core reads too. */
    protected Entity(World world, Map<String, Object> attributes) {
        this.world = world;
        this.attributes = attributes;
    }

    /** Entity.java:54-56. */
    public boolean withinRange(GameObject gameObject, int radius) {
        return withinRange(gameObject.closestBound(getLocation()), radius);
    }

    /** Entity.java:62-66: the square, not the distance. */
    public boolean withinRange(Point point, int radius) {
        int xDiff = Math.abs(getLocation().getX() - point.getX());
        int yDiff = Math.abs(getLocation().getY() - point.getY());
        return xDiff <= radius && yDiff <= radius;
    }

    /** Entity.java:58-60. */
    public boolean withinRange(Entity e, int radius) {
        return withinRange(e.getLocation(), radius);
    }

    /** Entity.java:78-81. */
    @SuppressWarnings("unchecked")
    public <T> T getAttribute(String string) {
        return (T) attributes.get(string);
    }

    /** Entity.java:83-90. */
    @SuppressWarnings("unchecked")
    public <T> T getAttribute(String string, T fail) {
        T object = (T) attributes.get(string);
        if (object != null) {
            return object;
        }
        return fail;
    }

    public void removeAttribute(String string) {
        attributes.remove(string);
    }

    public void setAttribute(String string, Object object) {
        attributes.put(string, object);
    }

    public final World getWorld() {
        return world;
    }

    public ServerConfiguration getConfig() {
        return world.getServer().getConfig();
    }

    public abstract int getID();

    public abstract int getIndex();

    public abstract Point getLocation();

    /** Entity.java:138-140: the region of the entity's tile, which its every move updates (Entity.java:128-131). */
    public Region getRegion() {
        return world.getRegionManager().getRegion(getLocation());
    }

    public int getX() {
        return getLocation().getX();
    }

    public int getY() {
        return getLocation().getY();
    }

    /** Entity.java:197-199: the type the NPC constructor gives. */
    public boolean isNpc() {
        return this instanceof fastrsc.content.api.model.entity.npc.Npc;
    }

    public abstract boolean isRemoved();

    /** Entity.java:193-195: the type the player constructor gives. */
    public boolean isPlayer() {
        return this instanceof fastrsc.content.api.model.entity.player.Player;
    }

    /** Entity.java:68-70. */
    public boolean withinRange90Deg(Entity e, int radius) {
        return withinRange90Deg(e.getLocation(), radius);
    }

    /** Entity.java:72-76: along a row or a column only. */
    public boolean withinRange90Deg(Point point, int radius) {
        int xDiff = Math.abs(getLocation().getX() - point.getX());
        int yDiff = Math.abs(getLocation().getY() - point.getY());
        return xDiff <= radius && yDiff == 0 || xDiff == 0 && yDiff <= radius;
    }
}
