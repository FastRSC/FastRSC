package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.NpcLoc;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * Biggum Flodrot handed back by Sir Radimus Erkle as the viewer's last step takes it from 15 to 16 tiles north of him
 * (docs/upstream-bugs.md, U19; the live run's tiles): with invisible NPCs on, Biggum turns invisible to a viewer holding
 * him (Npc.java:882-887) in the tick he leaves its range. Upstream removes him twice in that pass, which throws and logs
 * the viewer out (GameStateUpdater.java:211-226, :88-91); here he is removed once and the tick's packets are those of
 * Biggum merely walking out of view, a deliberate deviation (design §2, U19). The give is the item landing in the inventory, as Radimus's
 * (LegendsQuestSirRadimusErkle.java:478-485) and CombatOdyssey's (CombatOdyssey.java:51-55) do, on the Uranium world
 * with Coleslaw's two settings this reads. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class InvisibleNpcLeavingTest {

    private static final int BIGGUM = 826;
    private static final int BIGGUM_ITEM = 1553;
    private static final int RADIMUS = 785;

    /**
     * What the viewer is sent the tick of the give, whether Biggum is still in its view after, and whether the view
     * listed Radimus before him.
     */
    private record Tick(byte[] out, boolean biggumInView, boolean radimusFirst) {}

    /**
     * A viewer at (514,535) with combat odyssey prestige and no Biggum item, Radimus at (513,534) and Biggum at
     * (512,550), 15 tiles south; once the view holds both, one tick in which the viewer may step north to (514,534),
     * may be handed Biggum, and Biggum may take a step west along his row.
     */
    private static Tick run(Path dataRoot, boolean step, boolean give, boolean biggumSteps) throws Exception {
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)).override(Map.of("want_invisible_npcs", "true", "want_combat_odyssey", "true")),
                dataRoot, conf);
        assumeTrue(config.custom().wantInvisibleNpcs() && config.custom().wantCombatOdyssey(), "the overrides took");
        WorldImage image = WorldImage.build(dataRoot, config);
        GameWorld world = new GameWorld(config, image, Streams.seeded(1), 0, config.game().gameTick());
        SkillTable skills = SkillTable.of(config);
        Npc radimus = npc(world, image, skills, 0, RADIMUS, 513, 534);
        Npc biggum = npc(world, image, skills, 1, BIGGUM, 512, 550);
        Player p = new Player("u19view", 1000, skills.count(), 0);
        p.index = 3;
        p.x = 514;
        p.y = 535;
        p.loggedIn = true;
        System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
        System.arraycopy(skills.minLevels(), 0, p.level, 0, p.level.length);
        p.cache.put("co_prestige", 1);
        world.regions.moved(p);
        ViewUpdater view = new ViewUpdater(world);

        // Each tick ends with the cleanup's resets (GameServer's phase 9): an NPC placed as a teleport stops being one.
        for (int settle = 0; settle < 3; settle++) {
            view.startUpdates();
            view.sendUpdatePackets(p);
            p.out.take();
            p.appearanceChanged = false;
            p.teleporting = false;
            for (Npc n : new Npc[] {radimus, biggum}) {
                n.teleporting = false;
                n.hasMoved = false;
                n.spriteChanged = false;
            }
        }
        assertTrue(p.view.npcs.contains(radimus) && p.view.npcs.contains(biggum), "the view holds Radimus and Biggum");
        boolean radimusFirst = p.view.npcs.get(0) == radimus;

        if (step) {
            p.y = 534;
            p.sprite = 0;
            p.hasMoved = true;
            world.regions.moved(p);
        }
        if (give) {
            p.inventory.add(new Item(BIGGUM_ITEM, 1, false, false));
        }
        if (biggumSteps) {
            biggum.x = 511;
            biggum.sprite = 6;
            biggum.hasMoved = true;
            world.regions.moved(biggum);
        }
        view.startUpdates();
        view.sendUpdatePackets(p);
        return new Tick(p.out.take(), p.view.npcs.contains(biggum), radimusFirst);
    }

    private static Npc npc(GameWorld world, WorldImage image, SkillTable skills, int index, int id, int x, int y) {
        Npc n = new Npc(index, new NpcLoc(id, x, y, x - 3, x + 3, y - 3, y + 3), image.definitions().npc(id), skills.minLevels());
        world.npcs[index] = n;
        world.regions.moved(n);
        return n;
    }

    @Test
    void biggum_turning_invisible_as_he_leaves_range_is_removed_once_and_the_viewer_stays() throws Exception {
        Path dataRoot = dataRoot();
        Tick handed = run(dataRoot, true, true, false);
        Tick walkedAway = run(dataRoot, true, false, false);
        assertFalse(handed.biggumInView(), "Biggum gone from the view");
        // 2 known; Radimus kept (0), Biggum removed (1111), in the view's order; padded.
        byte[] npcs = handed.radimusFirst() ? new byte[] {2, 0b0111_1000} : new byte[] {2, (byte) 0b1111_0000};
        assertArrayEquals(npcs, frame(handed.out(), 79), "one removal");
        assertArrayEquals(walkedAway.out(), handed.out(), "the tick of Biggum leaving the view, scenery and items after it");
    }

    /**
     * Invisible within range is upstream's other half of the same pass, kept: the removal, then the entry for whatever
     * else he did this tick (GameStateUpdater.java:211-235).
     */
    @Test
    void biggum_turning_invisible_within_range_is_removed_and_his_step_still_sent() throws Exception {
        Tick handed = run(dataRoot(), false, true, true);
        assertFalse(handed.biggumInView(), "Biggum gone from the view");
        // 2 known; Radimus kept (0); Biggum removed (1111), then moved (10, sprite 110); in the view's order; padded.
        byte[] npcs = handed.radimusFirst() ? new byte[] {2, 0b0111_1101, (byte) 0b1000_0000}
                : new byte[] {2, (byte) 0b1111_1011, 0b0000_0000};
        assertArrayEquals(npcs, frame(handed.out(), 79), "a removal and a step for one NPC");
    }

    private static Path dataRoot() {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        return Path.of(root);
    }

    /** The payload of the first frame of {@code opcode}, each frame a u16 length counting itself and the opcode. */
    private static byte[] frame(byte[] out, int opcode) {
        for (int at = 0; at < out.length;) {
            int length = (out[at] & 0xFF) << 8 | out[at + 1] & 0xFF;
            if ((out[at + 2] & 0xFF) == opcode) {
                return Arrays.copyOfRange(out, at + 3, at + length);
            }
            at += length;
        }
        return null;
    }
}
