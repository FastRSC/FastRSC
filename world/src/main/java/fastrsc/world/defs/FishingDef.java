package fastrsc.world.defs;

import java.util.List;

/**
 * One way to fish a spot, {@code external/ObjectFishingDef.java}, from {@code defs/extras/ObjectFishing.xml}.
 *
 * @param defs the catches, highest level first: with {@code cascade == 1} each one's chance is taken
 *     from what the ones before it leave ({@code ObjectFishingDef.java:90-99})
 */
public record FishingDef(int baitId, List<FishDef> defs, int netId, int depletion, int respawnTime, int cascade) {}
