package fastrsc.world.defs;

/**
 * {@code model/TelePoint.java}: where an object's command takes a player, from
 * {@code defs/extras/ObjectTelePoints.xml}. Coordinates are shorts, as {@code model/Point.java} keeps them.
 */
public record TelePoint(String command, short x, short y) {}
