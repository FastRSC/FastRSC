package openrsc.mapbake;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import openrsc.bot.api.Nullable;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;

/**
 * Bakes a world's map ahead of its host ({@link WorldBake}):
 *
 * <pre>
 * java -jar map-bake.jar --out &lt;bake dir&gt; [--data-root &lt;dir&gt;] [--conf &lt;realm conf&gt;]
 *     [--client-cache &lt;dir&gt;] [--landscape &lt;file.orsc&gt;] [--npc-spawns &lt;file.json&gt;] [--key &lt;key&gt;]
 *     [--force]
 * java -jar map-bake.jar --site &lt;site dir&gt; [the same inputs]
 * </pre>
 *
 * <ul>
 *   <li>{@code --data-root}: the realm's data root, whose {@code conf/server} the world is read from; default the
 *       OpenRSC checkout's, as {@link ServerConf#resolve} finds it
 *   <li>{@code --server-conf}: the {@code conf/server} tree itself, in place of a data root's
 *   <li>{@code --conf}: the realm's conf, absolute or relative to the data root; default the world
 *       {@code -Dopenrsc.world} names, else the authentic world
 *   <li>{@code --client-cache}: the client's {@code Cache} folder; default the checkout's ({@link
 *       ServerConf#clientCache}); {@code none} bakes the 2D map alone
 *   <li>{@code --npc-spawns}: the world's NPC spawns in {@code NpcLocs.json}'s format, in index order, in place of
 *       its {@code NpcLocs}, for a server that spawns its NPCs its own way
 *   <li>{@code --key}: the bake's name in the host's URLs; default the conf's file name without {@code .conf}
 *   <li>{@code --force}: bakes even when the bake directory holds a bake of the same inputs
 *   <li>{@code --site}: a static site's {@code api/} tree instead, with the route planner's data ({@link
 *       WorldBake#bakeSite})
 * </ul>
 *
 * Exits 0 when baked or already current, 2 on arguments it cannot use, 1 when the bake failed.
 */
public final class MapBakeMain {

    private MapBakeMain() {}

    public static void main(String[] args) {
        Path out = null;
        Path site = null;
        Path dataRoot = null;
        Path serverConf = null;
        String conf = null;
        String cache = null;
        Path landscape = null;
        Path npcSpawns = null;
        String key = null;
        boolean force = false;
        List<String> rest = new ArrayList<>(List.of(args));
        try {
            while (!rest.isEmpty()) {
                String a = rest.remove(0);
                switch (a) {
                    case "--out" -> out = Path.of(value(rest, a));
                    case "--site" -> site = Path.of(value(rest, a));
                    case "--data-root" -> dataRoot = Path.of(value(rest, a));
                    case "--server-conf" -> serverConf = Path.of(value(rest, a));
                    case "--conf" -> conf = value(rest, a);
                    case "--client-cache" -> cache = value(rest, a);
                    case "--landscape" -> landscape = Path.of(value(rest, a));
                    case "--npc-spawns" -> npcSpawns = Path.of(value(rest, a));
                    case "--key" -> key = value(rest, a);
                    case "--force" -> force = true;
                    default -> throw new IllegalArgumentException("unknown argument " + a);
                }
            }
            if ((out == null) == (site == null)) {
                throw new IllegalArgumentException("name one of --out or --site");
            }
        } catch (IllegalArgumentException e) {
            System.err.println("map-bake: " + e.getMessage());
            System.err.println(
                    "usage: map-bake --out <bake dir> | --site <site dir> [--data-root <dir>] [--conf <file>]"
                            + " [--client-cache <dir> | none] [--landscape <file.orsc>] [--npc-spawns <file.json>]"
                            + " [--key <key>] [--force]");
            System.exit(2);
            return;
        }
        try {
            if (serverConf != null
                    && dataRoot == null
                    && conf != null
                    && !Path.of(conf).isAbsolute()) {
                throw new IllegalArgumentException("--conf is absolute with --server-conf");
            }
            WorldBake.Inputs in = inputs(
                    serverConf != null ? ServerConf.at(serverConf) : null,
                    dataRoot,
                    conf,
                    cache,
                    landscape,
                    npcSpawns,
                    key);
            if (site != null) {
                WorldBake.bakeSite(in, site, System.out::println);
            } else {
                WorldBake.bake(in, out, force, System.out::println);
            }
        } catch (Exception e) {
            System.err.println("map-bake: the bake failed");
            e.printStackTrace();
            System.exit(1);
            return;
        }
        // The 3D world's renderer leaves threads of its own behind.
        System.exit(0);
    }

    static WorldBake.Inputs inputs(
            @Nullable ServerConf serverConf,
            @Nullable Path dataRoot,
            @Nullable String conf,
            @Nullable String cache,
            @Nullable Path landscape,
            @Nullable Path npcSpawns,
            @Nullable String key)
            throws Exception {
        ServerConf server = serverConf != null
                ? serverConf
                : dataRoot != null ? ServerConf.at(dataRoot.resolve("conf/server")) : ServerConf.resolve();
        Path realmConf;
        if (conf != null) {
            Path c = Path.of(conf);
            realmConf = c.isAbsolute() || dataRoot == null ? c : dataRoot.resolve(c);
        } else {
            WorldProfile world = WorldProfile.resolve(server);
            realmConf = world == WorldProfile.authentic()
                    ? null
                    : server.serverDir().resolve(world.name() + ".conf");
        }
        if (realmConf != null && !Files.isRegularFile(realmConf)) {
            throw new IllegalArgumentException("no realm conf " + realmConf);
        }
        if (npcSpawns != null && !Files.isRegularFile(npcSpawns)) {
            throw new IllegalArgumentException("no NPC spawns file " + npcSpawns);
        }
        Path clientCache = "none".equals(cache) ? null : cache != null ? Path.of(cache) : ServerConf.clientCache();
        String name = key != null
                ? key
                : realmConf != null
                        ? realmConf.getFileName().toString().replaceFirst("\\.conf$", "")
                        : WorldProfile.authentic().name();
        return new WorldBake.Inputs(
                name.toLowerCase(Locale.ROOT).replaceAll("[^a-z0-9-]", "-"),
                server,
                realmConf,
                clientCache,
                landscape,
                npcSpawns);
    }

    private static String value(List<String> rest, String option) {
        if (rest.isEmpty()) {
            throw new IllegalArgumentException(option + " takes a value");
        }
        return rest.remove(0);
    }
}
