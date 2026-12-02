package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.SceneryLoc;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A viewer standing in its cell while objects in its view are removed: the scenery and boundary removals the passes take
 * from the world's log of removals, and those they walk the view's sets for once the log no longer holds them all, go
 * out in the sets' order, as the walk of upstream's {@code LinkedHashSet} sends them (GameStateUpdater.java:1059-1076).
 * The view checks each pass from the log against the walk itself (its test capability). Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class SceneryRemovalsTest {

    private static final int SCENERY = 48;
    private static final int BOUNDARIES = 91;

    @Test
    void removals_from_the_log_and_from_the_walk_go_out_in_the_sets_order() throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, config.game().gameTick());
        world.populate();
        SkillTable skills = SkillTable.of(config);
        Player viewer = new Player("viewer", 1, skills.count(), 0);
        viewer.index = 0;
        // Varrock's west bank, among buildings: walls and scenery about it.
        viewer.x = 150;
        viewer.y = 505;
        viewer.loggedIn = true;
        System.arraycopy(skills.minLevels(), 0, viewer.maxLevel, 0, viewer.maxLevel.length);
        world.regions.moved(viewer);
        ViewUpdater view = new ViewUpdater(world);
        view.checkPacked(true);

        update(view, viewer);
        // The log serves a pass only while it holds fewer removals than the set has entries.
        assertTrue(viewer.view.objects.count() >= 12, viewer.view.objects.count() + " scenery in view");
        assertTrue(viewer.view.walls.count() >= 12, viewer.view.walls.count() + " boundaries in view");
        assertEquals(List.of(), update(view, viewer).get(SCENERY), "settled");

        // From the log: three of each kind, removed in the reverse of the sets' order, and one far off.
        for (int round = 0; round < 2; round++) {
            List<WorldObject> objects = list(viewer.view.objects);
            List<WorldObject> walls = list(viewer.view.walls);
            List<WorldObject> gone = List.of(objects.get(objects.size() - 1), objects.get(objects.size() / 2), objects.get(1),
                    walls.get(walls.size() - 2), walls.get(2), walls.get(0));
            for (WorldObject w : gone) {
                world.sceneryChanges.unregister(w);
            }
            world.sceneryChanges.unregister(farFrom(world, viewer));
            if (round == 1) {
                // The log overrun: the passes walk the sets.
                for (int i = 0; i < fastrsc.server.model.Regions.REMOVALS_KEPT; i++) {
                    world.sceneryChanges.unregister(world.sceneryChanges.register(new SceneryLoc(1, 10, 10, 0, 0)));
                }
            }
            var sent = update(view, viewer);
            assertEquals(removals(viewer, objects, gone), sent.get(SCENERY), "round " + round);
            assertEquals(removals(viewer, walls, gone), sent.get(BOUNDARIES), "round " + round);
            for (WorldObject w : gone) {
                assertTrue(!viewer.view.objects.contains(w) && !viewer.view.walls.contains(w));
            }
        }
    }

    /** An object standing 200 tiles or more from {@code viewer}. */
    private static WorldObject farFrom(GameWorld world, Player viewer) {
        for (int r = 0; r < fastrsc.world.map.WorldArea.REGIONS; r++) {
            for (WorldObject w : world.regions.objects(r)) {
                if (!w.removed() && Math.abs(w.x() - viewer.x) + Math.abs(w.y() - viewer.y) >= 200) {
                    return w;
                }
            }
        }
        throw new AssertionError("no object far off");
    }

    private static List<WorldObject> list(LocalSet<WorldObject> set) {
        List<WorldObject> out = new ArrayList<>();
        set.forEach(out::add);
        return out;
    }

    /** The removal entries of {@code gone}, in {@code known}'s order: 60000 and the tile's offsets and direction. */
    private static List<List<Integer>> removals(Player viewer, List<WorldObject> known, List<WorldObject> gone) {
        List<List<Integer>> out = new ArrayList<>();
        for (WorldObject w : known) {
            if (gone.contains(w)) {
                out.add(List.of(60000, w.x() - viewer.x, w.y() - viewer.y, w.direction()));
            }
        }
        return out;
    }

    /** One view update's scenery and boundary frames, each as its entries: id, offsets and direction. */
    private static java.util.Map<Integer, List<List<Integer>>> update(ViewUpdater view, Player viewer) {
        view.startUpdates();
        view.sendUpdatePackets(viewer);
        byte[] out = viewer.out.take();
        java.util.Map<Integer, List<List<Integer>>> frames = new java.util.HashMap<>();
        frames.put(SCENERY, List.of());
        frames.put(BOUNDARIES, List.of());
        for (int at = 0; at < out.length; ) {
            int length = (out[at] & 0xFF) << 8 | out[at + 1] & 0xFF;
            int opcode = out[at + 2] & 0xFF;
            if (opcode == SCENERY || opcode == BOUNDARIES) {
                List<List<Integer>> entries = new ArrayList<>();
                for (int e = at + 3; e < at + length; e += 5) {
                    entries.add(List.of((out[e] & 0xFF) << 8 | out[e + 1] & 0xFF, (int) out[e + 2], (int) out[e + 3], out[e + 4] & 0xFF));
                }
                frames.put(opcode, entries.stream().filter(x -> x.get(0) == 60000).toList());
            }
            at += length;
        }
        return frames;
    }
}
