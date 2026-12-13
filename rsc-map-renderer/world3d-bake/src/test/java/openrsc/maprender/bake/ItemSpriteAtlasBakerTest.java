package openrsc.maprender.bake;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.file.Path;
import java.util.Set;
import java.util.TreeSet;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.ServerRules;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.defs.ItemDefs;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;
import tools.jackson.databind.JsonNode;

/**
 * {@link ItemSpriteAtlasBaker}: every item a world's server defines, up to its {@code restrict_item_id}, has a frame in
 * the atlas baked from the client's cache.
 */
class ItemSpriteAtlasBakerTest {

    @TempDir
    static Path dir;

    private static final Set<Integer> FRAMED = new TreeSet<>();

    @BeforeAll
    static void bake() throws Exception {
        ItemSpriteAtlasBaker.export(WorldRenderer.defs(ServerConf.clientCache().toString()), dir.toFile(), line -> {});
        for (JsonNode f : BakeJson.MAPPER
                .readTree(dir.resolve("item-atlas.json").toFile())
                .get("frames")) {
            FRAMED.add(f.get("id").asInt());
        }
    }

    @ParameterizedTest
    @ValueSource(strings = {"uranium", "rsccoleslaw"})
    void everyItemOfTheWorldHasASprite(String world) throws Exception {
        ServerConf conf = ServerConf.resolve();
        int max = WorldProfile.fromConf(conf, world).rules().maxItemId();
        ItemDefs items =
                ItemDefs.load(conf.defs().resolve("ItemDefs.json"), conf.defs().resolve("ItemDefsCustom.json"));
        Set<String> missing = new TreeSet<>();
        for (int id = 0; id < items.size() && (max == ServerRules.UNRESTRICTED || id <= max); id++) {
            if (items.get(id) != null && !FRAMED.contains(id)) {
                missing.add(id + " " + items.get(id).name());
            }
        }
        assertEquals(Set.of(), missing, world + "'s items without a sprite");
    }
}
