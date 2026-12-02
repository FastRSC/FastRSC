package fastrsc.world.reference;

import fastrsc.world.ImageKey;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.map.WorldArea;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * The heap each world config's image takes, built from upstream's checkout, and which configs share
 * an image. Reports only; the differential tests check the contents. The heap figure is a difference
 * of used heap across full GCs, so only roughly the image; a class histogram of a JVM holding one
 * image is the exact measure.
 */
@Tag("differential")
class ImageFootprintTest {

    private static long used() {
        Runtime rt = Runtime.getRuntime();
        long last = Long.MAX_VALUE;
        for (int i = 0; i < 4; i++) {
            System.gc();
            last = Math.min(last, rt.totalMemory() - rt.freeMemory());
        }
        return last;
    }

    @Test
    void footprint() throws Exception {
        Path server = Path.of(System.getProperty("world.upstreamServer"));
        Assumptions.assumeTrue(Files.isDirectory(server.resolve("conf/server")), "no upstream server directory");
        Map<ImageKey, List<String>> realms = new LinkedHashMap<>();
        List<WorldImage> kept = new ArrayList<>();
        for (String conf : ReferenceWorld.CONFS) {
            ConfSettings.Loaded loaded = ConfSettings.forServer(server, conf);
            ServerConfig config = ConfigParser.parse(loaded.settings(), server, loaded.configFile());
            WorldImage.build(server, config);
            long before = used();
            WorldImage image = WorldImage.build(server, config);
            long after = used();
            kept.add(image);
            int shared = 0;
            int made = 0;
            for (int r = 0; r < WorldArea.REGIONS; r++) {
                made += image.landscape().exists(r) ? 1 : 0;
                shared += image.landscape().shared(r) ? 1 : 0;
            }
            System.out.printf("%-18s image about %5.1f MB (heap after GC); tiles %4.1f MB (%d regions, %d shared, %d cells); "
                            + "%d items, %d NPCs, %d objects, %d NPC spawns, %d ground items%n",
                    conf, (after - before) / 1e6, image.landscape().bytes() / 1e6, made, shared, image.landscape().cells(),
                    image.definitions().items().size(), image.definitions().npcs().size(), image.spawns().scenery().size(),
                    image.spawns().npcs().size(), image.spawns().groundItems().size());
            realms.computeIfAbsent(image.key(), k -> new ArrayList<>()).add(conf);
        }
        System.out.println("configs sharing an image: " + realms.values());
        System.out.println(kept.size() + " images held");
    }
}
