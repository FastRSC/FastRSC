package fastrsc.world.spawn;

/** A ground item spawn, {@code external/ItemLoc.java}. */
public record ItemLoc(int id, int x, int y, int amount, int respawnTime) {}
