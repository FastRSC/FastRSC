package openrsc.livemap.assets;

import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import openrsc.bot.api.Nullable;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.mapbake.BakedTree;
import openrsc.mapbake.MapBakeMain;
import openrsc.mapbake.WorldBake;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Component;

/**
 * The world's map, baked by the map's bake tool ({@link MapBakeMain}) into {@link WorldAssets#bakes} and served from
 * there ({@link BakedAssetsController}). A bake of the world's data already there is opened at once; otherwise the
 * tool bakes it in a JVM of its own, on this one's classpath, the bake there before it served meanwhile when there is
 * one, and the new bake once it is done. Thread-safe.
 */
@Component
public class BakedWorld {

    private static final Logger LOG = LoggerFactory.getLogger(BakedWorld.class);

    /** The bake JVM's heap: the 3D world's bake peaks just under it. */
    static final String BAKE_HEAP = "-Xmx1g";

    private final WorldAssets assets;
    private final WorldBake.Inputs inputs;
    private volatile @Nullable BakedTree tree;
    private volatile @Nullable BakedTree previous;
    private volatile @Nullable String failure;
    /** The bake running, and whether the map stopped: a bake starts only before the stop, which waits for it to end. */
    private final Object bakeLock = new Object();

    private @Nullable Process bake;
    private boolean stopped;

    public BakedWorld(WorldAssets assets, ServerData data) {
        this.assets = assets;
        this.inputs = assets.inputs(data.world());
    }

    @PostConstruct
    void openOrBake() {
        boolean force = false;
        try {
            if (WorldBake.isCurrent(assets.bakes(), inputs)) {
                tree = BakedTree.open(assets.bakes());
                LOG.info("world map: bake {} of {}", tree.hash(), assets.bakes());
                return;
            }
        } catch (IOException | BakedTree.Unusable e) {
            LOG.info("world map: rebaking {}: {}", assets.bakes(), e.getMessage());
            force = true;
        }
        if (!force) {
            try {
                tree = BakedTree.open(assets.bakes());
                LOG.info("world map: serving bake {} of {} while it bakes again", tree.hash(), assets.bakes());
            } catch (BakedTree.Unusable e) {
                LOG.info("world map: no bake to serve while it bakes: {}", e.getMessage());
            }
        }
        boolean rebake = force;
        Thread t = new Thread(() -> bakeAndOpen(rebake), "world map bake");
        t.setDaemon(true);
        t.start();
    }

    /**
     * Stops the bake running, and returns once its JVM has exited, so nothing writes into the bake's folder after the map
     * has stopped.
     */
    @PreDestroy
    void stop() {
        Process p;
        synchronized (bakeLock) {
            stopped = true;
            p = bake;
        }
        if (p == null) {
            return;
        }
        p.destroy();
        try {
            if (!p.waitFor(30, TimeUnit.SECONDS)) {
                p.destroyForcibly();
                p.waitFor();
            }
        } catch (InterruptedException e) {
            p.destroyForcibly();
            Thread.currentThread().interrupt();
        }
    }

    /** The bake JVM running now; null when none is. */
    @Nullable
    Process bakeProcess() {
        synchronized (bakeLock) {
            return bake;
        }
    }

    private void bakeAndOpen(boolean force) {
        try {
            List<String> command = command(force);
            Process p;
            synchronized (bakeLock) {
                if (stopped) {
                    return;
                }
                LOG.info("world map: baking into {}", assets.bakes());
                p = new ProcessBuilder(command).redirectErrorStream(true).start();
                bake = p;
            }
            try (BufferedReader out =
                    new BufferedReader(new InputStreamReader(p.getInputStream(), StandardCharsets.UTF_8))) {
                for (String line; (line = out.readLine()) != null; ) {
                    LOG.info("world map bake: {}", line);
                }
            }
            int exit = p.waitFor();
            synchronized (bakeLock) {
                if (stopped) {
                    return;
                }
            }
            if (exit != 0) {
                throw new IOException("the bake exited " + exit);
            }
            BakedTree baked = BakedTree.open(assets.bakes());
            previous = tree;
            tree = baked;
            failure = null;
            LOG.info("world map: baked {} into {}", baked.hash(), assets.bakes());
        } catch (IOException | BakedTree.Unusable e) {
            failure = e.getMessage();
            LOG.error(
                    "world map: the bake failed: {}; the map {}",
                    e.getMessage(),
                    tree != null ? "stays on the bake before it" : "is unavailable");
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } finally {
            synchronized (bakeLock) {
                bake = null;
            }
        }
    }

    /**
     * The bake tool's command line, run on this JVM's own java and classpath, baking even a bake of the same inputs
     * when {@code force}.
     */
    List<String> command(boolean force) {
        Path java = Path.of(System.getProperty("java.home"), "bin", "java");
        List<String> c = new ArrayList<>(List.of(
                java.toString(),
                BAKE_HEAP,
                // The 3D world's renderer asks for a full collection per region it loads.
                "-XX:+DisableExplicitGC",
                "-D" + LandscapeSource.LANDSCAPE_PROPERTY + "="
                        + System.getProperty(LandscapeSource.LANDSCAPE_PROPERTY, ""),
                "-cp",
                System.getProperty("java.class.path"),
                MapBakeMain.class.getName(),
                "--out",
                assets.bakes().toString(),
                "--server-conf",
                inputs.conf().root().toAbsolutePath().toString(),
                "--key",
                inputs.key(),
                "--client-cache",
                inputs.clientCache() != null
                        ? inputs.clientCache().toAbsolutePath().toString()
                        : "none"));
        if (inputs.realmConf() != null) {
            c.addAll(List.of("--conf", inputs.realmConf().toAbsolutePath().toString()));
        }
        if (force) {
            c.add("--force");
        }
        if (inputs.landscapeFile() != null) {
            c.addAll(List.of(
                    "--landscape", inputs.landscapeFile().toAbsolutePath().toString()));
        }
        return c;
    }

    /** The bake being served; null while the first bakes, or when it failed. */
    public @Nullable BakedTree tree() {
        return tree;
    }

    /** Why the last bake failed; null while it bakes, or once one is served. */
    public @Nullable String failure() {
        return failure;
    }

    /**
     * The bake served under the root {@code hash}: the one served now, or the one it replaced, which a page opened
     * before may still ask for; null for any other.
     */
    public @Nullable BakedTree tree(String hash) {
        BakedTree now = tree;
        if (now != null && now.hash().equals(hash)) {
            return now;
        }
        BakedTree before = previous;
        return before != null && before.hash().equals(hash) ? before : null;
    }

    /** The root the bake is served under, {@code /c/<key>/<hash>}; null while there is none. */
    public @Nullable String root() {
        BakedTree t = tree;
        return t == null ? null : "/c/" + inputs.key() + "/" + t.hash();
    }

    public String key() {
        return inputs.key();
    }
}
