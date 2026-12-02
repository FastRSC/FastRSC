package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.ViewGenerator;
import fastrsc.server.protocol.ViewGenerators;
import fastrsc.world.spawn.NpcLoc;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * A 38 client's view, three deliberate deviations (design §2, U53, U81, U82). An NPC is named by its index modulo the client's, in its
 * position and its clear, where upstream packs the index as it is into ten bits (GameStateUpdater.java:159, :167, :187;
 * U53). A player who moves keeps its known appearance through the drop and re-add of the same pass, where upstream forgets
 * it and sends it again every tick (:328; U81). An NPC invisible to the viewer is not shown, where upstream's retro loops
 * never ask (:211; U82). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class RetroViewTest {

    /** {@code NpcId.MAN}. */
    private static final int MAN = 11;
    /** {@code NpcId.BIGGUM_FLODROT}, invisible with combat odyssey on to a player of no prestige (Npc.java:882-887). */
    private static final int BIGGUM = 826;

    @Test
    void anNpcPast1023IsNamedModuloTheClients() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = viewer(world);
        Npc man = npc(world, 1500, MAN, 121, 648);
        ViewUpdater view = new ViewUpdater(world);
        ViewGenerator g = new ViewGenerators(world).of(p.profile);

        byte[] shown = tick(view, p);
        Outbox position = new Outbox();
        g.npcsBegin(position, 0);
        g.npcAdded(position, 500, 1, 0, man.sprite, MAN);
        g.mobsEnd(position);
        assertTrue(contains(shown, position.take()), "the man shown as NPC 500");

        man.x = 160;
        world.regions.moved(man);
        byte[] left = tick(view, p);
        Outbox clear = new Outbox();
        g.mobsCleared(clear, true, new int[] {500}, 1);
        assertTrue(contains(left, clear.take()), "the man cleared as NPC 500");
    }

    @Test
    void aMovingPlayersAppearanceIsNotSentAgain() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = viewer(world);
        Player walker = TestWorld.player(world, "walker", 2, 121, 648);
        walker.appearanceId = 1;
        ViewUpdater view = new ViewUpdater(world);
        ViewGenerator g = new ViewGenerators(world).of(p.profile);
        Outbox appearance = new Outbox();
        ViewGenerator.PlayerUpdates u = new ViewGenerator.PlayerUpdates();
        u.appearances.add(walker);
        g.playerUpdates(appearance, p, u);
        byte[] walkersAppearance = appearance.take();

        assertTrue(contains(tick(view, p), walkersAppearance), "the walker's appearance, new to the view");
        walker.x = 122;
        walker.hasMoved = true;
        world.regions.moved(walker);
        byte[] moved = tick(view, p);
        assertTrue(p.view.players.contains(walker), "the walker still in view");
        assertFalse(contains(moved, walkersAppearance), "its appearance known: not sent again");
    }

    @Test
    void anNpcInvisibleToTheViewerIsNotShown() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("want_invisible_npcs", "true", "want_combat_odyssey", "true"));
        Player p = viewer(world);
        Npc biggum = npc(world, 1, BIGGUM, 121, 648);
        Npc man = npc(world, 2, MAN, 120, 649);
        ViewUpdater view = new ViewUpdater(world);
        tick(view, p);
        assertTrue(p.view.npcs.contains(man), "a visible NPC shown");
        assertFalse(p.view.npcs.contains(biggum), "Biggum, invisible to the viewer, not shown");
    }

    private static Player viewer(GameWorld world) {
        Player p = TestWorld.player(world, "viewer", 1, 120, 648);
        p.profile = ClientProfile.of(38, ClientProfile.LoginLimits.NONE, false);
        p.appearanceChanged = false;
        return p;
    }

    private static Npc npc(GameWorld world, int index, int id, int x, int y) {
        SkillTable skills = SkillTable.of(world.config);
        Npc n = new Npc(index, new NpcLoc(id, x, y, x - 3, x + 3, y - 3, y + 3), world.image.definitions().npc(id), skills.minLevels());
        world.npcs[index] = n;
        world.regions.moved(n);
        n.teleporting = false;
        return n;
    }

    /** One view pass for {@code p}, what it is sent, and the cleanup's resets after it. */
    private static byte[] tick(ViewUpdater view, Player p) {
        view.startUpdates();
        view.sendUpdatePackets(p);
        byte[] out = p.out.take();
        p.appearanceChanged = false;
        return out;
    }

    private static boolean contains(byte[] in, byte[] part) {
        outer:
        for (int i = 0; i + part.length <= in.length; i++) {
            for (int j = 0; j < part.length; j++) {
                if (in[i + j] != part[j]) {
                    continue outer;
                }
            }
            return true;
        }
        return false;
    }
}
