package openrsc.maprender.bake;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.geometry.HiddenArea;
import openrsc.gamedata.landscape.LandscapeSource;
import org.junit.jupiter.api.Test;

/**
 * Bakes the authentic world's occluder field alone into {@code target/reports/occluders}, to try against a bake that
 * lacks it: {@code -Dtest=OccluderFieldProbe}.
 */
class OccluderFieldProbe {

    @Test
    void bake() throws Exception {
        String cache = ServerConf.clientCache().toString();
        WorldRenderer.configureCache(cache);
        ServerConf conf = ServerConf.resolve();
        WorldProfile world = WorldProfile.authentic();
        List<SceneryLocs.Loc> scenery = new ArrayList<>();
        for (var p : world.sceneryLocs(conf)) {
            scenery.addAll(SceneryLocs.load(p));
        }
        try (LandscapeSource landscape = LandscapeSource.resolve(conf, world)) {
            WorldRenderer r = new WorldRenderer(cache, 512, 512);
            LandscapeSectorProvider provider = new LandscapeSectorProvider(landscape);
            r.setSectorProvider(provider);
            r.loadModels();
            Path texDir = Files.createTempDirectory("occluder-tex");
            int textureCount = r.dumpTextures(texDir.toFile());
            OccluderField field = new OccluderField(HiddenArea.DRAWN);
            field.bake(
                    r,
                    provider,
                    landscape,
                    scenery,
                    OccluderField.readTextures(texDir, textureCount),
                    System.out::println);
            field.write(Path.of("target/reports/occluders"));
        }
    }
}
