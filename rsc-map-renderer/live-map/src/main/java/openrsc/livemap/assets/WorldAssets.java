package openrsc.livemap.assets;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Locale;
import openrsc.bot.api.Nullable;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;
import openrsc.mapbake.WorldBake;

/**
 * What the world's map is baked from ({@link BakedWorld}), and where to.
 *
 * @param clientCache the OpenRSC client's cache folder, which the 3D world is baked from; without one only the 2D map
 *     is baked
 * @param bakeDir where the bake is kept across restarts, in its {@code map-bake/} folder; one per world
 * @param landscapeFile an {@code .orsc} landscape in place of the world's own; null for its own
 */
public record WorldAssets(
        Path clientCache,
        Path bakeDir,
        ServerConf conf,
        @Nullable Path landscapeFile) {

    /** The bake's folder. */
    public Path bakes() {
        return bakeDir.resolve("map-bake");
    }

    /** The bake of {@code world}: its conf beside {@link #conf}'s tree, or the authentic world's. */
    public WorldBake.Inputs inputs(WorldProfile world) {
        Path realmConf =
                world == WorldProfile.authentic() ? null : conf.serverDir().resolve(world.name() + ".conf");
        String key = world.name().toLowerCase(Locale.ROOT).replaceAll("[^a-z0-9-]", "-");
        return new WorldBake.Inputs(
                key,
                conf,
                realmConf,
                Files.isRegularFile(clientCache.resolve("video/library.orsc")) ? clientCache : null,
                landscapeFile);
    }
}
