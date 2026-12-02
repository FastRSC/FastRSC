package fastrsc.content.plugins.authentic.commands;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * An NPC set ranging by {@code ::npcrangeevent2} shoots, a deliberate deviation (design §2, U75): upstream's damages
 * through the event's player owner, null for an NPC, and throws before the shot (RangeEventNpc.java:88,
 * RangeUtils.java:233-234). Its lost arrows lie on the target's tile as one stack no one owns, where upstream's would
 * be one arrow for each player online (RangeEventNpc.java:94-103). An admin stands two tiles from a peaceful NPC inside
 * its walk box and sets it ranging at him. On a live Uranium world with its content over sockets; runs only with {@code -Dfastrsc.dataRoot}.
 */
class NpcRangingLiveTest {

    private static final int ADMIN = 1;
    private static final int BRONZE_ARROWS = 11;

    @Test
    void theNpcShoots(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("target", ADMIN, 120, 648));
                ContentLiveWorld.Client target = live.logIn("target")) {
            live.ticks(2);
            Integer id = live.call(world -> {
                for (Npc n : world.npcs) {
                    if (n == null || n.def.aggressive() || n.x + 2 > n.loc.maxX() || world.traversalMask(n.x + 1, n.y) != 0
                            || world.traversalMask(n.x + 2, n.y) != 0) {
                        continue;
                    }
                    Player p = world.onlinePlayer.apply(Logins.usernameToHash("target"));
                    p.x = n.x + 2;
                    p.y = n.y;
                    world.regions.moved(p);
                    n.resetPath();
                    return n.id;
                }
                return null;
            });
            assertNotNull(id, "a peaceful NPC with two free tiles east of it in its box");
            live.ticks(3);
            target.command("npcrangeevent2 " + id);
            ContentLiveWorld.waitFor(() -> target.text().contains(" is shooting at you!"), "the NPC shooting");
            int[] at = live.of("target", p -> new int[] {p.x, p.y});
            ContentLiveWorld.waitFor(() -> !arrows(live, at).isEmpty(), "an arrow lost");
            live.ticks(9);
            List<GroundItem> lost = arrows(live, at);
            assertEquals(1, lost.size(), "one stack");
            assertEquals(0L, lost.get(0).owner, "no one's");
            assertFalse(live.log().contains("NullPointerException"), live.log());
        }
    }

    private static List<GroundItem> arrows(ContentLiveWorld live, int[] at) throws Exception {
        return live.call(world -> {
            List<GroundItem> found = new ArrayList<>();
            world.ground.forEachTile((tile, items) -> {
                for (GroundItem g : items) {
                    if (g.id == BRONZE_ARROWS && g.x == at[0] && g.y == at[1]) {
                        found.add(g);
                    }
                }
            });
            return found;
        });
    }
}
