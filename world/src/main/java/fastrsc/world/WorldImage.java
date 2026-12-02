package fastrsc.world;

import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.DefinitionLoader;
import fastrsc.world.defs.Definitions;
import fastrsc.world.drops.NpcDrops;
import fastrsc.world.map.Landscape;
import fastrsc.world.map.WorldMap;
import fastrsc.world.quests.QuestList;
import fastrsc.world.spawn.LocLoader;
import fastrsc.world.spawn.Spawns;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * Everything a world loads before any player connects, built once and shared, read only, by every
 * world whose config has the same {@link ImageKey}: the definitions, the landscape with its base
 * collision, the spawns, the quests and the NPC drop tables. A world's own changes (scenery that comes and goes, the
 * collision that follows) belong in an overlay over it.
 *
 * @param problems what upstream would have logged while loading: data files that failed part-way,
 *     NPC spawns it calls broken
 */
public record WorldImage(
        ImageKey key,
        Definitions definitions,
        Landscape landscape,
        Spawns spawns,
        QuestList quests,
        NpcDrops drops,
        List<String> problems) {

    /**
     * The image a server started from {@code serverDir}, upstream's working directory (it holds
     * {@code conf/server}), boots for {@code config}: {@code EntityHandler.load}, then the landscape and
     * {@code WorldPopulator}, as {@code Server.start} orders them ({@code Server.java:403-422}), and the
     * quests the plugins register. The quest list depends on {@code want_custom_quests} alone, and the
     * drop tables on it and {@code want_openpk_points}, all in the key.
     */
    public static WorldImage build(Path serverDir, ServerConfig config) throws IOException {
        Path configDir = serverDir.resolve("conf/server");
        DefinitionLoader.Loaded defs = DefinitionLoader.load(configDir, config);
        LocLoader.Locs locs = LocLoader.load(configDir, config);
        WorldMap.Built map = WorldMap.build(serverDir, config, defs.definitions(), locs);
        List<String> problems = new ArrayList<>(defs.problems());
        problems.addAll(locs.problems());
        problems.addAll(map.brokenNpcs());
        return new WorldImage(ImageKey.of(config), defs.definitions(), map.landscape(), map.spawns(),
                QuestList.registered(config), NpcDrops.forConfig(config), List.copyOf(problems));
    }
}
