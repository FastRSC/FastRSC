package fastrsc.world.defs;

import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONObject;
import org.w3c.dom.Element;

/**
 * {@code EntityHandler.load} ({@code EntityHandler.java:156-224}): the definition files of a data root,
 * read the way upstream reads them, with upstream's patches and per-config changes applied in its order.
 *
 * <p>A JSON definition file that fails part-way keeps the definitions read before the failure: upstream
 * catches the exception around the whole file and logs it ({@code EntityHandler.java:285-287}). Those
 * failures are collected in {@link Loaded#problems} rather than logged.
 */
public final class DefinitionLoader {

    private static final int MAX_LEVEL_TO_CALC_FOR = 143;

    /** {@code EntityHandler.quickTradeNpcs}: positions whose first command becomes Trade with right_click_trade. */
    private static final int[] QUICK_TRADE_NPCS = {
        1, 48, 51, 55, 56, 58, 59, 69, 75, 82, 83, 84, 85, 87, 88, 101, 103, 105, 106, 112, 113, 115, 129, 130,
        131, 141, 143, 145, 146, 149, 155, 156, 157, 165, 167, 168, 169, 173, 183, 185, 186, 187, 218, 220, 222,
        223, 228, 230, 233, 235, 250, 260, 269, 278, 280, 282, 289, 297, 308, 325, 327, 328, 329, 330, 331, 336,
        337, 371, 391, 398, 501, 514, 522, 528, 530, 532, 535, 537, 587, 616, 620, 661, 686, 687, 688, 689, 717,
        719, 720, 773, 779, 780, 788, 793, 807, 805,
    };
    private static final int GNOME_WAITER = 581;
    private static final int BLURBERRY_BARMAN = 580;
    private static final int AUBURY = 54;
    private static final int GUARD_KHAZARD = 375;
    private static final int GUARD_KHAZARD_MACE = 376;

    /** Arrows, then bolts, made wieldable with the equipment tab ({@code EntityHandler.java:465-492}). */
    private static final int[] WIELDABLE_ARROWS = {11, 574, 638, 639, 640, 641, 642, 643, 644, 645, 646, 647, 723, 1449, 1450};
    private static final int[] WIELDABLE_BOLTS = {190, 592, 786, 1452, 1451};
    /** {@code RangeUtils.WEARABLE_ARROWS_ID} and {@code WEARABLE_BOLTS_ID}. */
    private static final int WEARABLE_ARROWS_ID = 1000;
    private static final int WEARABLE_BOLTS_ID = 1001;
    /** {@code Equipment.EquipmentSlot.SLOT_AMMO}. */
    private static final int SLOT_AMMO = 12;
    /** Pickaxe: id, required level, aim, power, appearance ({@code EntityHandler.java:495-549}). */
    private static final int[][] PICKAXES = {
        {156, 1, 0, 0, 434}, {1258, 1, 7, 5, 435}, {1259, 5, 11, 8, 436},
        {1260, 20, 16, 12, 437}, {1261, 30, 23, 17, 438}, {1262, 40, 36, 26, 439},
    };
    /** Unenchanted rings made wearable ({@code EntityHandler.java:552-579}). */
    private static final int[] RINGS = {283, 284, 285, 286, 287, 543, 1321};
    /** Item id and custom appearance with custom_sprites, in upstream's order ({@code EntityHandler.java:585-728}). */
    private static final int[][] CUSTOM_APPEARANCES = {
        {87, 230}, {12, 231}, {88, 232}, {203, 233}, {204, 234}, {405, 235}, {428, 236},
        {128, 237}, {2, 238}, {129, 239}, {130, 240}, {131, 241}, {404, 242}, {433, 243},
        {1278, 244}, {795, 245},
        {214, 246}, {215, 247}, {225, 248}, {226, 249}, {227, 250}, {406, 251}, {434, 252},
        {188, 253}, {189, 253}, {648, 254}, {649, 254}, {650, 255}, {651, 255}, {652, 256}, {653, 256},
        {654, 257}, {655, 257}, {656, 258}, {657, 258},
        {66, 259}, {1, 260}, {67, 261}, {68, 262}, {69, 263}, {397, 264}, {424, 265},
        {62, 266}, {28, 267}, {63, 268}, {64, 269}, {65, 270}, {396, 271}, {423, 272}, {1447, 469},
        {560, 273}, {559, 274}, {561, 275}, {562, 276}, {564, 277}, {563, 278}, {565, 279}, {1448, 470},
        {76, 280}, {77, 281}, {78, 282}, {79, 283}, {80, 284}, {81, 285}, {426, 286},
        {827, 388}, {1088, 389}, {1089, 390}, {1090, 391}, {1091, 392}, {1092, 220},
        {1135, 388}, {1136, 389}, {1137, 390}, {1138, 391}, {1139, 392}, {1140, 393},
        {289, 405}, {302, 406}, {290, 407}, {303, 408}, {291, 409}, {304, 410}, {292, 411}, {305, 412},
        {544, 413}, {522, 414}, {597, 414},
        {1194, 415}, {852, 416}, {721, 417}, {726, 418}, {782, 419},
        {385, 420}, {1029, 421},
        {617, 422}, {616, 423}, {618, 424}, {615, 425},
        {684, 422}, {683, 423}, {685, 424}, {682, 425},
        {1418, 442}, {1419, 443}, {1420, 444}, {1421, 445}, {1422, 446}, {1423, 447}, {1424, 448},
        {1213, 465}, {1214, 464}, {1215, 463},
        {1454, 472}, {1453, 471},
        {82, 477}, {83, 478}, {84, 479}, {427, 480}, {85, 481}, {86, 482}, {398, 483},
        {1496, 485},
    };
    /** {@code Functions.ZERO_RESERVED}: a patch's way to say zero, since a zero in a patch means "keep". */
    private static final int ZERO_RESERVED = Integer.MAX_VALUE;

    /** The definitions, and what upstream would have logged as it read them. */
    public record Loaded(Definitions definitions, List<String> problems) {}

    private final Path configDir;
    private final ServerConfig config;
    private final List<String> problems = new ArrayList<>();

    private DefinitionLoader(Path configDir, ServerConfig config) {
        this.configDir = configDir;
        this.config = config;
    }

    /** The definitions under {@code configDir} (upstream's {@code conf/server}) for {@code config}. */
    public static Loaded load(Path configDir, ServerConfig config) throws IOException {
        DefinitionLoader l = new DefinitionLoader(configDir, config);
        return new Loaded(l.load(), List.copyOf(l.problems));
    }

    private Definitions load() throws IOException {
        int basedConfigData = config.game().basedConfigData();
        List<MutableNpc> npcs = new ArrayList<>();
        List<MutableNpc> npcsPatch = new ArrayList<>();
        loadNpcs(npcs, "defs/NpcDefs.json");
        loadNpcs(npcs, "defs/NpcDefsCustom.json");
        if (basedConfigData < 85) {
            Path patch = configDir.resolve("defs/NpcDefsPatch" + basedConfigData + ".json");
            if (Files.exists(patch)) {
                loadPatchNpcs(npcsPatch, patch);
                try {
                    for (int i = 0; i < npcsPatch.size(); i++) {
                        npcs.set(i, MutableNpc.patch(npcs.get(i), npcsPatch.get(i)));
                    }
                } catch (IndexOutOfBoundsException e) {
                    problems.add("npc patch: " + e);
                }
            }
        }
        customNpcConditions(npcs);
        Set<String> npcNames = new HashSet<>();
        Set<String> npcNamesLowerCase = new HashSet<>();
        for (MutableNpc n : basedConfigData < 85 ? npcsPatch : npcs) {
            npcNames.add(n.name);
        }
        for (MutableNpc n : basedConfigData < 85 ? npcsPatch : npcs) {
            npcNamesLowerCase.add(n.name.toLowerCase());
        }

        List<MutableItem> items = new ArrayList<>();
        List<MutableItem> itemsPatch = new ArrayList<>();
        loadItems(items, "defs/ItemDefs.json");
        loadItems(items, "defs/ItemDefsCustom.json");
        if (basedConfigData < 85) {
            Path patch = configDir.resolve("defs/ItemDefsPatch" + basedConfigData + ".json");
            if (Files.exists(patch)) {
                loadPatchItems(itemsPatch, patch);
                try {
                    for (int i = 0; i < itemsPatch.size(); i++) {
                        items.set(i, MutableItem.patch(items.get(i), itemsPatch.get(i)));
                    }
                } catch (IndexOutOfBoundsException e) {
                    problems.add("item patch: " + e);
                }
            }
        }
        customItemConditions(items);

        List<BoundaryDef> doors = DefsXml.array(DefsXml.root(configDir, "defs/DoorDef.xml"), BoundaryDef.class);
        List<SceneryDef> gameObjects = DefsXml.array(DefsXml.root(configDir, "defs/GameObjectDef.xml"), SceneryDef.class);
        List<PrayerDef> prayers = DefsXml.array(DefsXml.root(configDir, "defs/PrayerDef.xml"), PrayerDef.class);
        List<SpellDef> spells = spells(DefsXml.root(configDir,
                config.retro().lacksPrayers() ? "defs/SpellDefRetro.xml" : "defs/SpellDef.xml"));
        List<TileDef> tiles = DefsXml.array(DefsXml.root(configDir, "defs/TileDef.xml"), TileDef.class);

        List<HerbSecondDef> herbSeconds = DefsXml.array(extras("defs/extras/ItemHerbSecond.xml"), HerbSecondDef.class);
        Map<Integer, DartTipDef> dartTips = byId(extras("defs/extras/ItemDartTipDef.xml"), DartTipDef.class);
        Map<Integer, GemDef> gems = byId(extras("defs/extras/ItemGemDef.xml"), GemDef.class);
        Map<Integer, LogCutDef> logCut = byId(extras("defs/extras/ItemLogCutDef.xml"), LogCutDef.class);
        Map<Integer, BowStringDef> bowString = byId(extras("defs/extras/ItemBowStringDef.xml"), BowStringDef.class);
        Map<Integer, ArrowHeadDef> arrowHeads = byId(extras("defs/extras/ItemArrowHeadDef.xml"), ArrowHeadDef.class);
        Map<Integer, FiremakingDef> firemaking = byId(extras("defs/extras/FiremakingDef.xml"), FiremakingDef.class);
        Map<Integer, List<Integer>> itemAffectedTypes = frozen(DefsXml.map(extras("defs/extras/ItemAffectedTypes.xml"),
                DefsXml::intValue, e -> List.copyOf(DefsXml.intArray(e))));
        Map<Integer, UnidentifiedHerbDef> itemUnIdentHerb = byId(extras("defs/extras/ItemUnIdentHerbDef.xml"), UnidentifiedHerbDef.class);
        Map<Integer, HerbDef> itemHerb = byId(extras("defs/extras/ItemHerbDef.xml"), HerbDef.class);
        Map<Integer, Integer> itemEdibleHeals = frozen(DefsXml.map(extras("defs/extras/ItemEdibleHeals.xml"),
                DefsXml::intValue, DefsXml::intValue));
        Map<Integer, CookingDef> itemCooking = byId(extras("defs/extras/ItemCookingDef.xml"), CookingDef.class);
        Map<Integer, PerfectCookingDef> itemPerfectCooking = byId(extras("defs/extras/ItemPerfectCookingDef.xml"), PerfectCookingDef.class);
        Map<Integer, SmeltingDef> itemSmelting = byId(extras("defs/extras/ItemSmeltingDef.xml"), SmeltingDef.class);
        List<SmithingDef> itemSmithing = DefsXml.array(extras("defs/extras/ItemSmithingDef.xml"), SmithingDef.class);
        Map<Integer, CraftingDef> itemCrafting = byId(extras("defs/extras/ItemCraftingDef.xml"), CraftingDef.class);
        Map<Integer, MiningDef> objectMining = byId(extras("defs/extras/ObjectMining.xml"), MiningDef.class);
        Map<Integer, WoodcuttingDef> objectWoodcutting = frozen(DefsXml.map(extras("defs/extras/ObjectWoodcutting.xml"),
                DefsXml::intValue, e -> withWoodRates(DefsXml.object(e, WoodcuttingDef.class))));
        Map<Integer, RunecraftDef> objectRunecraft = byId(extras("defs/extras/ObjectRunecraft.xml"), RunecraftDef.class);
        Map<Integer, List<FishingDef>> objectFishing = frozen(DefsXml.map(extras("defs/extras/ObjectFishing.xml"),
                DefsXml::intValue, e -> fishingSpot(DefsXml.array(e, FishingDef.class))));
        Map<Integer, HarvestingDef> objectHarvesting = byId(extras("defs/extras/ObjectHarvesting.xml"), HarvestingDef.class);
        Map<Long, TelePoint> objectTelePoints = frozen(DefsXml.map(extras("defs/extras/ObjectTelePoints.xml"),
                e -> {
                    Point p = DefsXml.object(e, Point.class);
                    return Definitions.tileKey(p.x(), p.y());
                },
                e -> DefsXml.object(e, TelePoint.class)));
        Map<Integer, CerterDef> certers = byId(extras("defs/extras/NpcCerters.xml"), CerterDef.class);

        return new Definitions(
                frozenItems(items), frozenItems(itemsPatch), frozenNpcs(npcs), frozenNpcs(npcsPatch),
                Collections.unmodifiableSet(npcNames), Collections.unmodifiableSet(npcNamesLowerCase),
                List.copyOf(doors), List.copyOf(gameObjects), List.copyOf(prayers), List.copyOf(spells), List.copyOf(tiles),
                List.copyOf(herbSeconds), dartTips, gems, logCut, bowString, arrowHeads, firemaking, itemAffectedTypes,
                itemUnIdentHerb, itemHerb, itemEdibleHeals, itemCooking, itemPerfectCooking, itemSmelting,
                List.copyOf(itemSmithing), itemCrafting, objectMining, objectWoodcutting, objectRunecraft, objectFishing,
                objectHarvesting, objectTelePoints, certers);
    }

    /** A tile, as XStream reads the {@code Point} keys of the tele point map: shorts, as {@code model/Point.java} has them. */
    record Point(short x, short y) {}

    /**
     * {@code EntityHandler.getPath}: with old_skill_defs, the file under {@code retro/} when it, or its
     * {@code .gz}, exists ({@code EntityHandler.java:226-243}).
     */
    private Element extras(String path) throws IOException {
        if (config.retro().oldSkillDefs()) {
            int idx = path.lastIndexOf('/');
            String retro = path.substring(0, idx + 1) + "retro/" + path.substring(idx + 1);
            if (Files.exists(configDir.resolve(retro)) || Files.exists(configDir.resolve(retro + ".gz"))) {
                path = retro;
            }
        }
        return DefsXml.root(configDir, path);
    }

    private static <V extends Record> Map<Integer, V> byId(Element root, Class<V> type) {
        return frozen(DefsXml.map(root, DefsXml::intValue, e -> DefsXml.object(e, type)));
    }

    private static <K, V> Map<K, V> frozen(Map<K, V> ordered) {
        return Collections.unmodifiableMap(new LinkedHashMap<>(ordered));
    }

    // ---- JSON definitions -------------------------------------------------------------------------

    /** The array under the object's first key, in {@code JSONObject}'s own (hash) key order. */
    private static JSONArray jsonArray(Path file) throws IOException {
        // Upstream decodes in the platform charset (EntityHandler.java:247).
        JSONObject object = JsonText.object(new String(Files.readAllBytes(file)));
        return object.getJSONArray(JSONObject.getNames(object)[0]);
    }

    private void loadNpcs(List<MutableNpc> into, String name) {
        try {
            JSONArray defs = jsonArray(configDir.resolve(name));
            for (int i = 0; i < defs.length(); i++) {
                MutableNpc def = new MutableNpc();
                JSONObject npc = defs.getJSONObject(i);
                def.name = npc.getString("name");
                def.description = npc.getString("description");
                def.command1 = npc.getString("command");
                def.command2 = npc.getString("command2");
                def.attack = npc.getInt("attack");
                def.strength = npc.getInt("strength");
                def.hits = npc.getInt("hits");
                def.defense = npc.getInt("defense");
                def.ranged = npc.getBoolean("ranged") ? 1 : 0;
                def.combatLevel = npc.getInt("combatlvl");
                def.members = npc.getInt("isMembers") == 1;
                def.attackable = npc.getInt("attackable") == 1;
                def.aggressive = npc.getInt("aggressive") == 1;
                def.respawnTime = npc.getInt("respawnTime");
                int[] sprites = new int[12];
                for (int j = 0; j < 12; j++) {
                    sprites[j] = npc.getInt("sprites" + (j + 1));
                }
                def.sprites = sprites;
                def.hairColour = npc.getInt("hairColour");
                def.topColour = npc.getInt("topColour");
                def.bottomColour = npc.getInt("bottomColour");
                def.skinColour = npc.getInt("skinColour");
                def.camera1 = npc.getInt("camera1");
                def.camera2 = npc.getInt("camera2");
                def.walkModel = npc.getInt("walkModel");
                def.combatModel = npc.getInt("combatModel");
                def.combatSprite = npc.getInt("combatSprite");
                def.roundMode = npc.getInt("roundMode");
                into.add(def);
            }
        } catch (Exception e) {
            problems.add(name + ": " + e);
        }
    }

    private void loadPatchNpcs(List<MutableNpc> into, Path file) {
        try {
            JSONArray defs = jsonArray(file);
            for (int i = 0; i < defs.length(); i++) {
                JSONObject npc = defs.getJSONObject(i);
                // NPCDef(NPCDefinitionBuilder): the field initialiser gives it twelve zero sprites.
                MutableNpc def = new MutableNpc();
                def.sprites = new int[12];
                def.id = npc.getInt("id");
                def.name = npc.getString("name");
                def.description = npc.getString("description");
                def.command1 = npc.getString("command");
                def.attack = ifZeroReserve(npc.getInt("attack"));
                def.strength = ifZeroReserve(npc.getInt("strength"));
                def.hits = ifZeroReserve(npc.getInt("hits"));
                def.defense = ifZeroReserve(npc.getInt("defense"));
                def.ranged = npc.getBoolean("ranged") ? 1 : 0;
                def.combatLevel = npc.getInt("combatlvl");
                def.members = npc.getInt("isMembers") == 1;
                def.attackable = npc.getInt("attackable") == 1;
                def.aggressive = npc.getInt("aggressive") == 1;
                into.add(def);
            }
        } catch (Exception e) {
            problems.add(file.getFileName() + ": " + e);
        }
    }

    private static int ifZeroReserve(int value) {
        return value == 0 ? ZERO_RESERVED : value;
    }

    private static long ifZeroReserve(long value) {
        return value == 0 ? ZERO_RESERVED : value;
    }

    private void customNpcConditions(List<MutableNpc> npcs) {
        if (config.bank().rightClickTrade()) {
            for (int id : QUICK_TRADE_NPCS) {
                npcs.get(id).command1 = "Trade";
            }
            npcs.get(GNOME_WAITER).command2 = "Trade";
            npcs.get(BLURBERRY_BARMAN).command2 = "Trade";
            if (config.custom().wantRunecraft()) {
                npcs.get(AUBURY).command2 = "Trade";
            } else {
                npcs.get(AUBURY).command1 = "Trade";
            }
        }
        if (config.custom().wantRunecraft()) {
            npcs.get(AUBURY).command1 = "Teleport/Trade";
        }
        npcs.get(GUARD_KHAZARD).command1 = "pickpocket";
        npcs.get(GUARD_KHAZARD_MACE).command1 = "pickpocket";
    }

    private void loadItems(List<MutableItem> into, String name) {
        try {
            JSONArray defs = jsonArray(configDir.resolve(name));
            for (int i = 0; i < defs.length(); i++) {
                JSONObject item = defs.getJSONObject(i);
                MutableItem def = new MutableItem();
                def.id = item.getInt("id");
                def.name = item.getString("name");
                def.description = item.getString("description");
                def.command = item.getString("command").split(",");
                def.isFemaleOnly = item.getInt("isFemaleOnly") == 1;
                def.isMembersOnly = item.getInt("isMembersOnly") == 1;
                def.isStackable = item.getInt("isStackable") == 1;
                def.isUntradable = item.getInt("isUntradable") == 1;
                def.isWearable = item.getInt("isWearable") == 1;
                def.appearanceId = item.getInt("appearanceID");
                def.wearableId = item.getInt("wearableID");
                def.wornItemIndex = item.getInt("wearSlot");
                def.requiredLevel = item.getInt("requiredLevel");
                def.requiredSkillIndex = item.getInt("requiredSkillID");
                def.armourBonus = item.getLong("armourBonus");
                def.weaponAimBonus = item.getInt("weaponAimBonus");
                def.weaponPowerBonus = item.getInt("weaponPowerBonus");
                def.magicBonus = item.getInt("magicBonus");
                def.prayerBonus = item.getInt("prayerBonus");
                def.defaultPrice = item.getInt("basePrice");
                def.isNoteable = item.getInt("isNoteable") == 1;
                if (def.command.length == 1 && "".equals(def.command[0])) {
                    def.command = null;
                }
                into.add(def);
            }
        } catch (Exception e) {
            problems.add(name + ": " + e);
        }
    }

    private void loadPatchItems(List<MutableItem> into, Path file) {
        try {
            JSONArray defs = jsonArray(file);
            for (int i = 0; i < defs.length(); i++) {
                JSONObject item = defs.getJSONObject(i);
                MutableItem def = new MutableItem();
                def.id = item.getInt("id");
                def.name = item.getString("name");
                def.description = item.getString("description");
                def.command = item.getString("command").split(",");
                def.isStackable = item.getInt("isStackable") == 1;
                def.defaultPrice = item.getInt("basePrice");
                if (item.has("armourBonus")) {
                    def.armourBonus = ifZeroReserve(item.getLong("armourBonus"));
                }
                if (item.has("weaponAimBonus")) {
                    def.weaponAimBonus = (int) ifZeroReserve((long) item.getInt("weaponAimBonus"));
                }
                if (item.has("weaponPowerBonus")) {
                    def.weaponPowerBonus = (int) ifZeroReserve((long) item.getInt("weaponPowerBonus"));
                }
                if (item.has("magicBonus")) {
                    def.magicBonus = (int) ifZeroReserve((long) item.getInt("magicBonus"));
                }
                if (item.has("prayerBonus")) {
                    def.prayerBonus = (int) ifZeroReserve((long) item.getInt("prayerBonus"));
                }
                if (def.command.length == 1 && "".equals(def.command[0])) {
                    def.command = null;
                }
                into.add(def);
            }
        } catch (Exception e) {
            problems.add(file.getFileName() + ": " + e);
        }
    }

    private void customItemConditions(List<MutableItem> items) {
        if (config.custom().wantEquipmentTab()) {
            for (int id : WIELDABLE_ARROWS) {
                MutableItem i = items.get(id);
                i.isWearable = true;
                i.wearableId = WEARABLE_ARROWS_ID;
                i.wornItemIndex = SLOT_AMMO;
                i.requiredLevel = 1;
                i.requiredSkillIndex = 4;
            }
            for (int id : WIELDABLE_BOLTS) {
                MutableItem i = items.get(id);
                i.isWearable = true;
                i.wearableId = WEARABLE_BOLTS_ID;
                i.wornItemIndex = SLOT_AMMO;
                i.requiredLevel = 1;
                i.requiredSkillIndex = 4;
            }
            for (int[] p : PICKAXES) {
                MutableItem i = items.get(p[0]);
                i.isWearable = true;
                i.wearableId = 16;
                i.wornItemIndex = 4;
                i.requiredLevel = p[1];
                i.requiredSkillIndex = 0;
                i.weaponAimBonus = p[2];
                i.weaponPowerBonus = p[3];
                i.appearanceId = p[4];
            }
            for (int id : RINGS) {
                MutableItem i = items.get(id);
                i.isWearable = true;
                i.wearableId = 1200;
                i.wornItemIndex = 13;
                i.requiredSkillIndex = 0;
            }
        }
        if (config.custom().wantCustomSprites()) {
            for (int[] a : CUSTOM_APPEARANCES) {
                items.get(a[0]).appearanceId = a[1];
            }
        }
    }

    private static List<ItemDef> frozenItems(List<MutableItem> items) {
        List<ItemDef> out = new ArrayList<>(items.size());
        for (MutableItem i : items) {
            out.add(i.freeze());
        }
        return Collections.unmodifiableList(out);
    }

    private static List<NpcDef> frozenNpcs(List<MutableNpc> npcs) {
        List<NpcDef> out = new ArrayList<>(npcs.size());
        for (MutableNpc n : npcs) {
            out.add(n.freeze());
        }
        return Collections.unmodifiableList(out);
    }

    // ---- XML definitions with more than fields ----------------------------------------------------

    private static List<SpellDef> spells(Element root) {
        List<SpellDef> out = new ArrayList<>();
        for (Element e : DefsXml.children(root)) {
            String name = null;
            String description = null;
            int exp = 0;
            int reqLevel = 0;
            List<SpellDef.RuneCost> runes = null;
            int runeCount = 0;
            int type = 0;
            boolean members = false;
            boolean evil = false;
            for (Element f : DefsXml.children(e)) {
                switch (f.getTagName()) {
                    case "name" -> name = f.getTextContent();
                    case "description" -> description = f.getTextContent();
                    case "exp" -> exp = DefsXml.intValue(f);
                    case "reqLevel" -> reqLevel = DefsXml.intValue(f);
                    case "requiredRunes" -> {
                        List<SpellDef.RuneCost> costs = new ArrayList<>();
                        DefsXml.map(f, DefsXml::intValue, DefsXml::intValue)
                                .forEach((rune, count) -> costs.add(new SpellDef.RuneCost(rune, count)));
                        runes = List.copyOf(costs);
                    }
                    case "runeCount" -> runeCount = DefsXml.intValue(f);
                    case "type" -> type = DefsXml.intValue(f);
                    case "members" -> members = "true".equalsIgnoreCase(f.getTextContent());
                    case "evil" -> evil = "true".equalsIgnoreCase(f.getTextContent());
                    default -> throw new IllegalArgumentException("No such field SpellDef." + f.getTagName());
                }
            }
            out.add(new SpellDef(name, description, exp, reqLevel, runes, runeCount, type, members, evil));
        }
        return out;
    }

    /** {@code ObjectFishingDef.calculateFishRates} for every way of fishing one spot ({@code ObjectFishingDef.java:80-111}). */
    private static List<FishingDef> fishingSpot(List<FishingDef> read) {
        List<FishingDef> out = new ArrayList<>();
        for (FishingDef f : read) {
            List<FishDef> defs = f.defs();
            SuccessRate[] bounds = new SuccessRate[defs.size()];
            for (int i = 0; i < bounds.length; i++) {
                FishDef d = defs.get(i);
                bounds[i] = new SuccessRate(d.requiredLevel(), d.lowRate(), d.highRate());
            }
            double[][] rates = new double[defs.size()][];
            if (f.cascade() == 1) {
                double[] rateSoFar = new double[MAX_LEVEL_TO_CALC_FOR];
                for (int idx = 0; idx < defs.size(); idx++) {
                    rates[idx] = new double[MAX_LEVEL_TO_CALC_FOR];
                    for (int level = 0; level < MAX_LEVEL_TO_CALC_FOR; level++) {
                        if (level >= defs.get(idx).requiredLevel()) {
                            rateSoFar[level] += cascadeInterp(bounds, level, idx);
                            rates[idx][level] = rateSoFar[level];
                        }
                    }
                }
            } else {
                for (int idx = 0; idx < defs.size(); idx++) {
                    FishDef d = defs.get(idx);
                    rates[idx] = new double[MAX_LEVEL_TO_CALC_FOR];
                    for (int level = 0; level < MAX_LEVEL_TO_CALC_FOR; level++) {
                        if (level >= d.requiredLevel()) {
                            rates[idx][level] = interp(d.lowRate(), d.highRate(), level);
                        }
                    }
                }
            }
            List<FishDef> computed = new ArrayList<>();
            for (int idx = 0; idx < defs.size(); idx++) {
                FishDef d = defs.get(idx);
                computed.add(new FishDef(d.exp(), d.fishId(), d.requiredLevel(), d.lowRate(), d.highRate(), bounds[idx],
                        new RateTable(rates[idx])));
            }
            out.add(new FishingDef(f.baitId(), List.copyOf(computed), f.netId(), f.depletion(), f.respawnTime(), f.cascade()));
        }
        return List.copyOf(out);
    }

    /** {@code ObjectWoodcuttingDef.calculateWoodRates}. */
    private static WoodcuttingDef withWoodRates(WoodcuttingDef d) {
        int req = d.requiredLevel();
        return new WoodcuttingDef(d.exp(), d.fell(), d.logId(), req, d.respawnTime(),
                d.lowBronze(), d.highBronze(), rates(d.lowBronze(), d.highBronze(), req),
                d.lowIron(), d.highIron(), rates(d.lowIron(), d.highIron(), req),
                d.lowSteel(), d.highSteel(), rates(d.lowSteel(), d.highSteel(), req),
                d.lowBlack(), d.highBlack(), rates(d.lowBlack(), d.highBlack(), req),
                d.lowMithril(), d.highMithril(), rates(d.lowMithril(), d.highMithril(), req),
                d.lowAdamantite(), d.highAdamantite(), rates(d.lowAdamantite(), d.highAdamantite(), req),
                d.lowRune(), d.highRune(), rates(d.lowRune(), d.highRune(), req),
                d.lowDragon(), d.highDragon(), rates(d.lowDragon(), d.highDragon(), req));
    }

    private static RateTable rates(int low, int high, int requiredLevel) {
        double[] r = new double[MAX_LEVEL_TO_CALC_FOR];
        for (int level = 0; level < MAX_LEVEL_TO_CALC_FOR; level++) {
            if (level >= requiredLevel) {
                r[level] = interp(low, high, level);
            }
        }
        return new RateTable(r);
    }

    /** {@code Formulae.interp} ({@code util/rsc/Formulae.java:369-373}). */
    static double interp(double low, double high, int level) {
        int value = (int) (Math.floor(low * (99 - level) / 98) + Math.floor(high * (level - 1) / 98) + 1);
        return Math.min(Math.max(value / 256D, 0), 1);
    }

    /** {@code Formulae.cascadeInterp} ({@code util/rsc/Formulae.java:383-395}). */
    static double cascadeInterp(SuccessRate[] bounds, int level, int index) {
        double rate = 1D;
        for (int i = 0; i < bounds.length; i++) {
            if (i == index) {
                rate = rate * interp(bounds[i].lowRate(), bounds[i].highRate(), level);
                return rate;
            }
            if (level >= bounds[i].requiredLevel()) {
                rate = rate * (1 - interp(bounds[i].lowRate(), bounds[i].highRate(), level));
            }
        }
        return 0;
    }

    // ---- mutable forms, as upstream's objects are while loading -----------------------------------

    private static final class MutableItem {
        String[] command;
        String description;
        String name;
        boolean isFemaleOnly;
        boolean isMembersOnly;
        boolean isStackable;
        boolean isUntradable;
        boolean isWearable;
        int appearanceId;
        long armourBonus;
        int defaultPrice;
        int id;
        int magicBonus;
        int prayerBonus;
        int requiredLevel;
        int requiredSkillIndex;
        int weaponAimBonus;
        int weaponPowerBonus;
        int wearableId;
        int wornItemIndex;
        boolean isNoteable;

        /**
         * {@code Functions.patchObject} ({@code plugins/Functions.java:1202-1232}): an object field from
         * the patch unless it is null; a primitive from the patch unless it is zero or false, and
         * {@code ZERO_RESERVED} there means zero. So a patch can never turn a flag off.
         */
        static MutableItem patch(MutableItem base, MutableItem diff) {
            MutableItem r = new MutableItem();
            r.command = diff.command != null ? diff.command : base.command;
            r.description = diff.description != null ? diff.description : base.description;
            r.name = diff.name != null ? diff.name : base.name;
            r.isFemaleOnly = diff.isFemaleOnly || base.isFemaleOnly;
            r.isMembersOnly = diff.isMembersOnly || base.isMembersOnly;
            r.isStackable = diff.isStackable || base.isStackable;
            r.isUntradable = diff.isUntradable || base.isUntradable;
            r.isWearable = diff.isWearable || base.isWearable;
            r.appearanceId = patched(diff.appearanceId, base.appearanceId);
            r.armourBonus = diff.armourBonus != 0 ? (diff.armourBonus == ZERO_RESERVED ? 0 : diff.armourBonus) : base.armourBonus;
            r.defaultPrice = patched(diff.defaultPrice, base.defaultPrice);
            r.id = patched(diff.id, base.id);
            r.magicBonus = patched(diff.magicBonus, base.magicBonus);
            r.prayerBonus = patched(diff.prayerBonus, base.prayerBonus);
            r.requiredLevel = patched(diff.requiredLevel, base.requiredLevel);
            r.requiredSkillIndex = patched(diff.requiredSkillIndex, base.requiredSkillIndex);
            r.weaponAimBonus = patched(diff.weaponAimBonus, base.weaponAimBonus);
            r.weaponPowerBonus = patched(diff.weaponPowerBonus, base.weaponPowerBonus);
            r.wearableId = patched(diff.wearableId, base.wearableId);
            r.wornItemIndex = patched(diff.wornItemIndex, base.wornItemIndex);
            r.isNoteable = diff.isNoteable || base.isNoteable;
            return r;
        }

        ItemDef freeze() {
            return new ItemDef(command == null ? null : List.copyOf(Arrays.asList(command)), description, name, isFemaleOnly,
                    isMembersOnly, isStackable, isUntradable, isWearable, appearanceId, armourBonus, defaultPrice, id,
                    magicBonus, prayerBonus, requiredLevel, requiredSkillIndex, weaponAimBonus, weaponPowerBonus, wearableId,
                    wornItemIndex, isNoteable);
        }
    }

    private static int patched(int diff, int base) {
        return diff != 0 ? (diff == ZERO_RESERVED ? 0 : diff) : base;
    }

    private static final class MutableNpc {
        String name;
        String description;
        boolean aggressive;
        int attack;
        boolean attackable;
        boolean members;
        int bottomColour;
        int camera1;
        int camera2;
        String command1;
        String command2;
        int defense;
        int ranged;
        int hairColour;
        int hits;
        int respawnTime;
        int skinColour;
        int[] sprites;
        int strength;
        int combatLevel;
        int topColour;
        int walkModel;
        int combatModel;
        int combatSprite;
        int roundMode;
        int id;

        /**
         * {@code Functions.patchObject} on {@code NPCDef}: its three flags are {@code Boolean} objects,
         * so the patch's always win, false included; and the patch's twelve zero sprites, being an
         * object, replace the base's.
         */
        static MutableNpc patch(MutableNpc base, MutableNpc diff) {
            MutableNpc r = new MutableNpc();
            r.name = diff.name != null ? diff.name : base.name;
            r.description = diff.description != null ? diff.description : base.description;
            r.aggressive = diff.aggressive;
            r.attack = patched(diff.attack, base.attack);
            r.attackable = diff.attackable;
            r.members = diff.members;
            r.bottomColour = patched(diff.bottomColour, base.bottomColour);
            r.camera1 = patched(diff.camera1, base.camera1);
            r.camera2 = patched(diff.camera2, base.camera2);
            r.command1 = diff.command1 != null ? diff.command1 : base.command1;
            r.command2 = diff.command2 != null ? diff.command2 : base.command2;
            r.defense = patched(diff.defense, base.defense);
            r.ranged = patched(diff.ranged, base.ranged);
            r.hairColour = patched(diff.hairColour, base.hairColour);
            r.hits = patched(diff.hits, base.hits);
            r.respawnTime = patched(diff.respawnTime, base.respawnTime);
            r.skinColour = patched(diff.skinColour, base.skinColour);
            r.sprites = diff.sprites != null ? diff.sprites : base.sprites;
            r.strength = patched(diff.strength, base.strength);
            r.combatLevel = patched(diff.combatLevel, base.combatLevel);
            r.topColour = patched(diff.topColour, base.topColour);
            r.walkModel = patched(diff.walkModel, base.walkModel);
            r.combatModel = patched(diff.combatModel, base.combatModel);
            r.combatSprite = patched(diff.combatSprite, base.combatSprite);
            r.roundMode = patched(diff.roundMode, base.roundMode);
            r.id = patched(diff.id, base.id);
            return r;
        }

        NpcDef freeze() {
            List<Integer> s = new ArrayList<>(sprites.length);
            for (int v : sprites) {
                s.add(v);
            }
            return new NpcDef(name, description, aggressive, attack, attackable, members, bottomColour, camera1, camera2,
                    command1, command2, defense, ranged, hairColour, hits, respawnTime, skinColour, List.copyOf(s), strength,
                    combatLevel, topColour, walkModel, combatModel, combatSprite, roundMode, id);
        }
    }
}
