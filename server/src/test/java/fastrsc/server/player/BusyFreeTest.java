package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.MenuHandler;
import fastrsc.server.model.player.Player;
import org.junit.jupiter.api.Test;

/**
 * A player owning a second script stays busy when one frees it, and a menu open lets it out only while it owns no other:
 * a deliberate deviation (design §2, D-menu-cancel-keeps-busy). Upstream's {@code setBusy(false)}, a menu's cancel and a
 * timed refusal free it whatever runs (Player.java:2671-2677), and {@code canLogout} lets any player with a menu open out
 * (Player.java:819-821). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class BusyFreeTest {

    private static final MenuHandler MENU = new MenuHandler() {
        public String[] getOptions() {
            return new String[] {"Yes", "No"};
        }

        public String getOption(int index) {
            return getOptions()[index];
        }

        public void handleReply(int option, String reply) {}
    };

    @Test
    void a_second_script_keeps_its_player_busy_and_in_the_world() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = TestWorld.player(world, "rewarded", 1, 120, 648);
        int[] scripts = {2};
        world.ownedScripts = q -> scripts[0];

        p.busy = true;
        world.free(p, 1);
        assertTrue(p.busy, "a script's free with another running");
        world.free(p, 0);
        assertTrue(p.busy, "a timed refusal's free with a script running");
        p.menuHandler = MENU;
        assertFalse(p.canLogout(world), "a menu open, another script running: not out");

        scripts[0] = 1;
        assertTrue(p.canLogout(world), "a menu open, its own script alone: out, as upstream's");
        world.free(p, 1);
        assertFalse(p.busy, "the script's free alone: free, as upstream's");

        p.busy = true;
        scripts[0] = 0;
        world.free(p, 0);
        assertFalse(p.busy, "a timed refusal's free with no script: free, as upstream's");
    }
}
