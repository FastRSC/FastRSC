package fastrsc.world.spawn;

/**
 * A scenery or boundary location, {@code external/GameObjectLoc.java} as the loc files give it.
 *
 * @param type 0 for scenery, 1 for a boundary
 */
public record SceneryLoc(int id, int x, int y, int direction, int type) {}
