package fastrsc.world.spawn;

/** An NPC spawn and the box it roams, {@code external/NPCLoc.java}. */
public record NpcLoc(int id, int startX, int startY, int minX, int maxX, int minY, int maxY) {}
