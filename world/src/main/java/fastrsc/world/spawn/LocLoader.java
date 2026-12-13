package fastrsc.world.spawn;

import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The location files {@code WorldPopulator} reads, in its order and with its edits
 * ({@code database/WorldPopulator.java:45-417}). A file that fails part-way keeps what it read before
 * the failure, as upstream catches and logs around each file; the failures are collected instead.
 */
public final class LocLoader {

    private static final int BUNNY = 814;
    private static final int DEATH = 817;
    private static final int DUKE_OF_LUMBRIDGE = 198;
    private static final int MUM = 812;
    private static final int TRAMP = 28;
    private static final int SHILOP = 715;
    private static final int PRAETERITUM = 830;
    private static final int PRAESENS = 831;
    private static final int FUTURUM = 832;
    private static final int ASH = 835;

    /** The locations read, and what upstream would have logged reading them. */
    public record Locs(List<SceneryLoc> scenery, List<NpcLoc> npcs, List<ItemLoc> items, List<String> problems) {}

    private final Path configDir;
    private final ServerConfig config;
    private final List<SceneryLoc> objects = new ArrayList<>();
    private final List<NpcLoc> npcs = new ArrayList<>();
    private final List<ItemLoc> items = new ArrayList<>();
    private final List<String> problems = new ArrayList<>();

    private LocLoader(Path configDir, ServerConfig config) {
        this.configDir = configDir;
        this.config = config;
    }

    /** The locations under {@code configDir} (upstream's {@code conf/server}) for {@code config}. */
    public static Locs load(Path configDir, ServerConfig config) {
        LocLoader l = new LocLoader(configDir, config);
        l.load();
        return new Locs(List.copyOf(l.objects), List.copyOf(l.npcs), List.copyOf(l.items), List.copyOf(l.problems));
    }

    private void load() {
        String suffix = switch (config.game().basedMapData()) {
            case 14 -> "14";
            case 27 -> "27";
            default -> "";
        };
        objects("BoundaryLocs" + suffix + ".json", 1);
        objects("SceneryLocs" + suffix + ".json", 0);
        customBoundaries();
        customScenery();
        npcs("NpcLocs" + suffix + ".json");
        customNpcs();
        items("GroundItems" + suffix + ".json");
        customItems();
    }

    private int locationData() {
        return config.game().locationData();
    }

    private void customBoundaries() {
        if (locationData() == 2 && (config.custom().wantCustomQuests() || config.events().deathIsland())) {
            objects("BoundaryLocsCustomQuest.json", 1);
        }
    }

    private void customScenery() {
        if (locationData() == 4 && config.custom().wantOpenpkPoints()) {
            objects("SceneryLocsOpenPk.json", 0);
        }
        if ((locationData() == 1 || locationData() == 2) && config.game().wantFixedBrokenMechanics()) {
            objects("SceneryLocsDiscontinued.json", 0);
        }
        if (locationData() == 2) {
            if (config.game().wantDecoratedModRoom()) {
                objects("SceneryLocsModRoom.json", 0);
            }
            if (config.custom().wantRunecraft()) {
                objects("SceneryLocsRunecraft.json", 0);
            }
            if (config.custom().wantHarvesting()) {
                objects("SceneryLocsHarvesting.json", 0);
            }
            if (config.custom().wantCustomQuests()) {
                objects("SceneryLocsCustomQuest.json", 0);
                objects("SceneryLocsExpansion.json", 0);
            }
            if (config.events().miceToMeetYouEvent()) {
                objects("SceneryLocsMiceToMeetYou.json", 0);
            }
            if (config.custom().wantWoodcuttingGuild()) {
                objects("SceneryLocsWoodcuttingGuild.json", 0);
            }
            objects("SceneryLocsOther.json", 0);
        }
    }

    private void customNpcs() {
        if ((locationData() == 1 || locationData() == 2) && config.game().wantFixedBrokenMechanics()) {
            npcs("NpcLocsDiscontinued.json");
        }
        if (locationData() == 4) {
            if (config.custom().wantPkBots()) {
                npcs("NpcLocsPkBots.json");
            }
            if (config.custom().wantOpenpkPoints()) {
                npcs("NpcLocsOpenPk.json");
            }
        }
        if (locationData() == 2) {
            if (config.game().wantDecoratedModRoom()) {
                npcs("NpcLocsModRoom.json");
            }
            if (config.custom().spawnAuctionNpcs()) {
                npcs("NpcLocsAuction.json");
            }
            if (config.custom().spawnIronManNpcs()) {
                npcs("NpcLocsIronman.json");
            }
            if (config.custom().wantRunecraft()) {
                npcs("NpcLocsRunecraft.json");
            }
            if (config.custom().wantHarvesting()) {
                npcs("NpcLocsHarvesting.json");
            }
            if (config.custom().wantCustomQuests()) {
                npcs("NpcLocsCustomQuest.json");
                // Every bunny read so far, authentic ones too, moves upstairs in Ester's house
                // (WorldPopulator.java:270-281).
                if (!config.events().estersBunniesEvent()) {
                    npcs.replaceAll(n -> n.id() == BUNNY ? new NpcLoc(n.id(), 317, 1607, 314, 319, 1603, 1608) : n);
                }
                if (!config.events().miceToMeetYouEvent()) {
                    npcs.removeIf(n -> n.id() == DEATH && n.startX() < 600);
                }
                if (!config.events().aLumbridgeCarol()) {
                    npcs.removeIf(n -> n.startX() == 320
                            && (n.id() == DUKE_OF_LUMBRIDGE || n.id() == MUM || n.id() == TRAMP || n.id() == SHILOP));
                    npcs.removeIf(n -> n.id() == PRAETERITUM);
                    npcs.removeIf(n -> n.id() == PRAESENS);
                    npcs.removeIf(n -> n.id() == FUTURUM);
                }
                if (!config.events().armyOfObscurity()) {
                    npcs.removeIf(n -> n.id() == ASH);
                }
            }
            npcs("NpcLocsOther.json");
        }
    }

    private void customItems() {
        if (locationData() == 2) {
            if (config.custom().wantHarvesting()) {
                items("GroundItemsHarvesting.json");
            }
            if (config.custom().wantCustomQuests()) {
                items("GroundItemsCustomQuest.json");
            }
        }
        if (config.events().miceToMeetYouEvent()) {
            items("GroundItemsMiceToMeetYou.json");
        }
    }

    /** The array under the object's first key, in {@code JSONObject}'s own (hash) key order. */
    private JSONArray array(String name) throws Exception {
        // Upstream decodes in the platform charset (WorldPopulator.java:332).
        JSONObject object = fastrsc.world.defs.JsonText.object(new String(Files.readAllBytes(configDir.resolve("defs/locs").resolve(name))));
        return object.getJSONArray(JSONObject.getNames(object)[0]);
    }

    private void objects(String name, int type) {
        try {
            JSONArray locs = array(name);
            for (int i = 0; i < locs.length(); i++) {
                JSONObject loc = locs.getJSONObject(i);
                int id = loc.getInt("id");
                JSONObject pos = loc.getJSONObject("pos");
                int x = pos.getInt("X");
                int y = pos.getInt("Y");
                objects.add(new SceneryLoc(id, x, y, loc.getInt("direction"), type));
            }
        } catch (Exception e) {
            problems.add(name + ": " + e);
        }
    }

    /** No two NPCs are kept off one start tile: upstream's check does nothing ({@code WorldPopulator.java:349-355}). */
    private void npcs(String name) {
        try {
            JSONArray locs = array(name);
            for (int i = 0; i < locs.length(); i++) {
                JSONObject loc = locs.getJSONObject(i);
                int id = loc.getInt("id");
                JSONObject start = loc.getJSONObject("start");
                int startX = start.getInt("X");
                int startY = start.getInt("Y");
                JSONObject min = loc.getJSONObject("min");
                int minX = min.getInt("X");
                int minY = min.getInt("Y");
                JSONObject max = loc.getJSONObject("max");
                int maxX = max.getInt("X");
                int maxY = max.getInt("Y");
                npcs.add(new NpcLoc(id, startX, startY, minX, maxX, minY, maxY));
            }
        } catch (Exception e) {
            problems.add(name + ": " + e);
        }
    }

    private void items(String name) {
        try {
            JSONArray locs = array(name);
            for (int i = 0; i < locs.length(); i++) {
                JSONObject loc = locs.getJSONObject(i);
                int id = loc.getInt("id");
                JSONObject pos = loc.getJSONObject("pos");
                int x = pos.getInt("X");
                int y = pos.getInt("Y");
                ItemLoc item = new ItemLoc(id, x, y, loc.getInt("amount"), loc.getInt("respawn"));
                items.removeIf(it -> it.x() == item.x() && it.y() == item.y());
                items.add(item);
            }
        } catch (Exception e) {
            problems.add(name + ": " + e);
        }
    }
}
