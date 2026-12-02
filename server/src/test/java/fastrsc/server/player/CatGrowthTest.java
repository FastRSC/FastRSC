package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.TestWorld;
import fastrsc.server.action.Triggers;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The cat growth trigger fires every 50 activity only for a player carrying a kitten, the one plugin that blocks it
 * (KittenToCat.java:195-197): a deliberate deviation (design §2, U38). Upstream fires it for everyone (Player.java:1950-1958),
 * and its default plugin's end lets the player's NPC go (ScriptContext.java:411-430). Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class CatGrowthTest {

    /** {@code ItemId.KITTEN}. */
    private static final int KITTEN = 1096;

    @Test
    void onlyAKittenCarrierGrowsACat() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        Player p = TestWorld.player(world, "walker", 1, 120, 648);
        List<Triggers.Trigger> fired = new ArrayList<>();
        Triggers triggers = (trigger, player, data) -> {
            fired.add(trigger);
            return false;
        };
        for (int step = 0; step < 50; step++) {
            Walking.incrementActivity(world, p, 2, triggers);
        }
        assertEquals(List.of(), fired, "a hundred activity without a kitten");
        p.inventory.add(new Item(KITTEN, 1, false, false));
        for (int step = 0; step < 25; step++) {
            Walking.incrementActivity(world, p, 2, triggers);
        }
        assertEquals(List.of(Triggers.Trigger.CAT_GROWTH), fired, "fifty with one");
    }
}
