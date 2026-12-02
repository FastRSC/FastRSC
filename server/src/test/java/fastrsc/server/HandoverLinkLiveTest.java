package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import java.lang.reflect.Field;
import java.nio.file.Path;
import java.util.Map;
import java.util.concurrent.atomic.AtomicBoolean;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The saves a hand-over's link asks for (docs/item-integrity.md §13): the two players are saved together at the next
 * pass, a deliberate deviation (design §2, D-handovers-saved-together). Upstream makes no such save, so it writes the
 * row and does nothing to the player that upstream's save does. Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class HandoverLinkLiveTest {

    private static String character(String name) {
        return "(SELECT c.id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = '" + name + "')";
    }

    private static long writer(LiveWorld world, String name) throws Exception {
        return world.one("SELECT xmin::text::bigint FROM characters WHERE id = " + character(name));
    }

    @Test
    void a_links_save_writes_the_row_and_leaves_the_player_as_it_was(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("left", 10, 120, 648),
                new LiveWorld.Character("right", 10, 121, 648));
                LiveWorld.Client a = world.logIn("left");
                LiveWorld.Client b = world.logIn("right")) {
            Player left = world.online("left");
            Player right = world.online("right");
            Field f = GameServer.class.getDeclaredField("world");
            f.setAccessible(true);
            GameWorld game = (GameWorld) f.get(world.server);
            long before = writer(world, "left");
            AtomicBoolean renamed = new AtomicBoolean();
            world.call(() -> {
                // PlayerService.savePlayerCache puts the spell timer in the cache at each of upstream's saves
                // (PlayerService.java:431-434), and querySavePlayerData sets the quest points (Player.java:1401-1410).
                left.cache.remove("last_spell_cast");
                left.lastSpellCast = 4242;
                left.questPoints = 7;
                left.usernameChangePending = () -> renamed.set(true);
                game.link.accept(left, right);
                return null;
            });
            LiveWorld.waitFor(() -> writer(world, "left") != before && writer(world, "left") == writer(world, "right"),
                    "the link's saves, one transaction");
            assertEquals(1, world.one("SELECT count(*) FROM characters c JOIN cache_keys k ON k.id = ANY (c.cache_key)"
                    + " WHERE k.name = 'last_spell_cast' AND c.id = " + character("left")), "the row holds the spell timer");
            assertEquals(0, world.one("SELECT quest_points FROM characters WHERE id = " + character("left")), "and the quest points");
            boolean cached = world.of("left", p -> p.cache.containsKey("last_spell_cast"));
            int questPoints = world.of("left", p -> p.questPoints);
            assertFalse(cached, "the player's cache is as it was");
            assertEquals(7, questPoints, "its quest points too");
            assertFalse(renamed.get(), "a rename waits for the player's own save");
            world.call(() -> {
                left.usernameChangePending = null;
                return null;
            });
        }
    }
}
