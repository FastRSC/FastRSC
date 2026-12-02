package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import java.nio.charset.StandardCharsets;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A walk packet from a player in a fight ({@code WalkRequest}, WalkRequest.java:31-93): only a walk to a point retreats,
 * once the opponent has swung three times, and before that it is refused with a message. Any other walk opcode in combat
 * returns there, with no message, no reset and no path (:90-92). The client sends a walk to an entity in front of every
 * click on an NPC, a player, an object or a ground item (mudclient.java:17532-17565), so such a click in a fight must not
 * end it. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class WalkInCombatTest {

    private static PlayerTick tick(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        return new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
    }

    private static String text(Player p) {
        return new String(p.out.take(), StandardCharsets.ISO_8859_1);
    }

    private static Inbound.Walk walk(Inbound.Op op, Player p) {
        return new Inbound.Walk(op, new Inbound.Point(p.x + 2, p.y), List.of());
    }

    /** A player fighting the world's first NPC, its opponent having swung {@code hitsMade} times. */
    private static Player fighting(GameWorld world, PlayerTick tick, int hitsMade) {
        Npc npc = null;
        for (int i = 0; i < world.npcCount && npc == null; i++) {
            npc = world.npcs[i];
        }
        assertNotNull(npc);
        Player p = TestWorld.player(world, "fighter", 1, npc.x, npc.y);
        tick.combat().startCombat(p, npc);
        assertTrue(p.inCombat(), "in the fight");
        npc.hitsMade = hitsMade;
        text(p);
        return p;
    }

    @Test
    void aWalkToAnEntityPastTheThirdRoundLeavesTheFightAlone() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        PlayerTick tick = tick(world);
        Player p = fighting(world, tick, 3);
        fastrsc.server.model.Mob npc = p.opponent;

        tick.packets().handle(p, walk(Inbound.Op.WALK_TO_ENTITY, p));
        assertTrue(p.inCombat(), "still fighting");
        assertSame(npc, p.opponent);
        assertSame(p, npc.opponent);
        assertTrue(p.walkQueue.isEmpty(), "no path");
        assertFalse(text(p).contains("retreat"), "no retreat, so no retreat sound");

        tick.packets().handle(p, walk(Inbound.Op.WALK_TO_POINT, p));
        assertFalse(p.inCombat(), "a walk to a point retreats");
        assertFalse(p.walkQueue.isEmpty(), "and walks");
    }

    @Test
    void aWalkToAnEntityInTheFirstRoundsIsDroppedUntold() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        PlayerTick tick = tick(world);
        Player p = fighting(world, tick, 0);

        tick.packets().handle(p, walk(Inbound.Op.WALK_TO_ENTITY, p));
        assertFalse(text(p).contains("retreat"), "nothing said");
        assertTrue(p.inCombat());

        tick.packets().handle(p, walk(Inbound.Op.WALK_TO_POINT, p));
        assertTrue(text(p).contains("You can't retreat during the first 3 rounds of combat"), "a walk to a point is refused aloud");
        assertTrue(p.inCombat());
    }

    /**
     * With {@code player_blocking} 1 a walk to a point stops short of a player on its target (Path.java:91-99); a walk to
     * an entity is a path of its own type (WalkRequest.java:99) and goes on onto the tile.
     */
    @Test
    void onlyAWalkToAPointStopsShortOfAPlayer() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", java.util.Map.of("player_blocking", "1"));
        PlayerTick tick = tick(world);
        Player walker = TestWorld.player(world, "walker", 1, 120, 648);
        TestWorld.player(world, "standing", 2, 122, 648);

        tick.packets().handle(walker, new Inbound.Walk(Inbound.Op.WALK_TO_POINT, new Inbound.Point(122, 648), List.of()));
        assertEquals(1, walker.walkQueue.size(), "one step, short of the player");
        tick.packets().handle(walker, new Inbound.Walk(Inbound.Op.WALK_TO_ENTITY, new Inbound.Point(122, 648), List.of()));
        assertEquals(2, walker.walkQueue.size(), "onto the player's tile");
    }
}
