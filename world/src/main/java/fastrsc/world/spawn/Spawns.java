package fastrsc.world.spawn;

import java.util.List;

/**
 * What {@code WorldPopulator.populateWorld} puts in a world ({@code database/WorldPopulator.java:45-186}),
 * in upstream's order, which players see: NPC indexes follow it, and so does the order of entities in
 * each region, which decides what a view shows first.
 *
 * @param sceneryLocs every scenery and boundary location read, in load order: boundaries, then
 *     scenery, then the custom files ({@code WorldPopulator.java:69-72})
 * @param scenery the objects standing once all are registered, in registration order. A location
 *     registered where scenery already stands, or a boundary already stands facing the same way,
 *     replaces it ({@code World.java:489-498}); the replaced one is gone, its collision cleared.
 * @param sceneryIds {@code World.sceneryLocs}: the id of the last scenery registered on each tile,
 *     replaced ones included ({@code WorldPopulator.java:88-90})
 * @param npcLocs every NPC location read, after the custom files' edits ({@code WorldPopulator.java:269-303})
 * @param npcs the NPCs registered, by index
 * @param itemLocs every ground item location read; a later one on a tile replaces every earlier one
 *     there and goes to the end ({@code WorldPopulator.java:379-384})
 * @param groundItems the ground items placed in the world. An item over {@code restrict_item_id} is
 *     made but never placed ({@code GroundItem.java:96-101}), so it is not here.
 */
public record Spawns(
        List<SceneryLoc> sceneryLocs,
        List<SceneryLoc> scenery,
        SceneryIds sceneryIds,
        List<NpcLoc> npcLocs,
        List<NpcLoc> npcs,
        List<ItemLoc> itemLocs,
        List<ItemLoc> groundItems) {}
