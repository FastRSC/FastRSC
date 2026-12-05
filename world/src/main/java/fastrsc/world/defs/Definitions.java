package fastrsc.world.defs;

import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Every definition {@code EntityHandler.load} reads ({@code EntityHandler.java:156-224}), one
 * component per field of upstream's {@code EntityHandler}, named after it.
 *
 * <p>Items and NPCs are lists in load order, and upstream looks them up by position
 * ({@code EntityHandler.java:834-912}): an item's {@code id} field is not where it is found. The
 * keyed maps are lookups only; nothing upstream walks them in an order that shows.
 *
 * @param itemsPatch and {@code npcsPatch}: the patch definitions for configs older than 85, applied to
 *     {@code items} and {@code npcs} by position; empty otherwise
 * @param npcNames the NPC names, from {@code npcsPatch} for configs older than 85, else from {@code npcs}
 *     ({@code EntityHandler.java:337-344})
 */
public record Definitions(
        List<ItemDef> items,
        List<ItemDef> itemsPatch,
        List<NpcDef> npcs,
        List<NpcDef> npcsPatch,
        Set<String> npcNames,
        Set<String> npcNamesLowerCase,
        List<BoundaryDef> doors,
        List<SceneryDef> gameObjects,
        List<PrayerDef> prayers,
        List<SpellDef> spells,
        List<TileDef> tiles,
        List<HerbSecondDef> herbSeconds,
        Map<Integer, DartTipDef> dartTips,
        Map<Integer, GemDef> gems,
        Map<Integer, LogCutDef> logCut,
        Map<Integer, BowStringDef> bowString,
        Map<Integer, ArrowHeadDef> arrowHeads,
        Map<Integer, FiremakingDef> firemaking,
        Map<Integer, List<Integer>> itemAffectedTypes,
        Map<Integer, UnidentifiedHerbDef> itemUnIdentHerb,
        Map<Integer, HerbDef> itemHerb,
        Map<Integer, Integer> itemEdibleHeals,
        Map<Integer, CookingDef> itemCooking,
        Map<Integer, PerfectCookingDef> itemPerfectCooking,
        Map<Integer, SmeltingDef> itemSmelting,
        List<SmithingDef> itemSmithing,
        Map<Integer, CraftingDef> itemCrafting,
        Map<Integer, MiningDef> objectMining,
        Map<Integer, WoodcuttingDef> objectWoodcutting,
        Map<Integer, RunecraftDef> objectRunecraft,
        Map<Integer, List<FishingDef>> objectFishing,
        Map<Integer, HarvestingDef> objectHarvesting,
        Map<Long, TelePoint> objectTelePoints,
        Map<Integer, CerterDef> certers) {

    /** {@code EntityHandler.getItemDef}: by position in load order, null outside the list. */
    public ItemDef item(int index) {
        return index < 0 || index >= items.size() ? null : items.get(index);
    }

    /** {@code EntityHandler.getNpcDef}: by position in load order, null outside the list. */
    public NpcDef npc(int index) {
        return index < 0 || index >= npcs.size() ? null : npcs.get(index);
    }

    /** {@code EntityHandler.getDoorDef}. */
    public BoundaryDef boundary(int id) {
        return id < 0 || id >= doors.size() ? null : doors.get(id);
    }

    /** {@code EntityHandler.getGameObjectDef}. */
    public SceneryDef scenery(int id) {
        return id < 0 || id >= gameObjects.size() ? null : gameObjects.get(id);
    }

    /** {@code EntityHandler.getTileDef}. */
    public TileDef tile(int id) {
        return id < 0 || id >= tiles.size() ? null : tiles.get(id);
    }

    /** The key {@link #objectTelePoints} holds a tile's tele point under. */
    public static long tileKey(int x, int y) {
        return (long) x << 32 | (y & 0xFFFFFFFFL);
    }
}
