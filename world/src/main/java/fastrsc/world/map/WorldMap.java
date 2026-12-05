package fastrsc.world.map;

import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.Definitions;
import fastrsc.world.spawn.LocLoader;
import fastrsc.world.spawn.Spawns;
import java.io.IOException;
import java.nio.file.Path;
import java.util.List;

/** A world's map as upstream boots it: the landscape loaded, then populated. */
public final class WorldMap {

    private WorldMap() {}

    /**
     * The tiles and spawns of a booted world.
     *
     * @param brokenNpcs the spawns upstream logs as broken: outside their roaming box, or on a tile whose
     *     overlay has bit 64 ({@code World.java:660-665}). They still spawn.
     */
    public record Built(Landscape landscape, Spawns spawns, List<String> brokenNpcs) {}

    /**
     * {@code RegionManager.load} then {@code WorldPopulator.populateWorld}, from the data under
     * {@code serverDir} (upstream's working directory).
     */
    public static Built build(Path serverDir, ServerConfig config, Definitions defs, LocLoader.Locs locs) throws IOException {
        TileStore tiles = new TileStore();
        LandscapeLoader.load(serverDir, config, defs, tiles);
        Population.Result populated = Population.populate(config, defs, tiles, locs);
        return new Built(Landscape.freeze(tiles), populated.spawns(), populated.brokenNpcs());
    }

    /**
     * {@code WorldLoader.loadWorld} alone (WorldLoader.java:452-555): the landscape from the map files, each tile's
     * traversal mask from them (:378) and the regions whose tiles are all equal collapsed, with no scenery or boundary.
     */
    public static Landscape landscape(Path serverDir, ServerConfig config, Definitions defs) throws IOException {
        TileStore tiles = new TileStore();
        LandscapeLoader.load(serverDir, config, defs, tiles);
        return Landscape.freeze(tiles);
    }
}
