package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.server.model.player.Item;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The auction house's staff delete (opcode 199, option 10/5) under {@code staff_auction_delete}: on, a moderator's delete
 * returns the listing to its seller (ModeratorDeleteAuctionTask.java:31-41); off, the moderator is answered as a player
 * is (ModeratorDeleteAuctionTask.java:28-30) and the listing stays,
 * a deliberate deviation (design §2, D-staff-commands). Needs {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class StaffAuctionDeleteLiveTest {

    private static final int PICKAXE = 156;

    @Test
    void onAModeratorsDeleteReturnsTheListing(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "rsccabbage.conf", mode(Map.of()), new LiveWorld.Character("modder", 3, 152, 502));
                LiveWorld.Client m = world.logIn("modder")) {
            list(world, m);
            act(world, m, 5, 1);
            LiveWorld.waitFor(() -> m.text().contains("Item has been removed from Auctions."), "the delete answered");
            assertEquals(0, world.one("SELECT count(*) FROM auctions WHERE NOT sold_out"));
        }
    }

    @Test
    void offAModeratorIsAnsweredAsAPlayerAndTheListingStays(@TempDir Path dir) throws Exception {
        try (LiveWorld world = LiveWorld.boot(dir, "rsccabbage.conf", mode(Map.of("staff_auction_delete", "off")),
                new LiveWorld.Character("modder", 3, 152, 502));
                LiveWorld.Client m = world.logIn("modder")) {
            list(world, m);
            act(world, m, 5, 1);
            LiveWorld.waitFor(() -> m.text().contains("Unable to remove auction"), "the delete refused");
            assertFalse(m.text().contains("Item has been removed from Auctions."));
            assertEquals(1, world.one("SELECT count(*) FROM auctions WHERE NOT sold_out"), "the listing stays");
        }
    }

    private static Map<String, String> mode(Map<String, String> extra) {
        Map<String, String> m = new HashMap<>(Map.of("test_capability", "true", "boot_seed", "1", "not_built", "contain"));
        m.putAll(extra);
        return m;
    }

    /** One pickaxe listed by the moderator, listing 1. */
    private static void list(LiveWorld world, LiveWorld.Client c) throws Exception {
        world.of("modder", p -> {
            p.inventory.add(new Item(PICKAXE, 1, false, false));
            return null;
        });
        act(world, c, 1, PICKAXE, 1, 10);
        // The listing is written on the store's lane, as many ticks after the action as the database takes.
        LiveWorld.waitFor(() -> world.one("SELECT count(*) FROM auctions WHERE NOT sold_out") == 1, "listed");
    }

    /** The house open, over 100 total levels, past the exchange wait (InterfaceOptionHandler.java:266-335); the action sent. */
    private static void act(LiveWorld world, LiveWorld.Client c, int action, int... ints) throws Exception {
        world.of("modder", p -> {
            p.attributes.put("auctionhouse", true);
            p.maxLevel[0] = 99;
            p.lastExchangeTime = -1_000_000L;
            return null;
        });
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(b);
        d.writeByte(10);
        d.writeByte(action);
        for (int v : ints) {
            d.writeInt(v);
        }
        c.send(199, b.toByteArray());
        world.ticks(3);
    }
}
