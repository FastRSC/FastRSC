package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GameWorld;
import fastrsc.server.rng.Streams;
import fastrsc.testing.TestInputs;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SpawnChanges;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class NpcSpawnsToolTest {

    @Test
    void the_file_is_npc_locs_format_in_index_order() {
        assertEquals("{\"npclocs\":[{\"id\":3,\"start\":{\"X\":10,\"Y\":20},\"min\":{\"X\":8,\"Y\":18},\"max\":{\"X\":12,\"Y\":22}},"
                        + "{\"id\":-1,\"start\":{\"X\":1,\"Y\":2},\"min\":{\"X\":1,\"Y\":2},\"max\":{\"X\":1,\"Y\":2}}]}",
                NpcSpawnsTool.json(List.of(new NpcLoc(3, 10, 20, 8, 12, 18, 22), new NpcLoc(-1, 1, 2, 1, 1, 2, 2))));
    }

    @Test
    void each_realm_gets_the_spawns_its_worlds_place(@TempDir Path out) throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        String conf = "uranium.conf";
        ByteArrayOutputStream err = new ByteArrayOutputStream();
        int code = NpcSpawnsTool.run(new String[] {"--data-root", dataRoot.toString(), "--out", out.toString(), "radium=" + conf},
                new PrintStream(new ByteArrayOutputStream(), true, StandardCharsets.UTF_8),
                new PrintStream(err, true, StandardCharsets.UTF_8));
        assertEquals(0, code, err.toString(StandardCharsets.UTF_8));

        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, config.game().gameTick());
        world.populate();
        List<NpcLoc> spawns = NpcSpawnsTool.spawns(dataRoot, conf);
        assertEquals(world.npcCount, spawns.size());
        for (int i = 0; i < spawns.size(); i++) {
            assertEquals(world.npcs[i].removed, spawns.get(i).id() == NpcSpawnsTool.NEVER_SPAWNS, "spawn " + i);
        }
        assertTrue(spawns.stream().anyMatch(s -> s.id() == NpcSpawnsTool.NEVER_SPAWNS), "a spawn that never enters the world");
        assertEquals(SpawnChanges.added().getLast().id(), spawns.getLast().id(), "the added spawns last");
        assertEquals(NpcSpawnsTool.json(spawns), Files.readString(out.resolve("radium.json")));
    }
}
