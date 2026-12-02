package fastrsc.world.reference;

import static fastrsc.world.reference.ReferenceWorld.call;
import static fastrsc.world.reference.ReferenceWorld.get;

import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.SpellDef;
import fastrsc.world.map.Landscape;
import fastrsc.world.map.WorldArea;
import fastrsc.world.spawn.ItemLoc;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SceneryLoc;
import fastrsc.world.spawn.Spawns;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.lang.reflect.RecordComponent;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.time.Month;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.Collection;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** fastrsc's config and world image against the reference's loaded state, field by field. */
final class ImageDiff {

    /** Fields of upstream's ServerConfiguration that no key sets ({@code ServerConfiguration.java:22-363}). */
    static final Set<String> CONFIG_NOT_FROM_KEYS = Set.of("DEBUG", "AVATAR_DIR", "MESSAGE_PREFIX", "BAD_SYNTAX_PREFIX",
            "CONFIG_DIR", "START_TIME", "IGNORED_NETWORK_EXCEPTIONS", "NETWORK_CONNECTION_RESET_EXCEPTIONS",
            "deprecatedKeys", "serverProps", "configFile", "LOGGER");
    /** Fields of upstream's EntityHandler that are not loaded definitions. */
    static final Set<String> HANDLER_NOT_DEFINITIONS = Set.of("server", "persistenceManager", "quickTradeNpcs");

    private final Diff diff = new Diff();
    private final ReferenceWorld ref;

    ImageDiff(ReferenceWorld ref) {
        this.ref = ref;
    }

    Diff diff() {
        return diff;
    }

    // ---- config -----------------------------------------------------------------------------------

    /** The upstream field names of ServerConfiguration, from its source at the pinned commit. */
    static List<String> upstreamConfigFields(Path upstreamServer) throws IOException {
        String src = Files.readString(upstreamServer.resolve("src/com/openrsc/server/ServerConfiguration.java"));
        src = src.substring(0, src.indexOf("void initConfig("));
        Pattern p = Pattern.compile("(?m)^\\s*(?:public|private|protected)?\\s*(?:final\\s+)?[A-Za-z<>\\[\\]]+\\s+([A-Za-z_0-9]+)\\s*(?:=[^;]*)?;");
        List<String> out = new ArrayList<>();
        for (Matcher m = p.matcher(src); m.find(); ) {
            out.add(m.group(1));
        }
        return out;
    }

    static String camel(String field) {
        if (!field.contains("_") && !field.equals(field.toUpperCase())) {
            return field;
        }
        StringBuilder b = new StringBuilder();
        boolean up = false;
        for (char c : field.toLowerCase().toCharArray()) {
            if (c == '_') {
                up = b.length() > 0;
            } else {
                b.append(up ? Character.toUpperCase(c) : c);
                up = false;
            }
        }
        return b.toString();
    }

    void settings(ConfSettings mine) {
        Object props = get(ref.config(), "serverProps");
        diff.compare("settings", "settings", Canon.of(get(props, "settings")), Canon.of(mine.values()));
    }

    void config(ServerConfig mine, List<String> upstreamFields) {
        Map<String, Object> components = new TreeMap<>();
        for (RecordComponent section : ServerConfig.class.getRecordComponents()) {
            if (section.getName().equals("configFile")) {
                continue;
            }
            Record r = (Record) invoke(section, mine);
            for (RecordComponent c : r.getClass().getRecordComponents()) {
                components.put(c.getName(), invoke(c, r));
            }
        }
        Object cfg = ref.config();
        Set<String> matched = new LinkedHashSet<>();
        for (String field : upstreamFields) {
            if (CONFIG_NOT_FROM_KEYS.contains(field)) {
                continue;
            }
            String name = camel(field);
            if (!components.containsKey(name)) {
                diff.add("config", field + ": no fastrsc component " + name);
                continue;
            }
            matched.add(name);
            Object refValue = get(cfg, field);
            Object mineValue = components.get(name);
            switch (field) {
                case "PRIDE_MONTH" -> {
                    // Upstream ANDs the key with June at parse time; the reference does so on its game clock.
                    long now = (Long) call(ref.server(), "now");
                    boolean june = Instant.ofEpochMilli(now).atZone(ZoneId.systemDefault()).getMonth() == Month.JUNE;
                    mineValue = (Boolean) mineValue && june;
                }
                case "SERVER_PORT" -> {
                    // The embedded reference binds port 0 and writes the port it got back (its Server.java:689-690).
                    if (((Number) mineValue).intValue() == 0) {
                        refValue = ((Number) refValue).intValue() == (Integer) call(ref.server(), "getBoundPort") ? 0 : refValue;
                    }
                }
                case "GLOBAL_RULES" -> {
                    if (refValue == null) {
                        refValue = List.of();
                    }
                }
                default -> {
                }
            }
            diff.compare("config", field, Canon.of(refValue), Canon.of(mineValue));
        }
        for (String name : components.keySet()) {
            if (!matched.contains(name)) {
                diff.add("config", name + ": no upstream field");
            }
        }
    }

    private static Object invoke(RecordComponent c, Object o) {
        try {
            return c.getAccessor().invoke(o);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    // ---- definitions ------------------------------------------------------------------------------

    void definitions(Definitions mine) {
        Object handler = ref.entityHandler();
        Map<String, Object> components = new LinkedHashMap<>();
        for (RecordComponent c : Definitions.class.getRecordComponents()) {
            components.put(c.getName(), invoke(c, mine));
        }
        Set<String> seen = new LinkedHashSet<>();
        for (Field f : handler.getClass().getDeclaredFields()) {
            if (Modifier.isStatic(f.getModifiers()) || HANDLER_NOT_DEFINITIONS.contains(f.getName())) {
                continue;
            }
            String name = f.getName();
            seen.add(name);
            if (!components.containsKey(name)) {
                diff.add("definitions", name + ": no fastrsc component");
                continue;
            }
            Object refValue = Canon.of(get(handler, name));
            Object mineValue = Canon.of(components.get(name));
            String area = "defs." + name;
            switch (name) {
                case "npcs", "npcsPatch" -> refValue = withoutNullField(area, refValue, "drops");
                case "spells" -> mineValue = spellsAsUpstream(mine.spells());
                case "objectTelePoints" -> mineValue = telePointsAsUpstream(mine.objectTelePoints());
                default -> {
                }
            }
            diff.compare(area, name, refValue, mineValue);
        }
        for (String name : components.keySet()) {
            if (!seen.contains(name)) {
                diff.add("definitions", name + ": no upstream field");
            }
        }
    }

    /** {@code NPCDef.drops}: nothing at load sets it, so fastrsc leaves it out; checked null here. */
    @SuppressWarnings("unchecked")
    private Object withoutNullField(String area, Object list, String field) {
        if (!(list instanceof List<?> l)) {
            return list;
        }
        List<Object> out = new ArrayList<>();
        for (Object o : l) {
            Map<String, Object> m = new TreeMap<>((Map<String, Object>) o);
            if (m.get(field) != null) {
                diff.add(area, field + " set: " + m.get(field));
            }
            m.remove(field);
            out.add(m);
        }
        return out;
    }

    /** Required runes as upstream's map, in the iteration order fastrsc keeps. */
    private static Object spellsAsUpstream(List<SpellDef> spells) {
        List<Object> out = new ArrayList<>();
        for (SpellDef s : spells) {
            @SuppressWarnings("unchecked")
            Map<String, Object> m = (Map<String, Object>) Canon.of(s);
            if (s.requiredRunes() != null) {
                Map<Object, Object> runes = new LinkedHashMap<>();
                for (SpellDef.RuneCost c : s.requiredRunes()) {
                    runes.put((long) c.rune(), (long) c.count());
                }
                m.put("requiredRunes", runes);
            }
            out.add(m);
        }
        return out;
    }

    private static Object telePointsAsUpstream(Map<Long, fastrsc.world.defs.TelePoint> points) {
        Map<Object, Object> out = new LinkedHashMap<>();
        for (Map.Entry<Long, fastrsc.world.defs.TelePoint> e : points.entrySet()) {
            Map<String, Object> key = new TreeMap<>();
            key.put("x", (long) (short) (e.getKey() >> 32));
            key.put("y", (long) (short) (long) e.getKey());
            out.put(key, Canon.of(e.getValue()));
        }
        return out;
    }

    /** Checks that the reference's required-rune maps walk in the order fastrsc keeps. */
    void runeOrder(Definitions mine) {
        Object[] spells = (Object[]) get(ref.entityHandler(), "spells");
        for (int i = 0; i < Math.min(spells.length, mine.spells().size()); i++) {
            Map<?, ?> runes = (Map<?, ?>) get(spells[i], "requiredRunes");
            List<Object> refOrder = new ArrayList<>();
            if (runes != null) {
                for (Object k : runes.keySet()) {
                    refOrder.add(((Number) k).longValue());
                }
            }
            List<Object> mineOrder = new ArrayList<>();
            List<SpellDef.RuneCost> costs = mine.spells().get(i).requiredRunes();
            if (costs != null) {
                for (SpellDef.RuneCost c : costs) {
                    mineOrder.add((long) c.rune());
                }
            }
            diff.compare("defs.runeOrder", "spells[" + i + "].requiredRunes order", refOrder, mineOrder);
        }
    }

    // ---- landscape and collision ------------------------------------------------------------------

    void landscape(Landscape mine) throws ReflectiveOperationException {
        Object regionManager = call(ref.world(), "getRegionManager");
        Map<?, ?> columns = (Map<?, ?>) call(regionManager, "getRegions");
        Field traversalMask = null;
        Field diagWallVal = null;
        Field horizontalWallVal = null;
        Field overlay = null;
        Field verticalWallVal = null;
        Field elevation = null;
        Field projectileAllowed = null;
        Field originalProjectileAllowed = null;
        int phantom = 0;
        for (Map.Entry<?, ?> col : columns.entrySet()) {
            for (Map.Entry<?, ?> row : ((Map<?, ?>) col.getValue()).entrySet()) {
                int rx = (Integer) col.getKey();
                int ry = (Integer) row.getKey();
                if (rx < 0 || rx >= WorldArea.REGIONS_X || ry < 0 || ry >= WorldArea.REGIONS_Y) {
                    phantom++;
                }
            }
        }
        if (phantom > 0) {
            diff.add("regions", phantom + " reference regions outside the world");
        }
        for (int rx = 0; rx < WorldArea.REGIONS_X; rx++) {
            Map<?, ?> column = (Map<?, ?>) columns.get(rx);
            for (int ry = 0; ry < WorldArea.REGIONS_Y; ry++) {
                int r = rx * WorldArea.REGIONS_Y + ry;
                Object region = column == null ? null : column.get(ry);
                diff.compared("regions", 1);
                if ((region != null) != mine.exists(r)) {
                    diff.add("regions", "region " + rx + "," + ry + ": exists in the reference " + (region != null)
                            + ", in fastrsc " + mine.exists(r));
                    continue;
                }
                if (region == null) {
                    continue;
                }
                Object[][] tiles = (Object[][]) get(region, "tiles");
                Object shared = get(region, "tile");
                if ((tiles == null) != mine.shared(r)) {
                    diff.add("regions", "region " + rx + "," + ry + ": shared in the reference " + (tiles == null)
                            + ", in fastrsc " + mine.shared(r));
                    continue;
                }
                for (int lx = 0; lx < WorldArea.REGION_SIZE; lx++) {
                    for (int ly = 0; ly < WorldArea.REGION_SIZE; ly++) {
                        Object t = tiles == null ? shared : tiles[lx][ly];
                        if (traversalMask == null) {
                            Class<?> c = t.getClass();
                            traversalMask = c.getField("traversalMask");
                            diagWallVal = c.getField("diagWallVal");
                            horizontalWallVal = c.getField("horizontalWallVal");
                            overlay = c.getField("overlay");
                            verticalWallVal = c.getField("verticalWallVal");
                            elevation = c.getField("elevation");
                            projectileAllowed = c.getField("projectileAllowed");
                            originalProjectileAllowed = c.getField("originalProjectileAllowed");
                        }
                        int x = rx * WorldArea.REGION_SIZE + lx;
                        int y = ry * WorldArea.REGION_SIZE + ly;
                        String at = x + "," + y + " (plane " + y / WorldArea.PLANE_HEIGHT + ")";
                        tile("collision", at + " traversalMask", traversalMask.getByte(t) & 0xFF, mine.traversalMask(x, y));
                        tile("collision", at + " projectileAllowed", projectileAllowed.getBoolean(t), mine.projectileAllowed(x, y));
                        tile("terrain", at + " originalProjectileAllowed", originalProjectileAllowed.getBoolean(t),
                                mine.originalProjectileAllowed(x, y));
                        tile("terrain", at + " overlay", overlay.getByte(t), mine.overlay(x, y));
                        tile("terrain", at + " elevation", elevation.getByte(t), mine.elevation(x, y));
                        tile("terrain", at + " horizontalWallVal", horizontalWallVal.getByte(t), mine.horizontalWall(x, y));
                        tile("terrain", at + " verticalWallVal", verticalWallVal.getByte(t), mine.verticalWall(x, y));
                        tile("terrain", at + " diagWallVal", diagWallVal.getShort(t), mine.diagonalWall(x, y));
                    }
                }
            }
        }
    }

    private void tile(String area, String what, Object ref, Object mine) {
        diff.compared(area, 1);
        if (!ref.equals(mine)) {
            diff.add(area, what + ": reference " + ref + ", fastrsc " + mine);
        }
    }

    // ---- spawns -----------------------------------------------------------------------------------

    void spawns(Spawns mine) {
        Object world = ref.world();
        Object populator = call(call(world, "getWorldLoader"), "getWorldPopulator");

        List<SceneryLoc> refObjectLocs = new ArrayList<>();
        for (Object loc : (List<?>) get(populator, "gameobjlocs")) {
            refObjectLocs.add(sceneryLoc(loc, "spawns.sceneryLocs"));
        }
        diff.compare("spawns.sceneryLocs", "sceneryLocs", Canon.of(refObjectLocs), Canon.of(mine.sceneryLocs()));

        List<NpcLoc> refNpcLocs = new ArrayList<>();
        for (Object loc : (List<?>) get(populator, "npclocs")) {
            refNpcLocs.add(npcLoc(loc));
        }
        diff.compare("spawns.npcLocs", "npcLocs", Canon.of(refNpcLocs), Canon.of(mine.npcLocs()));

        List<ItemLoc> refItemLocs = new ArrayList<>();
        for (Object loc : (List<?>) get(populator, "itemlocs")) {
            refItemLocs.add(itemLoc(loc));
        }
        diff.compare("spawns.itemLocs", "itemLocs", Canon.of(refItemLocs), Canon.of(mine.itemLocs()));

        // NPCs by index: those WorldPopulator registered hold one of its NPCLoc objects.
        Map<Object, Boolean> populated = new IdentityHashMap<>();
        for (Object loc : (List<?>) get(populator, "npclocs")) {
            populated.put(loc, true);
        }
        Object npcs = call(world, "getNpcs");
        Object[] entities = (Object[]) get(npcs, "entities");
        List<NpcLoc> refNpcs = new ArrayList<>();
        List<String> otherNpcs = new ArrayList<>();
        for (int i = 0; i < entities.length; i++) {
            Object n = entities[i];
            if (n == null) {
                continue;
            }
            Object loc = call(n, "getLoc");
            if (populated.containsKey(loc)) {
                if (refNpcs.size() != i) {
                    diff.add("spawns.npcs", "populated NPC at index " + i + " after " + refNpcs.size() + " others");
                }
                refNpcs.add(npcLoc(loc));
            } else {
                otherNpcs.add(i + ":" + npcLoc(loc));
            }
        }
        diff.compare("spawns.npcs", "npcs", Canon.of(refNpcs), Canon.of(mine.npcs()));
        if (!otherNpcs.isEmpty()) {
            System.out.println("  NPCs registered after population (plugins): " + otherNpcs.size() + " "
                    + otherNpcs.subList(0, Math.min(10, otherNpcs.size())));
        }

        regions(mine, otherNpcs.size());

        Map<?, ?> sceneryLocs = (Map<?, ?>) get(world, "sceneryLocs");
        Map<Object, Object> refIds = new LinkedHashMap<>();
        for (Map.Entry<?, ?> e : sceneryLocs.entrySet()) {
            refIds.put(packed(e.getKey()), ((Number) e.getValue()).longValue());
        }
        Map<Object, Object> mineIds = new LinkedHashMap<>();
        for (int i = 0; i < mine.sceneryIds().size(); i++) {
            mineIds.put((long) mine.sceneryIds().tile(i), (long) mine.sceneryIds().id(i));
        }
        for (Map.Entry<Object, Object> e : refIds.entrySet()) {
            int tile = (int) (long) (Long) e.getKey();
            diff.compared("spawns.sceneryIds", 1);
            if (mine.sceneryIds().get(tile) != (long) (Long) e.getValue()) {
                diff.add("spawns.sceneryIds", "lookup of " + tile + ": reference " + e.getValue() + ", fastrsc " + mine.sceneryIds().get(tile));
            }
        }
        diff.compared("spawns.sceneryIds", 1);
        if (!refIds.equals(mineIds)) {
            diff.compare("spawns.sceneryIds", "sceneryIds", new TreeMap<>(refIds), new TreeMap<>(mineIds));
        }
    }

    /** Per region, the objects, ground items and NPCs in the order the reference's region holds them. */
    private void regions(Spawns mine, int otherNpcs) {
        Map<Integer, List<SceneryLoc>> mineObjects = new TreeMap<>();
        for (SceneryLoc o : mine.scenery()) {
            mineObjects.computeIfAbsent(WorldArea.region(o.x(), o.y()), k -> new ArrayList<>()).add(o);
        }
        Map<Integer, List<ItemLoc>> mineItems = new TreeMap<>();
        for (ItemLoc i : mine.groundItems()) {
            mineItems.computeIfAbsent(WorldArea.region(i.x(), i.y()), k -> new ArrayList<>()).add(i);
        }
        Map<Integer, List<Long>> mineNpcs = new TreeMap<>();
        for (int i = 0; i < mine.npcs().size(); i++) {
            NpcLoc n = mine.npcs().get(i);
            mineNpcs.computeIfAbsent(WorldArea.region(n.startX(), n.startY()), k -> new ArrayList<>()).add((long) i);
        }
        Map<Integer, List<SceneryLoc>> refObjects = new TreeMap<>();
        Map<Integer, List<ItemLoc>> refItems = new TreeMap<>();
        Map<Integer, List<Long>> refNpcs = new TreeMap<>();
        Map<?, ?> columns = (Map<?, ?>) call(call(ref.world(), "getRegionManager"), "getRegions");
        for (Map.Entry<?, ?> col : columns.entrySet()) {
            for (Map.Entry<?, ?> row : ((Map<?, ?>) col.getValue()).entrySet()) {
                int r = (Integer) col.getKey() * WorldArea.REGIONS_Y + (Integer) row.getKey();
                Object region = row.getValue();
                for (Object o : (Collection<?>) call(region, "getGameObjects")) {
                    refObjects.computeIfAbsent(r, k -> new ArrayList<>()).add(gameObject(o));
                }
                for (Object i : (Collection<?>) call(region, "getGroundItems")) {
                    refItems.computeIfAbsent(r, k -> new ArrayList<>()).add(groundItem(i));
                }
                for (Object n : (Collection<?>) call(region, "getNpcs")) {
                    refNpcs.computeIfAbsent(r, k -> new ArrayList<>()).add(((Number) call(n, "getIndex")).longValue());
                }
            }
        }
        compareByRegion("spawns.scenery", refObjects, mineObjects);
        compareByRegion("spawns.groundItems", refItems, mineItems);
        if (otherNpcs == 0) {
            compareByRegion("spawns.regionNpcs", refNpcs, mineNpcs);
        }
    }

    private <T> void compareByRegion(String area, Map<Integer, List<T>> ref, Map<Integer, List<T>> mine) {
        Set<Integer> regions = new java.util.TreeSet<>(ref.keySet());
        regions.addAll(mine.keySet());
        for (int r : regions) {
            diff.compare(area, "region " + WorldArea.regionX(r) + "," + WorldArea.regionY(r),
                    Canon.of(ref.getOrDefault(r, List.of())), Canon.of(mine.getOrDefault(r, List.of())));
        }
    }

    private static long packed(Object point) {
        return WorldArea.pack(((Number) get(point, "x")).intValue(), ((Number) get(point, "y")).intValue());
    }

    private SceneryLoc sceneryLoc(Object loc, String area) {
        Object point = get(loc, "location");
        int id = (Integer) get(loc, "id");
        if ((Integer) get(loc, "perm_id") != 0 && (Integer) get(loc, "perm_id") != id || get(loc, "owner") != null) {
            diff.add(area, "location with perm_id " + get(loc, "perm_id") + " owner " + get(loc, "owner"));
        }
        return new SceneryLoc(id, ((Number) get(point, "x")).intValue(), ((Number) get(point, "y")).intValue(),
                (Integer) get(loc, "direction"), (Integer) get(loc, "type"));
    }

    private SceneryLoc gameObject(Object o) {
        Object point = call(o, "getLocation");
        return new SceneryLoc((Integer) call(o, "getID"), ((Number) get(point, "x")).intValue(),
                ((Number) get(point, "y")).intValue(), (Integer) call(o, "getDirection"), (Integer) call(o, "getType"));
    }

    private static NpcLoc npcLoc(Object loc) {
        return new NpcLoc((Integer) get(loc, "id"), (Integer) get(loc, "startX"), (Integer) get(loc, "startY"),
                (Integer) get(loc, "minX"), (Integer) get(loc, "maxX"), (Integer) get(loc, "minY"), (Integer) get(loc, "maxY"));
    }

    private ItemLoc itemLoc(Object loc) {
        if ((Integer) get(loc, "noted") != 0) {
            diff.add("spawns.itemLocs", "noted item location " + loc);
        }
        return new ItemLoc((Integer) get(loc, "id"), (Integer) get(loc, "x"), (Integer) get(loc, "y"),
                (Integer) get(loc, "amount"), (Integer) get(loc, "respawnTime"));
    }

    private static ItemLoc groundItem(Object i) {
        Object point = call(i, "getLocation");
        Object loc = call(i, "getLoc");
        int respawn = loc == null ? -1 : (Integer) get(loc, "respawnTime");
        return new ItemLoc((Integer) call(i, "getID"), ((Number) get(point, "x")).intValue(),
                ((Number) get(point, "y")).intValue(), (Integer) call(i, "getAmount"), respawn);
    }

    /** The image compared in full. */
    void all(ConfSettings settings, ServerConfig config, WorldImage image, List<String> upstreamFields)
            throws ReflectiveOperationException {
        settings(settings);
        config(config, upstreamFields);
        definitions(image.definitions());
        runeOrder(image.definitions());
        landscape(image.landscape());
        spawns(image.spawns());
    }
}
