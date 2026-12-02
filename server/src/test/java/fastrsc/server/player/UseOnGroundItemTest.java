package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.action.Triggers;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.config.ConfSettings;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * An item used on a ground item ({@code ItemUseOnGroundItem}, ItemUseOnGroundItem.java:48, :67) takes the first ground
 * item of the id on the tile, in the order they were placed, whether the player can see it or not:
 * {@code Region.getItem}'s observer is an {@code Entity} (Region.java:241-248), so its test binds to
 * {@code Entity.isInvisibleTo(Entity)}, which always answers false (Entity.java:181-183); {@code GroundItem}'s test takes
 * a {@code Player} (GroundItem.java:147), an overload. So another player's logs, still its own for 64 s, burn before the
 * user's. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class UseOnGroundItemTest {

    private static final int LOGS = 14;
    private static final int TINDERBOX = 166;

    private static PlayerTick tick(GameWorld world) {
        Settings settings = Settings.read(ConfSettings.empty(), world.config.game().gameTick(), true);
        return new PlayerTick(world, settings, new WorldEntry(world, new ViewUpdater(world)), i -> null, p -> true, p -> {});
    }

    /** The ground items {@code USE_OBJ} is handed, the trigger taken as blocked; the rest to the core's. */
    private static List<GroundItem> recordUses(PlayerTick tick) {
        List<GroundItem> used = new ArrayList<>();
        Triggers core = tick.packets().triggers();
        tick.packets().triggers((trigger, player, data) -> {
            if (trigger == Triggers.Trigger.USE_OBJ) {
                used.add((GroundItem) data[0]);
                return true;
            }
            return core.handle(trigger, player, data);
        });
        return used;
    }

    private static Inbound.ItemOnGroundItem tinderboxOnLogs(Player p, int x, int y) {
        p.inventory.add(new Item(TINDERBOX, 1, false, false));
        return new Inbound.ItemOnGroundItem(Inbound.Op.GROUND_ITEM_USE_ITEM, new Inbound.Point(x, y), p.inventory.size() - 1, LOGS);
    }

    @Test
    void aTinderboxLightsTheFirstLogsOnTheTileThoughAnotherPlayerOwnsThem() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        PlayerTick tick = tick(world);
        List<GroundItem> used = recordUses(tick);
        Player first = TestWorld.player(world, "first", 1, 120, 648);
        Player second = TestWorld.player(world, "second", 2, 120, 648);
        GroundItem firsts = world.placeItem(LOGS, 1, false, first, 120, 648);
        GroundItem seconds = world.placeItem(LOGS, 1, false, second, 120, 648);
        assertTrue(ViewUpdater.itemInvisibleTo(world, firsts, second), "the first player's logs are still its own");

        tick.packets().handle(second, tinderboxOnLogs(second, 120, 648));
        tick.actions().executeWalkToAction(second);

        assertEquals(1, used.size(), "the use ran");
        assertSame(firsts, used.getFirst(), "on the logs placed first");
    }

    @Test
    void logsThePlayerCannotSeeAtAllAreUsedOn() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        PlayerTick tick = tick(world);
        List<GroundItem> used = recordUses(tick);
        Player owner = TestWorld.player(world, "owner", 1, 121, 648);
        Player other = TestWorld.player(world, "other", 2, 120, 648);
        GroundItem logs = world.placeItem(LOGS, 1, false, owner, 120, 648);
        assertTrue(ViewUpdater.itemInvisibleTo(world, logs, other));

        tick.packets().handle(other, tinderboxOnLogs(other, 120, 648));
        tick.actions().executeWalkToAction(other);

        assertEquals(List.of(logs), used, "walked to and used on, as UseObj");
    }
}
