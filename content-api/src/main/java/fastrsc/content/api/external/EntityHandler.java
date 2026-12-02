package fastrsc.content.api.external;

import fastrsc.world.defs.Definitions;
import java.util.HashMap;
import java.util.Map;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.TelePoint;
import fastrsc.content.api.constants.Spells;

/** Upstream's {@code EntityHandler} over the world image's definitions. */
public final class EntityHandler {

    private final Definitions defs;
    /**
     * EntityHandler.java:42: every item definition by id. Content reads its size to walk the table, and
     * each element through {@link #getItemDef}, which makes it on demand.
     */
    public final java.util.List<ItemDefinition> items;
    private final Map<Integer, ItemDefinition> itemDefs = new HashMap<>();
    private final Map<Integer, NPCDef> npcs = new HashMap<>();
    private final Map<Integer, GameObjectDef> gameObjects = new HashMap<>();
    private final Map<Integer, DoorDef> doors = new HashMap<>();
    private final Map<Integer, ObjectWoodcuttingDef> woodcutting = new HashMap<>();
    private final Map<Integer, ObjectRunecraftDef> runecraft = new HashMap<>();
    private final Map<Integer, ObjectFishingDef[]> fishing = new HashMap<>();
    private final Map<Integer, ObjectMiningDef> mining = new HashMap<>();
    private final Map<Integer, ItemCookingDef> cooking = new HashMap<>();

    private final Map<Integer, ItemUnIdentHerbDef> unidentifiedHerbs = new HashMap<>();

    /** EntityHandler.java:899-901. */
    public ItemUnIdentHerbDef getItemUnIdentHerbDef(int id) {
        fastrsc.world.defs.UnidentifiedHerbDef d = defs.itemUnIdentHerb().get(id);
        return d == null ? null : unidentifiedHerbs.computeIfAbsent(id, i -> new ItemUnIdentHerbDef(d));
    }

    /** EntityHandler.java:807-809. */
    public ItemCookingDef getItemCookingDef(int id) {
        fastrsc.world.defs.CookingDef d = defs.itemCooking().get(id);
        return d == null ? null : cooking.computeIfAbsent(id, i -> new ItemCookingDef(d));
    }

    public EntityHandler(Definitions defs) {
        this.defs = defs;
        this.items = new java.util.AbstractList<>() {
            @Override
            public ItemDefinition get(int index) {
                return getItemDef(index);
            }

            @Override
            public int size() {
                return defs.items().size();
            }
        };
    }

    /** {@code EntityHandler.getItemDef}: null off the table (EntityHandler.java:834-839). */
    public ItemDefinition getItemDef(int id) {
        if (id < 0 || id >= defs.items().size()) {
            return null;
        }
        return itemDefs.computeIfAbsent(id, i -> new ItemDefinition(defs.items().get(i)));
    }

    /** {@code EntityHandler.getItemEdibleHeals}: 0 for an item that does not heal (EntityHandler.java:845-851). */
    public int getItemEdibleHeals(int id) {
        Integer heals = defs.itemEdibleHeals().get(id);
        return heals == null ? 0 : heals;
    }

    /** EntityHandler.java:769-774: null off the table. */
    public GameObjectDef getGameObjectDef(int id) {
        if (defs.scenery(id) == null) {
            return null;
        }
        return gameObjects.computeIfAbsent(id, i -> new GameObjectDef(defs.scenery(i)));
    }

    /** EntityHandler.java:751-756: null off the table. */
    public DoorDef getDoorDef(int id) {
        if (defs.boundary(id) == null) {
            return null;
        }
        return doors.computeIfAbsent(id, i -> new DoorDef(defs.boundary(i)));
    }

    /** EntityHandler.java:907-912: by position, null outside the list. */
    public NPCDef getNpcDef(int id) {
        if (defs.npc(id) == null) {
            return null;
        }
        return npcs.computeIfAbsent(id, i -> new NPCDef(defs.npc(i)));
    }

    /** EntityHandler.java:929-934. */
    public String getNpcNameLowerCase(String name) {
        if (defs.npcNamesLowerCase().contains(name)) {
            return name;
        }
        return "";
    }

    /** EntityHandler.java:940-946: null for an object that is no fishing spot; a click past its ways throws. */
    public ObjectFishingDef getObjectFishingDef(int id, int click) {
        java.util.List<fastrsc.world.defs.FishingDef> ways = defs.objectFishing().get(id);
        if (ways == null) {
            return null;
        }
        return fishing.computeIfAbsent(id, i -> {
            ObjectFishingDef[] out = new ObjectFishingDef[ways.size()];
            for (int k = 0; k < out.length; k++) {
                out[k] = new ObjectFishingDef(ways.get(k));
            }
            return out;
        })[click];
    }

    /** EntityHandler.java:968-977: a point's tele point, for its own command or any command when none is named. */
    public TelePoint getObjectTelePoint(Point location, String command) {
        fastrsc.world.defs.TelePoint point = defs.objectTelePoints().get(Definitions.tileKey(location.getX(), location.getY()));
        if (point == null) {
            return null;
        }
        if (command == null || point.command().equalsIgnoreCase(command)) {
            return new TelePoint(point.x(), point.y(), point.command());
        }
        return null;
    }

    /** EntityHandler.java:986-988. */
    public ObjectWoodcuttingDef getObjectWoodcuttingDef(int id) {
        fastrsc.world.defs.WoodcuttingDef d = defs.objectWoodcutting().get(id);
        return d == null ? null : woodcutting.computeIfAbsent(id, i -> new ObjectWoodcuttingDef(d));
    }

    private final java.util.Map<Integer, CerterDef> certers = new java.util.HashMap<>();

    /** EntityHandler.java:736-738: null for an NPC that certs nothing; one object per NPC id. */
    public CerterDef getCerterDef(int id) {
        fastrsc.world.defs.CerterDef d = defs.certers().get(id);
        return d == null ? null : certers.computeIfAbsent(id, i -> new CerterDef(d));
    }

    private final Map<Integer, ObjectHarvestingDef> harvesting = new HashMap<>();

    /** EntityHandler.java:952-954: null for an object that is not harvested; one object per id. */
    public ObjectHarvestingDef getObjectHarvestingDef(int id) {
        fastrsc.world.defs.HarvestingDef d = defs.objectHarvesting().get(id);
        return d == null ? null : harvesting.computeIfAbsent(id, i -> new ObjectHarvestingDef(d));
    }

    /** EntityHandler.java:960-962. */
    public ObjectMiningDef getObjectMiningDef(int id) {
        fastrsc.world.defs.MiningDef d = defs.objectMining().get(id);
        return d == null ? null : mining.computeIfAbsent(id, i -> new ObjectMiningDef(d));
    }

    /** EntityHandler.java:979-981. */
    public ObjectRunecraftDef getObjectRunecraftDef(int id) {
        fastrsc.world.defs.RunecraftDef d = defs.objectRunecraft().get(id);
        return d == null ? null : runecraft.computeIfAbsent(id, i -> new ObjectRunecraftDef(d));
    }

    private final Map<Integer, ItemCraftingDef> crafting = new HashMap<>();

    /** EntityHandler.java:743-745: none for an item that is not crafted. */
    public ItemCraftingDef getCraftingDef(int id) {
        fastrsc.world.defs.CraftingDef d = defs.itemCrafting().get(id);
        return d == null ? null : crafting.computeIfAbsent(id, i -> new ItemCraftingDef(d));
    }

    private final Map<Integer, FiremakingDef> firemaking = new HashMap<>();

    /** EntityHandler.java:761-763: null for logs that do not burn; one object per id. */
    public FiremakingDef getFiremakingDef(int id) {
        fastrsc.world.defs.FiremakingDef d = defs.firemaking().get(id);
        return d == null ? null : firemaking.computeIfAbsent(id, i -> new FiremakingDef(d));
    }

    private final Map<Integer, ItemArrowHeadDef> arrowHeads = new HashMap<>();

    /** EntityHandler.java:792-794. */
    public ItemArrowHeadDef getItemArrowHeadDef(int id) {
        fastrsc.world.defs.ArrowHeadDef d = defs.arrowHeads().get(id);
        return d == null ? null : arrowHeads.computeIfAbsent(id, i -> new ItemArrowHeadDef(d));
    }

    private final Map<Integer, ItemBowStringDef> bowString = new HashMap<>();

    /** EntityHandler.java:799-801. */
    public ItemBowStringDef getItemBowStringDef(int id) {
        fastrsc.world.defs.BowStringDef d = defs.bowString().get(id);
        return d == null ? null : bowString.computeIfAbsent(id, i -> new ItemBowStringDef(d));
    }

    private final Map<Integer, ItemDartTipDef> dartTips = new HashMap<>();

    /** EntityHandler.java:822-824. */
    public ItemDartTipDef getItemDartTipDef(int id) {
        fastrsc.world.defs.DartTipDef d = defs.dartTips().get(id);
        return d == null ? null : dartTips.computeIfAbsent(id, i -> new ItemDartTipDef(d));
    }

    private final Map<Integer, ItemGemDef> gems = new HashMap<>();

    /** EntityHandler.java:856-858. */
    public ItemGemDef getItemGemDef(int id) {
        fastrsc.world.defs.GemDef d = defs.gems().get(id);
        return d == null ? null : gems.computeIfAbsent(id, i -> new ItemGemDef(d));
    }

    private final Map<Integer, ItemHerbDef> herbs = new HashMap<>();

    /** EntityHandler.java:863-865. */
    public ItemHerbDef getItemHerbDef(int id) {
        fastrsc.world.defs.HerbDef d = defs.itemHerb().get(id);
        return d == null ? null : herbs.computeIfAbsent(id, i -> new ItemHerbDef(d));
    }

    private final Map<fastrsc.world.defs.HerbSecondDef, ItemHerbSecond> herbSeconds = new HashMap<>();

    /** EntityHandler.java:871-878: the first in file order for the pair. */
    public ItemHerbSecond getItemHerbSecond(int secondID, int unfinishedID) {
        for (fastrsc.world.defs.HerbSecondDef d : defs.herbSeconds()) {
            if (d.secondID() == secondID && d.unfinishedID() == unfinishedID) {
                return herbSeconds.computeIfAbsent(d, ItemHerbSecond::new);
            }
        }
        return null;
    }

    private final Map<Integer, ItemPerfectCookingDef> perfectCooking = new HashMap<>();

    /** EntityHandler.java:815-817. */
    public ItemPerfectCookingDef getItemPerfectCookingDef(int id) {
        fastrsc.world.defs.PerfectCookingDef d = defs.itemPerfectCooking().get(id);
        return d == null ? null : perfectCooking.computeIfAbsent(id, i -> new ItemPerfectCookingDef(d));
    }

    private final Map<Integer, ItemLogCutDef> logCut = new HashMap<>();

    /** EntityHandler.java:883-885. */
    public ItemLogCutDef getItemLogCutDef(int id) {
        fastrsc.world.defs.LogCutDef d = defs.logCut().get(id);
        return d == null ? null : logCut.computeIfAbsent(id, i -> new ItemLogCutDef(d));
    }

    private final Map<Integer, ItemSmithingDef> smithing = new HashMap<>();

    /** EntityHandler.java:1004-1009: by place in the table, none outside it. */
    public ItemSmithingDef getSmithingDef(int id) {
        if (id < 0 || id >= defs.itemSmithing().size()) {
            return null;
        }
        return smithing.computeIfAbsent(id, i -> new ItemSmithingDef(defs.itemSmithing().get(i)));
    }

    private final java.util.Map<fastrsc.world.defs.SpellDef, SpellDef> spellDefs = new java.util.IdentityHashMap<>();
    private fastrsc.server.player.Spells spells;

    /** The engine's spells, which the lookup by {@code Spells} constant goes through. */
    public void spells(fastrsc.server.player.Spells spells) {
        this.spells = spells;
    }

    /** EntityHandler.java:1039-1050, the engine's: the definition named as the constant is, or null. */
    public SpellDef getSpellDef(Spells spellEnum) {
        return spellDef(spells.spellDef(spellEnum.name()));
    }

    /** The view of an engine definition, one per definition, as upstream's list holds one object each. */
    public SpellDef spellDef(fastrsc.world.defs.SpellDef d) {
        return d == null ? null : spellDefs.computeIfAbsent(d, SpellDef::new);
    }
}
