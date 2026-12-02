package fastrsc.server.npc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Crowns;
import fastrsc.server.player.PlayerTick;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import org.junit.jupiter.api.Test;

/**
 * An NPC's last opponent across its opponent's relogin. A logout clears the player's last opponent, and that opponent's
 * when it points back at the player (Player.java:2735-2740); the aggressive NPC's roam compares its last opponent with
 * each player it could attack by {@code equals}, the username hash for a player (NpcBehavior.java:119,
 * Player.java:1032-1038). So an NPC the player left behind earlier, whose last opponent still names the account, takes the
 * player back from a relogin as that opponent: past the 15 ticks it lets go of it and roams that tick, and chases only on
 * the next. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class LastOpponentReloginTest {

    private static PlayerTick tick(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        return new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
    }

    private static NpcAi ai(GameWorld world, PlayerTick tick) {
        NpcAi ai = new NpcAi(world);
        ai.wire(tick.actions().movement, tick.combat(), tick.actions()::resetAll, new Crowns(world, tick.packets().items()));
        return ai;
    }

    /** The first aggressive NPC outside the wilderness that would take on a new character, left as the world's only one. */
    private static Npc aggressiveAlone(GameWorld world) {
        Npc found = null;
        for (int i = 0; i < world.npcCount && found == null; i++) {
            Npc n = world.npcs[i];
            if (n != null && n.def.aggressive() && n.def.combatLevel() >= 2 && !NpcAi.inWilderness(n.x, n.y)
                    && n.state == NpcAi.State.ROAM && !n.def.name().equalsIgnoreCase("skeleton")) {
                found = n;
            }
        }
        assertNotNull(found);
        for (int i = 0; i < world.npcCount; i++) {
            if (world.npcs[i] != found) {
                world.npcs[i] = null;
            }
        }
        return found;
    }

    @Test
    void anNpcLeftBehindTakesTheReloggedPlayerAsItsLastOpponent() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        PlayerTick tick = tick(world);
        NpcAi ai = ai(world, tick);
        Npc n = aggressiveAlone(world);
        // The session the NPC was left by, logged out since; its combat timer is long past 15 ticks.
        Player gone = new Player("returner", fastrsc.server.login.Logins.usernameToHash("returner"), 18, 14);
        gone.removed = true;
        n.lastOpponent = gone;
        Player back = TestWorld.player(world, "returner", 1, n.x, n.y);

        ai.process();

        assertNull(n.lastOpponent, "let go of");
        assertEquals(NpcAi.State.ROAM, n.state, "roaming this tick");
        assertNull(n.target);
        ai.process();
        assertSame(back, n.target, "chased on the next");
    }

    @Test
    void aLogoutClearsTheLastOpponentPointingBackAndTheNpcChasesTheRelogAtOnce() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        world.populate();
        PlayerTick tick = tick(world);
        NpcAi ai = ai(world, tick);
        Npc m = aggressiveAlone(world);
        Player before = TestWorld.player(world, "returner", 1, m.x + 30, m.y);
        before.lastOpponent = m;
        m.lastOpponent = before;

        tick.logoutNow(before);

        assertNull(before.lastOpponent);
        assertNull(m.lastOpponent, "it pointed back");
        world.regions.remove(before);
        Player back = TestWorld.player(world, "returner", 2, m.x, m.y);
        ai.process();
        assertSame(back, m.target, "chased at once");
    }
}
